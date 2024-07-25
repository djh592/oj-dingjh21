use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::error::OJError;

lazy_static! {
    pub static ref PROBLEM_ID_LIST: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
}

pub fn get_all_problem_ids() -> Result<Vec<u32>, OJError> {
    let lock = match PROBLEM_ID_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock problem id list.".to_string(),
            ))
        }
    };
    Ok(lock.clone())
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

#[test]
fn test_deserialize_config() {
    let config_str = r#"
    {
        "server": {
            "bind_address": "127.0.0.1",
            "bind_port": 12345
        },
        "problems": [
            {
                "id": 0,
                "name": "aplusb",
                "type": "standard",
                "cases": [
                    {
                        "score": 50.0,
                        "input_file": "./data/aplusb/1.in",
                        "answer_file": "./data/aplusb/1.ans",
                        "time_limit": 1000000,
                        "memory_limit": 1048576
                    },
                    {
                        "score": 50.0,
                        "input_file": "./data/aplusb/2.in",
                        "answer_file": "./data/aplusb/2.ans",
                        "time_limit": 1000000,
                        "memory_limit": 1048576
                    }
                ]
            }
        ],
        "languages": [
            {
                "name": "Rust",
                "file_name": "main.rs",
                "command": ["rustc", "-C", "opt-level=2", "-o", "%OUTPUT%", "%INPUT%"]
            }
        ]
    }
    "#;

    let config: Config = serde_json::from_str(config_str).unwrap();
    assert_eq!(config.server.bind_address, Some("127.0.0.1".to_string()));
    assert_eq!(config.server.bind_port, Some(12345));
    assert_eq!(config.problems.len(), 1);
    assert_eq!(config.problems[0].id, 0);
    assert_eq!(config.problems[0].name, "aplusb");
    assert_eq!(config.problems[0].ty, ProblemType::Standard);
    assert_eq!(config.problems[0].cases.len(), 2);
    assert_eq!(config.problems[0].cases[0].score, 50.0);
    assert_eq!(
        config.problems[0].cases[0].input_file,
        PathBuf::from("./data/aplusb/1.in")
    );
    assert_eq!(
        config.problems[0].cases[0].answer_file,
        PathBuf::from("./data/aplusb/1.ans")
    );
    assert_eq!(config.problems[0].cases[0].time_limit, 1000000);
    assert_eq!(config.problems[0].cases[0].memory_limit, 1048576);
    assert_eq!(config.languages.len(), 1);
    assert_eq!(config.languages[0].name, "Rust");
    assert_eq!(config.languages[0].file_name, "main.rs");
    assert_eq!(
        config.languages[0].command,
        ["rustc", "-C", "opt-level=2", "-o", "%OUTPUT%", "%INPUT%"]
    );
}
