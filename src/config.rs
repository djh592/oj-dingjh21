use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::error::OJError;

lazy_static! {
    pub static ref PROBLEM_LIST: Arc<Mutex<Vec<Problem>>> = Arc::new(Mutex::new(Vec::new()));
}

pub fn get_all_problems() -> Result<Vec<Problem>, OJError> {
    let lock = match PROBLEM_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock problem id list.".to_string(),
            ))
        }
    };
    Ok(lock.clone())
}

pub fn get_problem_by_ids(id_list: &Vec<u32>) -> Result<Vec<Problem>, OJError> {
    let lock = match PROBLEM_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock problem id list.".to_string(),
            ))
        }
    };
    let mut problems = Vec::new();
    for id in id_list.iter() {
        let problem = lock.iter().find(|problem| problem.id == *id);
        match problem {
            Some(problem) => problems.push(problem.clone()),
            None => return Err(OJError::NotFound(format!("Problem {} not found.", id))),
        }
    }
    Ok(problems)
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ProblemType {
    Standard,
    Strict,
    Spj,
    DynamicRanking,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Case {
    pub score: f64,
    pub input_file: PathBuf,
    pub answer_file: PathBuf,
    pub time_limit: u64,
    pub memory_limit: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LanguageConfig {
    pub name: String,
    pub file_name: String,
    pub command: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub problems: Vec<Problem>,
    pub languages: Vec<LanguageConfig>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ServerConfig {
    bind_address: Option<String>,
    bind_port: Option<u16>,
}

impl ServerConfig {
    pub fn bind_address(&self) -> (String, u16) {
        (
            self.bind_address.clone().unwrap_or("127.0.0.1".to_string()),
            self.bind_port.unwrap_or(12345),
        )
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Problem {
    pub id: u32,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: ProblemType,
    pub misc: Misc,
    pub cases: Vec<Case>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Misc {
    pub packing: Option<Vec<Vec<u32>>>,
    pub special_judge: Option<Vec<String>>,
    pub dynamic_ranking_ratio: Option<f64>,
}
