use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{fs, time};
use wait_timeout::ChildExt;

use crate::config::{Case, Config, LanguageConfig, Problem};
use crate::error::OJError;
use crate::models::job::{Job, JobResult, PostJob, JOB_LIST, NEXT_JOB_ID};
use crate::utils::{compare_outputs_standard, compare_outputs_strict};

// 下一个 job ID
pub fn get_next_job_id() -> Result<u32, OJError> {
    let mut next_id = NEXT_JOB_ID
        .lock()
        .map_err(|_| OJError::Internal("Failed to lock next job id.".to_string()))?;
    let id = *next_id;
    *next_id += 1;
    Ok(id)
}

// 添加新的 job
pub fn add_new_job(job: &Job) -> Result<(), OJError> {
    let mut lock = JOB_LIST
        .lock()
        .map_err(|_| OJError::Internal("Failed to lock job list.".to_string()))?;
    lock.push(job.clone());
    Ok(())
}

// 通过 ID 获取 job
pub fn get_job_by_id(id: u32) -> Result<Job, OJError> {
    let lock = JOB_LIST
        .lock()
        .map_err(|_| OJError::Internal("Failed to lock job list.".to_string()))?;
    let job = lock
        .iter()
        .find(|job| job.id == id)
        .ok_or(OJError::NotFound(format!("Job not found: {}", id)))?;
    Ok(job.clone())
}

// 获取所有 job
pub fn get_all_jobs() -> Result<Vec<Job>, OJError> {
    let lock = JOB_LIST
        .lock()
        .map_err(|_| OJError::Internal("Failed to lock job list.".to_string()))?;
    Ok(lock.clone())
}

// 获取编译器配置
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

// 获取题目
pub fn get_problem<'a>(config: &'a Config, id: u32) -> Result<&'a Problem, OJError> {
    config
        .problems
        .iter()
        .find(|problem| problem.id == id)
        .ok_or(OJError::NotFound(format!("Problem not found: {}", id)))
}

// 获取测试目录
fn get_tmp_dir(post_job: &PostJob) -> PathBuf {
    PathBuf::from(format!("tmp/{}/{}", post_job.problem_id, post_job.user_id))
}

// 创建临时目录
fn create_tmp_dir(post_job: &PostJob) -> Result<PathBuf, OJError> {
    let tmp_dir = get_tmp_dir(post_job);
    fs::create_dir_all(&tmp_dir)
        .map_err(|err| OJError::Internal(format!("Failed to create directory: {}", err)))?;
    Ok(tmp_dir)
}

// 保存源代码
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

// 编译代码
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
        .map_err(|err| OJError::External(format!("Failed to execute command: {}", err)))?;

    if status.success() {
        Ok(Ok(binary_path))
    } else {
        let error_msg = format!("Failed to compile code: {}", status.code().unwrap_or(-1));
        Ok(Err(error_msg))
    }
}

// 获取输出文件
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

// 获取特判文件
pub fn get_spj_file(binary_path: &PathBuf, input_path: &PathBuf) -> Result<PathBuf, OJError> {
    let tmp_dir = binary_path
        .parent()
        .ok_or(OJError::Internal(format!(
            "Failed to get parent directory: {}",
            binary_path.to_string_lossy()
        )))?
        .to_string_lossy()
        .to_string();

    let spj_file_name = format!(
        "{}.spj",
        input_path
            .file_stem()
            .ok_or(OJError::Internal(format!(
                "Failed to get file stem: {}",
                input_path.to_string_lossy()
            )))?
            .to_string_lossy()
            .to_string()
    );
    let output_path = PathBuf::from(format!("{}/{}", tmp_dir, spj_file_name));
    fs::File::create(&output_path)
        .map_err(|err| OJError::Internal(format!("Failed to create spj file: {}", err)))?;

    Ok(output_path)
}

// 运行代码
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

// 评测标准输入输出
pub fn judge_case_standard(
    case: &Case,
    binary_path: &PathBuf,
) -> Result<(JobResult, u64), OJError> {
    let input_path = &case.input_file;
    let output_path = get_output_file(binary_path, input_path)?;

    let start = time::Instant::now();
    let output = run_code(binary_path, input_path, &output_path, case.time_limit);
    let time = start.elapsed().as_micros() as u64;
    let result = match output {
        Ok(output_path) => {
            if compare_outputs_standard(&output_path, &case.answer_file) {
                JobResult::Accepted
            } else {
                JobResult::WrongAnswer
            }
        }
        Err(err) => err,
    };

    Ok((result, time))
}

// 评测严格输入输出
pub fn judge_case_strict(case: &Case, binary_path: &PathBuf) -> Result<(JobResult, u64), OJError> {
    let input_path = &case.input_file;
    let output_path = get_output_file(binary_path, input_path)?;

    let start = time::Instant::now();
    let output = run_code(binary_path, input_path, &output_path, case.time_limit);
    let time = start.elapsed().as_micros() as u64;
    let result = match output {
        Ok(output_path) => {
            if compare_outputs_strict(&output_path, &case.answer_file) {
                JobResult::Accepted
            } else {
                JobResult::WrongAnswer
            }
        }
        Err(err) => err,
    };

    Ok((result, time))
}

// 评测特判
pub fn judge_case_special(
    case: &Case,
    binary_path: &PathBuf,
    special_judge: &Vec<String>,
) -> Result<(JobResult, u64, Option<String>), OJError> {
    let input_path = &case.input_file;
    let output_path = get_output_file(binary_path, input_path)?;

    let start = time::Instant::now();
    let output = run_code(binary_path, input_path, &output_path, case.time_limit);
    let time = start.elapsed().as_micros() as u64;
    let result = match output {
        Ok(output_path) => {
            let cmd = special_judge
                .iter()
                .map(|cmd| match cmd.as_str() {
                    "%OUTPUT%" => output_path.to_string_lossy().to_string(),
                    "%ANSWER%" => case.answer_file.to_string_lossy().to_string(),
                    _ => cmd.to_string(),
                })
                .collect::<Vec<String>>();

            let spj_file = get_spj_file(binary_path, input_path)?;
            let spj_output = fs::File::create(&spj_file)
                .map_err(|_| OJError::Internal("Failed to create spj output file.".to_string()))?;

            let status = Command::new(&cmd[0])
                .args(&cmd[1..])
                .stdout(Stdio::from(spj_output))
                .stderr(Stdio::null())
                .status();

            match status {
                Ok(status) => {
                    if status.success() {
                        let spj_output = fs::read_to_string(&spj_file).map_err(|_| {
                            OJError::Internal("Failed to read spj output file.".to_string())
                        })?;
                        // 第一行表示评测结果（与 API 中 result 定义一致），仅有 Accepted 能得到分数；第二行表示要告知用户的其他信息，需要在评测任务中每个数据点的 info 字段中返回。
                        // 注意处理空格和换行符
                        let mut lines = spj_output.lines();
                        let result = match lines.next() {
                            Some("Accepted") => JobResult::Accepted,
                            Some("Wrong Answer") => JobResult::WrongAnswer,
                            Some("Runtime Error") => JobResult::RuntimeError,
                            Some("Time Limit Exceeded") => JobResult::TimeLimitExceeded,
                            Some("Memory Limit Exceeded") => JobResult::MemoryLimitExceeded,
                            Some("System Error") => JobResult::SystemError,
                            Some("SPJ Error") => JobResult::SPJError,
                            Some("Skipped") => JobResult::Skipped,
                            _ => JobResult::SystemError,
                        };
                        let info = lines.next().map(|s| s.to_string());
                        (result, time, info)
                    } else {
                        (JobResult::SPJError, time, None)
                    }
                }
                Err(_) => {
                    return Err(OJError::Internal(format!(
                        "Failed to execute command: {:?}",
                        cmd
                    )))
                }
            }
        }
        Err(err) => (err, time, None),
    };

    Ok(result)
}

// 删除临时目录
pub fn clean_tmp_dir(post_job: &PostJob) -> Result<(), OJError> {
    let tmp_dir = get_tmp_dir(post_job);
    fs::remove_dir_all(&tmp_dir)
        .map_err(|err| OJError::Internal(format!("Failed to remove directory: {}", err)))?;
    Ok(())
}
