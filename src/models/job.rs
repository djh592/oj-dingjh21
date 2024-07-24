use serde::{Deserialize, Serialize};

use crate::{config::Config, error::OJError, services::job_service};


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
        let mode = problem.ty;
        let mut job_result = JobResult::Accepted;
        for (case, case_state) in problem.cases.iter().zip(self.cases.iter_mut().skip(1)) {
            case_state.result = JobResult::Running;
            let (result, time) = job_service::test_case(case, &binary_path, mode)?;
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

        // 完成数据点评测
        self.state = JobState::Finished;
        self.result = job_result;
        self.updated_time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

        // 清理临时文件
        job_service::clean_tmp_dir(&self.submission)?;

        Ok(())
    }
}
