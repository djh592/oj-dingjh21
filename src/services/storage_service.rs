use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::models::{
    contest::{Contest, ContestStat, CONTEST_LIST, CONTEST_STAT_LIST, NEXT_CONTEST_ID},
    job::{Job, JOB_LIST, NEXT_JOB_ID},
    user::{User, NEXT_USER_ID, USER_LIST},
};

// 建立 tmp 目录：用来存放临时文件
pub fn create_tmp_dir() {
    let tmp_dir = PathBuf::from("tmp");
    if !tmp_dir.exists() {
        fs::create_dir(&tmp_dir).expect("Failed to create tmp directory");
    }
}

// 存储的数据结构：所有全局状态的集合
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Storage {
    pub user_list: Vec<User>,
    pub next_user_id: u32,
    pub job_list: Vec<Job>,
    pub next_job_id: u32,
    pub contest_list: Vec<Contest>,
    pub next_contest_id: u32,
    pub contest_stat_list: Vec<ContestStat>,
}

// 获取存储文件的路径
fn get_storage_path() -> PathBuf {
    let file_path = "tmp/storage.json";
    PathBuf::from(file_path)
}

// 判断存储文件是否存在
pub fn storage_file_exists() -> bool {
    let storage_path = get_storage_path();
    storage_path.exists()
}

// 创建存储文件
pub fn crate_storage_file() {
    let storage_path = get_storage_path();
    let storage = Storage {
        user_list: Vec::new(),
        next_user_id: 1,
        job_list: Vec::new(),
        next_job_id: 1,
        contest_list: Vec::new(),
        next_contest_id: 1,
        contest_stat_list: Vec::new(),
    };

    let storage_content =
        serde_json::to_string_pretty(&storage).expect("Failed to serialize storage");
    fs::write(&storage_path, storage_content).expect("Failed to write storage file");

    save_storage();
}

// 删除存储文件
pub fn delete_storage_file() {
    let storage_path = get_storage_path();
    fs::remove_file(&storage_path).expect("Failed to delete storage file");
}

// 加载存储文件到全局状态
pub fn load_storage() {
    let storage_path = get_storage_path();
    let storage_content = fs::read_to_string(&storage_path).expect("Failed to read storage file");
    let storage: Storage =
        serde_json::from_str(&storage_content).expect("Failed to parse storage file");

    *USER_LIST.lock().unwrap() = storage.user_list;
    *NEXT_USER_ID.lock().unwrap() = storage.next_user_id;
    *JOB_LIST.lock().unwrap() = storage.job_list;
    *NEXT_JOB_ID.lock().unwrap() = storage.next_job_id;
    *CONTEST_LIST.lock().unwrap() = storage.contest_list;
    *NEXT_CONTEST_ID.lock().unwrap() = storage.next_contest_id;
    *CONTEST_STAT_LIST.lock().unwrap() = storage.contest_stat_list;
}

// 保存全局状态到存储文件
pub fn save_storage() {
    let storage = Storage {
        user_list: USER_LIST.lock().unwrap().clone(),
        next_user_id: *NEXT_USER_ID.lock().unwrap(),
        job_list: JOB_LIST.lock().unwrap().clone(),
        next_job_id: *NEXT_JOB_ID.lock().unwrap(),
        contest_list: CONTEST_LIST.lock().unwrap().clone(),
        next_contest_id: *NEXT_CONTEST_ID.lock().unwrap(),
        contest_stat_list: CONTEST_STAT_LIST.lock().unwrap().clone(),
    };

    let storage_path = get_storage_path();
    let storage_content =
        serde_json::to_string_pretty(&storage).expect("Failed to serialize storage");
    fs::write(&storage_path, storage_content).expect("Failed to write storage file");
}
