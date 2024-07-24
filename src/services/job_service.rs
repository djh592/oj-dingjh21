use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{fs, time};
use wait_timeout::ChildExt;

use crate::config::{Case, Config, LanguageConfig, Problem, ProblemType};
use crate::error::OJError;
use crate::models::job::{JobResult, PostJob};
use crate::utils::compare_outputs;

pub fn get_language_config<'a>(
    config: &'a Config,
    name: &str,
) -> Result<&'a LanguageConfig, OJError> {
    config
        .languages
        .iter()
        .find(|lang| lang.name == name)
        .ok_or(OJError::NotFound(format!(
            "Language config not found: {}",
            name
        )))
}

pub fn get_problem<'a>(config: &'a Config, id: u32) -> Result<&'a Problem, OJError> {
    config
        .problems
        .iter()
        .find(|problem| problem.id == id)
        .ok_or(OJError::NotFound(format!("Problem not found: {}", id)))
}

fn get_tmp_dir(post_job: &PostJob) -> PathBuf {
    PathBuf::from(format!("tmp/{}/{}", post_job.problem_id, post_job.user_id))
}

fn create_tmp_dir(post_job: &PostJob) -> Result<PathBuf, OJError> {
    let tmp_dir = get_tmp_dir(post_job);
    fs::create_dir_all(&tmp_dir)
        .map_err(|err| OJError::Internal(format!("Failed to create directory: {}", err)))?;
    Ok(tmp_dir)
}

pub fn save_code(post_job: &PostJob, language_config: &LanguageConfig) -> Result<PathBuf, OJError> {
    let tmp_dir = create_tmp_dir(post_job)?;

    let source_path = format!(
        "{}/{}",
        tmp_dir.to_string_lossy(),
        language_config.file_name
    );
    fs::write(&source_path, &post_job.source_code)
        .map_err(|err| OJError::Internal(format!("Failed to write source code: {}", err)))?;

    Ok(PathBuf::from(source_path))
}

pub fn compile_code(
    source_path: &PathBuf,
    language_config: &LanguageConfig,
) -> Result<Result<PathBuf, String>, OJError> {
    let binary_path = PathBuf::from(format!(
        "{}/{}",
        source_path
            .parent()
            .ok_or(OJError::Internal(format!(
                "Failed to get parent directory: {}",
                source_path.to_string_lossy()
            )))?
            .to_string_lossy(),
        source_path
            .file_stem()
            .ok_or(OJError::Internal(format!(
                "Failed to get file stem: {}",
                source_path.to_string_lossy()
            )))?
            .to_string_lossy()
    ));

    let compile_cmd: Vec<String> = language_config
        .command
        .iter()
        .map(|arg| match arg.as_str() {
            "%INPUT%" => source_path.to_string_lossy().to_string(),
            "%OUTPUT%" => binary_path.to_string_lossy().to_string(),
            _ => arg.to_string(),
        })
        .collect();

    let status = Command::new(&compile_cmd[0])
        .args(&compile_cmd[1..])
        .status()
        .map_err(|err| OJError::External(format!(
            "Failed to execute command: {}",
            err
        )))?;

    if status.success() {
        Ok(Ok(binary_path))
    } else {
        let error_msg = format!("Failed to compile code: {}", status.code().unwrap_or(-1));
        Ok(Err(error_msg))
    }
}

pub fn get_output_file(binary_path: &PathBuf, input_path: &PathBuf) -> Result<PathBuf, OJError> {
    let tmp_dir = binary_path
        .parent()
        .ok_or(OJError::Internal(format!(
            "Failed to get parent directory: {}",
            binary_path.to_string_lossy()
        )))?
        .to_string_lossy()
        .to_string();

    let output_file_name = format!(
        "{}.out",
        input_path
            .file_stem()
            .ok_or(OJError::Internal(format!(
                "Failed to get file stem: {}",
                input_path.to_string_lossy()
            )))?
            .to_string_lossy()
            .to_string()
    );
    let output_path = PathBuf::from(format!("{}/{}", tmp_dir, output_file_name));
    fs::File::create(&output_path)
        .map_err(|err| OJError::Internal(format!("Failed to create output file: {}", err)))?;

    Ok(output_path)
}

fn run_code(
    binary_path: &PathBuf,
    input_path: &PathBuf,
    output_path: &PathBuf,
    time_limit: u64,
) -> Result<PathBuf, JobResult> {
    let input_file = fs::File::open(input_path).map_err(|_| JobResult::SystemError)?;
    let output_file = fs::File::create(output_path).map_err(|_| JobResult::SystemError)?;

    let mut child = Command::new(binary_path)
        .stdin(Stdio::from(input_file))
        .stdout(Stdio::from(output_file))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| JobResult::SystemError)?;

    match child
        .wait_timeout(Duration::from_micros(time_limit))
        .map_err(|_| JobResult::SystemError)?
    {
        Some(status) => {
            if status.success() {
                Ok(output_path.clone())
            } else {
                Err(JobResult::RuntimeError)
            }
        }
        None => {
            child.kill().map_err(|_| JobResult::SystemError)?;
            Err(JobResult::TimeLimitExceeded)
        }
    }
}

pub fn test_case(
    case: &Case,
    binary_path: &PathBuf,
    mode: ProblemType,
) -> Result<(JobResult, u64), OJError> {
    let input_path = &case.input_file;
    let output_path = get_output_file(binary_path, input_path)?;

    let start = time::Instant::now();
    let output = run_code(binary_path, input_path, &output_path, case.time_limit);
    let time = start.elapsed().as_micros() as u64;
    let result = match output {
        Ok(output_path) => {
            if compare_outputs(&output_path, &case.answer_file, mode) {
                JobResult::Accepted
            } else {
                JobResult::WrongAnswer
            }
        }
        Err(err) => err,
    };

    Ok((result, time))
}

pub fn clean_tmp_dir(post_job: &PostJob) -> Result<(), OJError> {
    let tmp_dir = get_tmp_dir(post_job);
    fs::remove_dir_all(&tmp_dir)
        .map_err(|err| OJError::Internal(format!("Failed to remove directory: {}", err)))?;
    Ok(())
}

// pub fn create_job(post_job: &PostJob, config: &Config) -> Result<Job, OJError> {
//     // // 获取语言配置
//     // let language_config = get_language_config(&config, &post_job.language)?;
//     // // 获取题目配置
//     // let problem = get_problem(&config, post_job.problem_id)?;

//     // 创建任务
//     let mut job = Job::new(post_job);

//     job.evaluate(config)?;

//     // for i in 0..=problem.cases.len() {
//     //     job.cases.push(CaseState::new(i as u32));
//     // }

//     // // 将代码保存到文件中
//     // let source_path = save_code(post_job, language_config)?;

//     // // 开始编译
//     // job.state = JobState::Running;
//     // job.result = JobResult::Running;
//     // job.cases[0].result = JobResult::Running;
//     // job.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
//     // let compile_result = compile_code(&source_path, language_config)?;

//     // // 编译完成
//     // let binary_path = match compile_result {
//     //     Ok(path) => {
//     //         job.cases[0].result = JobResult::CompilationSuccess;
//     //         job.updated_time =
//     //             chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
//     //         path
//     //     }
//     //     Err(err) => {
//     //         job.result = JobResult::CompilationError;
//     //         job.cases[0].result = JobResult::CompilationError;
//     //         job.state = JobState::Finished;
//     //         job.cases[0].info = err;
//     //         job.updated_time =
//     //             chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
//     //         return Ok(job);
//     //     }
//     // };

//     // // 开始数据点评测
//     // let mode = problem.ty;
//     // let mut job_result = JobResult::Accepted;
//     // for (case, case_state) in problem.cases.iter().zip(job.cases.iter_mut().skip(1)) {
//     //     case_state.result = JobResult::Running;
//     //     let (result, time) = test_case(case, &binary_path, mode)?;
//     //     case_state.result = result;
//     //     if result == JobResult::Accepted {
//     //         job.score += case.score;
//     //     } else {
//     //         if job_result == JobResult::Accepted {
//     //             job_result = result;
//     //         }
//     //     }
//     //     case_state.time = time;
//     //     job.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
//     // }

//     // // 完成数据点评测
//     // job.state = JobState::Finished;
//     // job.result = job_result;
//     // job.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

//     // // 清理临时文件
//     // clean_tmp_dir(&post_job)?;

//     Ok(job)
// }
