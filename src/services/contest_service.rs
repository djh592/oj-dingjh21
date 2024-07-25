use std::cmp::Ordering;

use crate::config::{self, Problem};
use crate::error::OJError;
use crate::models::{
    contest::{
        Contest, ContestRank, ContestStat, PostContest, ScoringRule, TieBreaker, CONTEST_LIST,
        CONTEST_STAT_LIST, NEXT_CONTEST_ID,
    },
    job::{Job, JOB_LIST},
    user::USER_LIST,
};
use crate::services::user_service;

pub fn get_next_contest_id() -> Result<u32, OJError> {
    let mut lock = match NEXT_CONTEST_ID.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock next contest id.".to_string(),
            ))
        }
    };

    let new_id = *lock;
    *lock += 1;

    Ok(new_id)
}

pub fn get_contest_stat(contest_id: u32) -> Result<ContestStat, OJError> {
    let lock = match CONTEST_STAT_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest stat list.".to_string(),
            ))
        }
    };

    let contest_stat =
        lock.iter()
            .find(|c| c.contest_id == contest_id)
            .ok_or(OJError::NotFound(format!(
                "ContestStat {} not found.",
                contest_id
            )))?;

    Ok(contest_stat.clone())
}

pub fn add_submission_to_contest_stat(
    contest_id: u32,
    user_id: u32,
    problem_id: u32,
) -> Result<(), OJError> {
    let mut lock = match CONTEST_STAT_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest stat list.".to_string(),
            ))
        }
    };

    let contest_stat =
        lock.iter_mut()
            .find(|c| c.contest_id == contest_id)
            .ok_or(OJError::NotFound(format!(
                "ContestStat {} not found.",
                contest_id
            )))?;

    contest_stat.add_item(user_id, problem_id);

    Ok(())
}

pub fn refersh_contest_stat(contest_id: u32) -> Result<(), OJError> {
    let mut lock = match CONTEST_STAT_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest stat list.".to_string(),
            ))
        }
    };

    let contest_stat =
        lock.iter_mut()
            .find(|c| c.contest_id == contest_id)
            .ok_or(OJError::NotFound(format!(
                "ContestStat {} not found.",
                contest_id
            )))?;

    contest_stat.refresh();

    Ok(())
}

pub fn add_new_contest_stat(contest_id: u32) -> Result<(), OJError> {
    let mut lock = match CONTEST_STAT_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest stat list.".to_string(),
            ))
        }
    };

    let new_stat = ContestStat::new(contest_id);
    lock.push(new_stat);

    Ok(())
}

pub fn post_contest(
    post_contest: &PostContest,
    problem_list: &Vec<Problem>,
) -> Result<Contest, OJError> {
    let mut contest_lock = match CONTEST_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest list.".to_string(),
            ))
        }
    };

    if let Some(post_id) = post_contest.id {
        // 0 是不可以 post 的 id
        if post_id == 0 {
            return Err(OJError::InvalidArgument("Invalid contest id".to_string()));
        }

        // 检查比赛是否存在
        let contest = contest_lock
            .iter_mut()
            .find(|c| c.id == post_id)
            .ok_or(OJError::NotFound(format!("Contest {} not found.", post_id)))?;

        // 检查用户是否存在
        let user_lock = match USER_LIST.lock() {
            Ok(lock) => lock,
            Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
        };
        for user_id in post_contest.user_ids.iter() {
            if !user_lock.iter().any(|u| u.id == *user_id) {
                return Err(OJError::NotFound(format!("User {} not found.", user_id)));
            }
        }

        // 检查题目是否存在
        for problem_id in post_contest.problem_ids.iter() {
            if !problem_list.iter().any(|p| p.id == *problem_id) {
                return Err(OJError::NotFound(format!(
                    "Problem {} not found.",
                    problem_id
                )));
            }
        }

        // 更新比赛信息
        contest.name = post_contest.name.clone();
        contest.from = post_contest.from.clone();
        contest.to = post_contest.to.clone();
        contest.problem_ids = post_contest.problem_ids.clone();
        contest.user_ids = post_contest.user_ids.clone();
        contest.submission_limit = post_contest.submission_limit;

        // 刷新比赛统计信息
        refersh_contest_stat(post_id)?;

        Ok(contest.clone())
    } else {
        let new_id = get_next_contest_id()?;
        let new_contest = Contest {
            id: new_id,
            name: post_contest.name.clone(),
            from: post_contest.from.clone(),
            to: post_contest.to.clone(),
            problem_ids: post_contest.problem_ids.clone(),
            user_ids: post_contest.user_ids.clone(),
            submission_limit: post_contest.submission_limit,
        };
        contest_lock.push(new_contest.clone());

        // 添加新的比赛统计信息
        add_new_contest_stat(new_id)?;

        Ok(new_contest)
    }
}

pub fn get_contests() -> Result<Vec<Contest>, OJError> {
    let lock = match CONTEST_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest list.".to_string(),
            ))
        }
    };

    // 按照 ID 升序排列
    let mut contest_list = lock.clone();
    contest_list.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(contest_list)
}

pub fn get_contest_by_id(id: u32) -> Result<Contest, OJError> {
    let lock = match CONTEST_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock contest list.".to_string(),
            ))
        }
    };

    let contest = lock
        .iter()
        .find(|c| c.id == id)
        .ok_or(OJError::NotFound(format!("Contest {} not found.", id)))?;

    Ok(contest.clone())
}

fn get_latest_job(
    job_list: &Vec<Job>,
    contest_id: u32,
    user_id: u32,
    problem_id: u32,
) -> Option<&Job> {
    job_list
        .iter()
        .filter(|j| {
            j.submission.contest_id == contest_id
                && j.submission.user_id == user_id
                && j.submission.problem_id == problem_id
        })
        .max_by(|a, b| a.created_time.partial_cmp(&b.created_time).unwrap())
}

fn get_heighest_job(
    job_list: &Vec<Job>,
    contest_id: u32,
    user_id: u32,
    problem_id: u32,
) -> Option<&Job> {
    job_list
        .iter()
        .filter(|j| {
            j.submission.contest_id == contest_id
                && j.submission.user_id == user_id
                && j.submission.problem_id == problem_id
        })
        .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap())
}

fn get_scoring_jobs<'a>(
    job_list: &'a Vec<Job>,
    contest_id: u32,
    user_id_list: &'a Vec<u32>,
    problem_id_list: &'a Vec<u32>,
    scoring_rule: ScoringRule,
) -> Vec<&'a Job> {
    let mut scoring_job_list = Vec::new();
    match scoring_rule {
        ScoringRule::Latest => {
            for user_id in user_id_list.iter() {
                for problem_id in problem_id_list.iter() {
                    if let Some(job) = get_latest_job(job_list, contest_id, *user_id, *problem_id) {
                        scoring_job_list.push(job);
                    }
                }
            }
        }
        ScoringRule::Highest => {
            for user_id in user_id_list.iter() {
                for problem_id in problem_id_list.iter() {
                    if let Some(job) = get_heighest_job(job_list, contest_id, *user_id, *problem_id)
                    {
                        scoring_job_list.push(job);
                    }
                }
            }
        }
    }
    scoring_job_list
}

fn get_user_tot_score(job_list: &Vec<&Job>, user_id: u32) -> f64 {
    job_list
        .iter()
        .filter(|j| j.submission.user_id == user_id)
        .map(|j| j.score)
        .sum()
}

fn get_user_latest_submission_time(job_list: &Vec<&Job>, user_id: u32) -> Option<String> {
    job_list
        .iter()
        .filter(|j| j.submission.user_id == user_id)
        .map(|j| j.created_time.clone())
        .max()
}

fn get_user_tot_submission_count(contest_stat: &ContestStat, user_id: u32) -> u32 {
    contest_stat
        .items
        .iter()
        .filter(|item| item.user_id == user_id)
        .map(|item| item.submission_count)
        .sum()
}

fn get_user_scores(job_list: &Vec<&Job>, user_id: u32, problem_ids: &Vec<u32>) -> Vec<f64> {
    let mut user_jobs = Vec::new();
    for job in job_list.iter() {
        if job.submission.user_id == user_id {
            user_jobs.push(job);
        }
    }
    let mut scores = Vec::new();
    for problem_id in problem_ids.iter() {
        if let Some(job) = user_jobs
            .iter()
            .find(|j| j.submission.problem_id == *problem_id)
        {
            scores.push(job.score);
        } else {
            scores.push(0.0);
        }
    }
    scores
}

struct ContestRankItem {
    user_id: u32,
    tot_score: f64,
    latest_submission_time: Option<String>,
    tot_submission_count: u32,
    scores: Vec<f64>,
}

fn compare_rank_item(
    a: &ContestRankItem,
    b: &ContestRankItem,
    tie_breaker: Option<TieBreaker>,
) -> Ordering {
    if a.tot_score > b.tot_score {
        return Ordering::Less;
    } else if a.tot_score < b.tot_score {
        return Ordering::Greater;
    } else {
        match tie_breaker {
            Some(TieBreaker::SubmissionCount) => {
                if a.tot_submission_count < b.tot_submission_count {
                    return Ordering::Less;
                } else if a.tot_submission_count > b.tot_submission_count {
                    return Ordering::Greater;
                } else {
                    return Ordering::Equal;
                }
            }
            Some(TieBreaker::SubmissionTime) => {
                if a.latest_submission_time < b.latest_submission_time {
                    return Ordering::Less;
                } else if a.latest_submission_time > b.latest_submission_time {
                    return Ordering::Greater;
                } else {
                    return Ordering::Equal;
                }
            }
            Some(TieBreaker::UserId) => {
                if a.user_id < b.user_id {
                    return Ordering::Less;
                } else if a.user_id > b.user_id {
                    return Ordering::Greater;
                } else {
                    return Ordering::Equal;
                }
            }
            None => {
                return Ordering::Equal;
            }
        }
    }
}

fn get_ranks(item_list: &Vec<ContestRankItem>, tie_breaker: Option<TieBreaker>) -> Vec<u32> {
    let mut ranks = Vec::new();
    let mut idx = 1;
    let mut last_item = match item_list.first() {
        Some(item) => item,
        None => return ranks,
    };
    let mut last_rank = idx;
    ranks.push(idx);
    for item in item_list.iter().skip(1) {
        idx += 1;
        if compare_rank_item(item, last_item, tie_breaker) == Ordering::Equal {
            ranks.push(last_rank);
        } else {
            last_rank = idx;
            ranks.push(idx);
        }
        last_item = item;
    }
    ranks
}

pub fn get_ranklist(
    contest_id: u32,
    scoring_rule: ScoringRule,
    tie_breaker: Option<TieBreaker>,
) -> Result<Vec<ContestRank>, OJError> {
    let (user_ids, problem_ids) = if contest_id == 0 {
        let all_user_ids = user_service::get_all_user_ids()?;
        let all_problem_ids = config::get_all_problem_ids()?;
        (all_user_ids, all_problem_ids)
    } else {
        let contest = get_contest_by_id(contest_id)?;
        (contest.user_ids, contest.problem_ids)
    };
    let contest_stat = get_contest_stat(contest_id)?;

    let lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock job list.".to_string())),
    };

    let job_list = get_scoring_jobs(&lock, contest_id, &user_ids, &problem_ids, scoring_rule);

    let mut item_list = Vec::new();
    for user_id in user_ids.iter() {
        let tot_score = get_user_tot_score(&job_list, *user_id);
        let latest_submission_time = get_user_latest_submission_time(&job_list, *user_id);
        let tot_submission_count = get_user_tot_submission_count(&contest_stat, *user_id);
        let scores = get_user_scores(&job_list, *user_id, &problem_ids);
        let item = ContestRankItem {
            user_id: *user_id,
            tot_score,
            latest_submission_time,
            tot_submission_count,
            scores,
        };
        item_list.push(item);
    }

    // 从小到大排序
    item_list.sort_by(|a, b| compare_rank_item(a, b, tie_breaker));

    let ranks = get_ranks(&item_list, tie_breaker);

    let mut rank_list = Vec::new();

    for (item, rank) in item_list.iter().zip(ranks.iter()) {
        let rank_item = ContestRank {
            user: user_service::get_user_by_id(item.user_id).unwrap(),
            rank: *rank,
            scores: item.scores.clone(),
        };
        rank_list.push(rank_item);
    }

    Ok(rank_list)
}
