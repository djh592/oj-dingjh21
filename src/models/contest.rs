use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

use crate::models::user::User;

lazy_static! {
    pub static ref CONTEST_LIST: Arc<Mutex<Vec<Contest>>> = Arc::new(Mutex::new(Vec::new()));
    pub static ref NEXT_CONTEST_ID: Arc<Mutex<u32>> = Arc::new(Mutex::new(1));
    pub static ref CONTEST_STAT_LIST: Arc<Mutex<Vec<ContestStat>>> =
        Arc::new(Mutex::new(Vec::new()));
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostContest {
    pub id: Option<u32>,
    pub name: String,
    pub from: String,
    pub to: String,
    pub problem_ids: Vec<u32>,
    pub user_ids: Vec<u32>,
    pub submission_limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contest {
    pub id: u32,
    pub name: String,
    pub from: String,
    pub to: String,
    pub problem_ids: Vec<u32>,
    pub user_ids: Vec<u32>,
    pub submission_limit: u32,
}

impl Contest {
    // 判断比赛是否已经开始
    pub fn is_started(&self) -> bool {
        let now = chrono::Utc::now().naive_utc();
        let from = chrono::DateTime::parse_from_rfc3339(&self.from)
            .unwrap()
            .naive_utc();
        now >= from
    }

    // 判断比赛是否已经结束
    pub fn is_ended(&self) -> bool {
        let now = chrono::Utc::now().naive_utc();
        let to = chrono::DateTime::parse_from_rfc3339(&self.to)
            .unwrap()
            .naive_utc();
        now >= to
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatItem {
    pub user_id: u32,
    pub problem_id: u32,
    pub submission_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContestStat {
    pub contest_id: u32,
    pub items: Vec<StatItem>,
}

impl ContestStat {
    pub fn new(contest_id: u32) -> Self {
        Self {
            contest_id,
            items: Vec::new(),
        }
    }

    pub fn refresh(&mut self) {
        self.items.clear();
    }

    pub fn add_item(&mut self, user_id: u32, problem_id: u32) {
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.user_id == user_id && item.problem_id == problem_id)
        {
            item.submission_count += 1;
        } else {
            self.items.push(StatItem {
                user_id,
                problem_id,
                submission_count: 1,
            });
        }
    }

    pub fn get_submission_count(&self, user_id: u32, problem_id: u32) -> u32 {
        self.items
            .iter()
            .find(|item| item.user_id == user_id && item.problem_id == problem_id)
            .map_or(0, |item| item.submission_count)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ScoringRule {
    Latest,
    Highest,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TieBreaker {
    UserId,
    SubmissionTime,
    SubmissionCount,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct QueryParams {
    pub scoring_rule: Option<ScoringRule>,
    pub tie_breaker: Option<TieBreaker>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ContestRank {
    pub user: User,
    pub rank: u32,
    pub scores: Vec<f64>,
}
