use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

use crate::config::ProblemType;
use crate::services::{contest_service, user_service};
use crate::{config::Config, error::OJError, services::job_service};

lazy_static! {
    // 用于存储所有的 Job
    pub static ref JOB_LIST: Arc<Mutex<Vec<Job>>> = Arc::new(Mutex::new(Vec::new()));
    // 下一个 Job 的 ID
    pub static ref NEXT_JOB_ID: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PostJob {
    pub source_code: String,
    pub language: String,
    pub user_id: u32,
    pub contest_id: u32,
    pub problem_id: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Job {
    pub id: u32,
    pub created_time: String,
    pub updated_time: String,
    pub submission: PostJob,
    pub state: JobState,
    pub result: JobResult,
    pub score: f64,
    pub cases: Vec<CaseState>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CaseState {
    pub id: u32,
    pub result: JobResult,
    pub time: u64,
    pub memory: u64,
    pub info: String,
}

impl CaseState {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            result: JobResult::Waiting,
            time: 0,
            memory: 0,
            info: "".to_string(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum JobState {
    Queueing,
    Running,
    Finished,
    Canceled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum JobResult {
    Waiting,
    Running,
    Accepted,
    #[serde(rename = "Compilation Error")]
    CompilationError,
    #[serde(rename = "Compilation Success")]
    CompilationSuccess,
    #[serde(rename = "Wrong Answer")]
    WrongAnswer,
    #[serde(rename = "Runtime Error")]
    RuntimeError,
    #[serde(rename = "Time Limit Exceeded")]
    TimeLimitExceeded,
    #[serde(rename = "Memory Limit Exceeded")]
    MemoryLimitExceeded,
    #[serde(rename = "System Error")]
    SystemError,
    #[serde(rename = "SPJ Error")]
    SPJError,
    Skipped,
}

#[derive(Deserialize)]
pub struct QueryParams {
    pub user_id: Option<u32>,
    pub user_name: Option<String>,
    pub contest_id: Option<u32>,
    pub problem_id: Option<u32>,
    pub language: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub state: Option<String>,
    pub result: Option<String>,
}

impl Job {
    pub fn new(submission: &PostJob) -> Self {
        Self {
            id: 0,
            created_time: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            updated_time: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            submission: submission.clone(),
            state: JobState::Queueing,
            result: JobResult::Waiting,
            score: 0.0,
            cases: Vec::new(),
        }
    }

    fn refesh(&mut self) {
        self.state = JobState::Queueing;
        self.result = JobResult::Waiting;
        self.score = 0.0;
        self.cases.clear();
        self.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    }

    pub fn judge(&mut self, config: &Config) -> Result<(), OJError> {
        // 获取语言配置
        let language_config = job_service::get_language_config(&config, &self.submission.language)?;
        // 获取题目配置
        let problem = job_service::get_problem(&config, self.submission.problem_id)?;
        // 查看用户 id 是否合法
        if !user_service::user_id_exists(self.submission.user_id)? {
            return Err(OJError::NotFound(format!(
                "User {} not found.",
                self.submission.user_id
            )));
        }
        // 查看比赛 id 是否合法
        if self.submission.contest_id != 0 {
            let contest = contest_service::get_contest_by_id(self.submission.contest_id)?;
            // 判断用户是否在比赛中
            if !contest.user_ids.contains(&self.submission.user_id) {
                return Err(OJError::InvalidArgument(format!(
                    "User {} is not in contest {}.",
                    self.submission.user_id, self.submission.contest_id
                )));
            }
            // 判断题目是否在比赛中
            if !contest.problem_ids.contains(&self.submission.problem_id) {
                return Err(OJError::InvalidArgument(format!(
                    "Problem {} is not in contest {}.",
                    self.submission.problem_id, self.submission.contest_id
                )));
            }
            // 判断比赛是否已经开始
            if !contest.is_started() {
                return Err(OJError::InvalidArgument(format!(
                    "Contest {} has not started yet.",
                    self.submission.contest_id
                )));
            }
            // 判断比赛是否已经结束
            if contest.is_ended() {
                return Err(OJError::InvalidArgument(format!(
                    "Contest {} has already ended.",
                    self.submission.contest_id
                )));
            }
            // 判断用户是否超过提交次数限制
            let contest_stat = contest_service::get_contest_stat(self.submission.contest_id)?;
            let submission_count = contest_stat
                .get_submission_count(self.submission.user_id, self.submission.problem_id);
            if submission_count >= contest.submission_limit {
                return Err(OJError::RateLimit(format!(
                    "User {} has reached the submission limit of problem {} in contest {}.",
                    self.submission.user_id, problem.id, self.submission.contest_id,
                )));
            }
        }

        // 如果比赛和提交都合法，那么就将提交次数加一
        contest_service::add_submission_to_contest_stat(
            self.submission.contest_id,
            self.submission.user_id,
            self.submission.problem_id,
        )?;

        // 重置任务状态
        self.refesh();
        for i in 0..=problem.cases.len() {
            self.cases.push(CaseState::new(i as u32));
        }

        // 将代码保存到文件中
        let source_path = job_service::save_code(&self.submission, language_config)?;

        // 开始编译
        self.state = JobState::Running;
        self.result = JobResult::Running;
        self.cases[0].result = JobResult::Running;
        self.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let compile_result = job_service::compile_code(&source_path, language_config)?;

        // 编译完成
        let binary_path = match compile_result {
            Ok(path) => {
                self.cases[0].result = JobResult::CompilationSuccess;
                self.updated_time =
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
                path
            }
            Err(err) => {
                self.result = JobResult::CompilationError;
                self.cases[0].result = JobResult::CompilationError;
                self.state = JobState::Finished;
                self.cases[0].info = err;
                self.updated_time =
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
                return Ok(());
            }
        };

        // 开始数据点评测
        let mut job_result = JobResult::Accepted;
        if let Some(packing_list) = &problem.misc.packing {
            // 打包测试
            for packet in packing_list.iter() {
                let mut skip = false;
                for case_id in packet.iter() {
                    let case = problem
                        .cases
                        .get(*case_id as usize - 1)
                        .ok_or(OJError::Internal(format!("Case {} not found.", case_id)))?;
                    let case_state =
                        self.cases
                            .get_mut(*case_id as usize)
                            .ok_or(OJError::Internal(format!(
                                "Case state {} not found.",
                                case_id
                            )))?;
                    if skip {
                        case_state.result = JobResult::Skipped;
                        case_state.time = 0;
                        case_state.memory = 0;
                    } else {
                        case_state.result = JobResult::Running;
                        let (result, time) = match problem.ty {
                            ProblemType::Standard => {
                                job_service::judge_case_standard(&case, &binary_path)?
                            }

                            ProblemType::Strict => {
                                job_service::judge_case_strict(&case, &binary_path)?
                            }
                            ProblemType::Spj => {
                                if let Some(spj_cmd) = problem.misc.special_judge.as_ref() {
                                    let res = job_service::judge_case_special(
                                        &case,
                                        &binary_path,
                                        spj_cmd,
                                    )?;
                                    if let Some(info) = res.2 {
                                        case_state.info = info;
                                    }
                                    (res.0, res.1)
                                } else {
                                    return Err(OJError::Internal(
                                        "Special judge not found.".to_string(),
                                    ));
                                }
                            }
                            ProblemType::DynamicRanking => {
                                job_service::judge_case_standard(&case, &binary_path)?
                            }
                        };
                        case_state.result = result;
                        if result == JobResult::Accepted {
                            self.score += case.score;
                        } else {
                            skip = true;
                            if job_result == JobResult::Accepted {
                                job_result = result;
                            }
                        }
                        case_state.time = time;
                    }
                    self.updated_time =
                        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
                }
            }
        } else {
            // 顺序测试
            for (case, case_state) in problem.cases.iter().zip(self.cases.iter_mut().skip(1)) {
                case_state.result = JobResult::Running;
                let (result, time) = match problem.ty {
                    ProblemType::Standard => job_service::judge_case_standard(&case, &binary_path)?,
                    ProblemType::Strict => job_service::judge_case_strict(&case, &binary_path)?,
                    ProblemType::Spj => {
                        if let Some(spj_cmd) = problem.misc.special_judge.as_ref() {
                            let res =
                                job_service::judge_case_special(&case, &binary_path, spj_cmd)?;
                            if let Some(info) = res.2 {
                                case_state.info = info;
                            }
                            (res.0, res.1)
                        } else {
                            return Err(OJError::Internal("Special judge not found.".to_string()));
                        }
                    }
                    ProblemType::DynamicRanking => {
                        job_service::judge_case_standard(&case, &binary_path)?
                    }
                };
                case_state.result = result;
                if result == JobResult::Accepted {
                    self.score += case.score;
                } else {
                    if job_result == JobResult::Accepted {
                        job_result = result;
                    }
                }
                case_state.time = time;
                self.updated_time =
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            }
        }

        // 完成数据点评测
        self.state = JobState::Finished;
        self.result = job_result;
        self.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

        // 清理临时文件
        job_service::clean_tmp_dir(&self.submission)?;

        Ok(())
    }

//    pub fn get_dynamic_ranking(&self, ratio: f64, score_list: &Vec<f64>) -> Result<Job, OJError> {
//         let mut job = self.clone();
//         let job_list = job_service::get_all_jobs()?;
//         let my_contest_id = job.submission.contest_id;
//         let my_problem_id = job.submission.problem_id;

//         let mut tot_score = 0.0;
//         for (idx, case) in job.cases.iter_mut().skip(1).enumerate() {
//             let case_id = idx as u32 + 1;
//             let my_time = case.time;
//             let min_time = job_list
//                 .iter()
//                 .filter(|j| {
//                     j.state == JobState::Finished
//                         && j.result == JobResult::Accepted
//                         && j.submission.contest_id == my_contest_id
//                         && j.submission.problem_id == my_problem_id
//                 })
//                 .map(|j| j.cases[case_id as usize].time)
//                 .max()
//                 .unwrap_or(0);
//             let basic_score = score_list[idx] * (1.0 - ratio);
//             let compete_score = score_list[idx] * ratio * (min_time as f64 / my_time as f64);
//             tot_score += basic_score + compete_score;
//         }

//         job.score = tot_score;

//         Ok(job)
//     }
}
