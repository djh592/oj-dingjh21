use actix_web::{delete, get, post, put, web, HttpResponse, Responder, ResponseError};
use lazy_static::lazy_static;
use serde::Deserialize;
use std::sync::{Arc, Mutex};

use crate::config::Config;
use crate::error::OJError;
use crate::models::job::{Job, JobResult, JobState, PostJob};

lazy_static! {
    // 用于存储所有的 Job
    static ref JOB_LIST: Arc<Mutex<Vec<Job>>> = Arc::new(Mutex::new(Vec::new()));
    // 下一个 Job 的 ID
    static ref NEXT_JOB_ID: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
}

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/jobs")
            .service(post_job)
            .service(get_jobs)
            .service(get_job_by_id)
            .service(put_job_by_id)
            .service(delete_job_by_id),
    );
}

#[post("")]
async fn post_job(post_job: web::Json<PostJob>, config: web::Data<Config>) -> impl Responder {
    let mut job = Job::new(&post_job);
    match job.judge(&config) {
        Ok(_) => (),
        Err(err) => return err.error_response(),
    };

    let mut lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock job list: {}", err)).error_response()
        }
    };

    let mut next_id = match NEXT_JOB_ID.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock next job id: {}", err))
                .error_response()
        }
    };

    job.id = *next_id;
    *next_id += 1;
    lock.push(job.clone());
    drop(lock);

    HttpResponse::Ok().json(job)
}

#[derive(Deserialize)]
struct QueryParams {
    user_id: Option<u32>,
    user_name: Option<String>,
    contest_id: Option<u32>,
    problem_id: Option<u32>,
    language: Option<String>,
    from: Option<String>,
    to: Option<String>,
    state: Option<String>,
    result: Option<String>,
}

#[get("")]
async fn get_jobs(query: web::Query<QueryParams>) -> impl Responder {
    let lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock job list: {}", err)).error_response()
        }
    };
    let mut job_list = lock.clone();
    drop(lock);

    // 筛选 user_id
    if let Some(user_id) = query.user_id {
        job_list.retain(|job| job.submission.user_id == user_id);
    }

    // 筛选 user_name
    if let Some(user_name) = &query.user_name {
        // 没实现 user_name，先不查
        println!("query user_name: {}", user_name);
    }

    // 筛选 contest_id
    if let Some(contest_id) = query.contest_id {
        job_list.retain(|job| job.submission.contest_id == contest_id);
    }

    // 筛选 problem_id
    if let Some(problem_id) = query.problem_id {
        job_list.retain(|job| job.submission.problem_id == problem_id);
    }

    // 筛选 language
    if let Some(language) = &query.language {
        job_list.retain(|job| job.submission.language == *language);
    }

    // 筛选 from
    if let Some(from) = &query.from {
        // 尝试解析 from 中的字符串
        let from_time = match chrono::DateTime::parse_from_rfc3339(from) {
            Ok(time) => time,
            Err(_) => {
                return OJError::InvalidArgument(format!("Invalid argument from={}", from))
                    .error_response()
            }
        };

        job_list.retain(
            |job| match chrono::DateTime::parse_from_rfc3339(&job.created_time) {
                Ok(job_time) => job_time >= from_time,
                Err(_) => false,
            },
        );
    }

    // 筛选 to
    if let Some(to) = &query.to {
        // 尝试解析 to 中的字符串
        let to_time = match chrono::DateTime::parse_from_rfc3339(to) {
            Ok(time) => time,
            Err(_) => {
                return OJError::InvalidArgument(format!("Invalid argument to={}", to))
                    .error_response()
            }
        };

        job_list.retain(
            |job| match chrono::DateTime::parse_from_rfc3339(&job.created_time) {
                Ok(job_time) => job_time <= to_time,
                Err(_) => false,
            },
        );
    }

    // 筛选 state
    if let Some(state) = &query.state {
        // 尝试解析 state 中的字符串
        let state = match state.as_str() {
            "Queueing" => JobState::Queueing,
            "Running" => JobState::Running,
            "Finished" => JobState::Finished,
            "Canceled" => JobState::Canceled,
            _ => {
                return OJError::InvalidArgument(format!("Invalid argument state={}", state))
                    .error_response()
            }
        };

        job_list.retain(|job| job.state == state);
    }

    // 筛选 result
    if let Some(result) = &query.result {
        // 尝试解析 result 中的字符串
        let result = match result.as_str() {
            "Waiting" => JobResult::Waiting,
            "Running" => JobResult::Running,
            "Accepted" => JobResult::Accepted,
            "Compilation Error" => JobResult::CompilationError,
            "Compilation Success" => JobResult::CompilationSuccess,
            "Wrong Answer" => JobResult::WrongAnswer,
            "Runtime Error" => JobResult::RuntimeError,
            "Time Limit Exceeded" => JobResult::TimeLimitExceeded,
            "Memory Limit Exceeded" => JobResult::MemoryLimitExceeded,
            "System Error" => JobResult::SystemError,
            "SPJ Error" => JobResult::SPJError,
            "Skipped" => JobResult::Skipped,
            _ => {
                return OJError::InvalidArgument(format!("Invalid argument result={}", result))
                    .error_response()
            }
        };

        job_list.retain(|job| job.result == result);
    }

    HttpResponse::Ok().json(job_list)
}

#[get("/{job_id}")]
async fn get_job_by_id(job_id: web::Path<u32>) -> impl Responder {
    let job_id = job_id.into_inner();

    let lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock job list: {}", err)).error_response()
        }
    };

    let result = lock.iter().find(|job| job.id == job_id);

    let job = match result {
        Some(job) => job.clone(),
        None => return OJError::NotFound(format!("Job {} not found.", job_id)).error_response(),
    };

    drop(lock);

    HttpResponse::Ok().json(job)
}

#[put("/{job_id}")]
async fn put_job_by_id(job_id: web::Path<u32>, config: web::Data<Config>) -> impl Responder {
    let job_id = job_id.into_inner();

    let mut lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock job list: {}", err)).error_response()
        }
    };

    let result = lock.iter_mut().find(|job| job.id == job_id);

    let job = match result {
        Some(job) => {
            if job.state == JobState::Finished {
                job
            } else {
                return OJError::InvalidState(format!("Job {} not finished.", job_id))
                    .error_response();
            }
        }
        None => return OJError::NotFound(format!("Job {} not found.", job_id)).error_response(),
    };

    match job.judge(&config) {
        Ok(_) => (),
        Err(err) => return err.error_response(),
    }

    HttpResponse::Ok().json(job.clone())
}

#[delete("/{job_id}")]
async fn delete_job_by_id(job_id: web::Path<u32>) -> impl Responder {
    let job_id = job_id.into_inner();

    let mut lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(err) => {
            return OJError::Internal(format!("Failed to lock job list: {}", err)).error_response()
        }
    };

    let result = lock.iter().position(|job| job.id == job_id);

    match result {
        Some(index) => {
            let job = lock.get(index).unwrap();
            if job.state == JobState::Queueing {
                lock.remove(index);
                HttpResponse::Ok().finish()
            } else {
                OJError::InvalidState(format!("Job {} not queueing.", job_id)).error_response()
            }
        }
        None => OJError::NotFound(format!("Job {} not found.", job_id)).error_response(),
    }
}
