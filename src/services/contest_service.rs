use std::cmp::Ordering;

use crate::config::{self, Problem, ProblemType};
use crate::error::OJError;
use crate::models::job::JobResult;
use crate::models::{
    contest::{
        Contest, ContestRank, ContestStat, PostContest, ScoringRule, TieBreaker, CONTEST_LIST,
        CONTEST_STAT_LIST, NEXT_CONTEST_ID,
    },
    job::{Job, JOB_LIST},
    user::USER_LIST,
};
use crate::services::user_service;

use super::job_service::get_all_jobs;

// 更新下一个比赛 id 并及时关锁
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

// 获取比赛统计信息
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

// 添加提交到比赛统计信息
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

// 刷新比赛统计信息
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

// 添加新的比赛统计信息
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

// 提交比赛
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

// 获取所有比赛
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

// 获取比赛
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

// 删除比赛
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

// 获取最高分的提交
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

// 获取评分提交
fn get_scoring_jobs(
    job_list: &Vec<Job>,
    contest_id: u32,
    user_id_list: &Vec<u32>,
    problem_list: &Vec<Problem>,
    scoring_rule: ScoringRule,
) -> Vec<Job> {
    let problem_id_list: Vec<u32> = problem_list.iter().map(|p| p.id).collect();

    let mut scoring_job_list = Vec::new();
    match scoring_rule {
        ScoringRule::Latest => {
            for user_id in user_id_list.iter() {
                for problem_id in problem_id_list.iter() {
                    if let Some(job) = get_latest_job(job_list, contest_id, *user_id, *problem_id) {
                        scoring_job_list.push(job.clone());
                    }
                }
            }
        }
        ScoringRule::Highest => {
            for user_id in user_id_list.iter() {
                for problem_id in problem_id_list.iter() {
                    if let Some(job) = get_heighest_job(job_list, contest_id, *user_id, *problem_id)
                    {
                        scoring_job_list.push(job.clone());
                    }
                }
            }
        }
    }
    
    scoring_job_list
}

// 获取用户最新提交时间
fn get_user_latest_submission_time(job_list: &Vec<Job>, user_id: u32) -> Option<String> {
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

// 获取最快时间
fn get_min_times(contest_id: u32, problem: &Problem) -> Vec<u64> {
    let mut min_times = Vec::new();
    let job_list = get_all_jobs().unwrap();
    let accept_jobs: Vec<_> = job_list
        .iter()
        .filter(|j| j.submission.contest_id == contest_id && j.result == JobResult::Accepted)
        .collect();

    for (idx, case) in problem.cases.iter().enumerate() {
        let min_time = accept_jobs
            .iter()
            .filter(|j| j.submission.problem_id == problem.id)
            .map(|j| j.cases[idx + 1].time)
            .min()
            .unwrap_or(case.time_limit);
        min_times.push(min_time);
    }

    min_times
}

// 获取用户分数
fn get_user_scores(
    job_list: &Vec<Job>,
    user_id: u32,
    problems: &Vec<Problem>,
) -> Result<Vec<f64>, OJError> {
    let mut user_jobs = Vec::new();
    for job in job_list.iter() {
        if job.submission.user_id == user_id {
            user_jobs.push(job);
        }
    }
    let mut scores = Vec::new();

    for problem in problems.iter() {
        if let Some(job) = user_jobs
            .iter()
            .find(|j| j.submission.problem_id == problem.id)
        {
            let mut score = job.score;
            if job.result == JobResult::Accepted && problem.ty == ProblemType::DynamicRanking {
                let ratio = problem.misc.dynamic_ranking_ratio.ok_or(OJError::Internal(
                    "Missing dynamic ranking ratio.".to_string(),
                ))?;
                let score_list = problem.cases.iter().map(|c| c.score).collect();
                let min_time_list = get_min_times(job.submission.contest_id, problem);
                score += job.get_dynamic_score(ratio, &score_list, &min_time_list)?;
            }
            scores.push(score);
        } else {
            scores.push(0.0);
        }
    }

    Ok(scores)
}

// 用来排序的辅助结构
struct ContestRankItem {
    user_id: u32,
    tot_score: f64,
    latest_submission_time: Option<String>,
    tot_submission_count: u32,
    scores: Vec<f64>,
}

// 比较两个 ContestRankItem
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

// 获取排名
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

// 获取排名列表
pub fn get_ranklist(
    contest_id: u32,
    scoring_rule: ScoringRule,
    tie_breaker: Option<TieBreaker>,
) -> Result<Vec<ContestRank>, OJError> {
    let (user_ids, problems) = if contest_id == 0 {
        let all_user_ids = user_service::get_all_user_ids()?;
        let all_problems = config::get_all_problems()?;
        (all_user_ids, all_problems)
    } else {
        let contest = get_contest_by_id(contest_id)?;
        let problems = config::get_problem_by_ids(&contest.problem_ids)?;
        (contest.user_ids, problems)
    };
    let contest_stat = get_contest_stat(contest_id)?;

    let lock = match JOB_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock job list.".to_string())),
    };

    let job_list = get_scoring_jobs(&lock, contest_id, &user_ids, &problems, scoring_rule);

    drop(lock);

    let mut item_list = Vec::new();
    for user_id in user_ids.iter() {
        let latest_submission_time = get_user_latest_submission_time(&job_list, *user_id);
        let tot_submission_count = get_user_tot_submission_count(&contest_stat, *user_id);
        let scores = get_user_scores(&job_list, *user_id, &problems)?;
        let tot_score = scores.iter().sum();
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
