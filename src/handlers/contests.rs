use actix_web::{get, post, web, HttpResponse, Responder, ResponseError};

use crate::config::Config;
use crate::models::contest::{PostContest, QueryParams, ScoringRule};
use crate::services::contest_service;
use crate::services::storage_service;

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/contests")
            .service(post_contest)
            .service(get_contests)
            .service(get_contest_by_id)
            .service(get_ranklist),
    );
}

#[post("")]
async fn post_contest(body: web::Json<PostContest>, config: web::Data<Config>) -> impl Responder {
    match contest_service::post_contest(&body, &config.problems) {
        Ok(contest) => {
            storage_service::save_storage();
            HttpResponse::Ok().json(contest)
        }
        Err(err) => err.error_response(),
    }
}

#[get("")]
async fn get_contests() -> impl Responder {
    match contest_service::get_contests() {
        Ok(contests) => {
            storage_service::save_storage();
            HttpResponse::Ok().json(contests)
        }
        Err(err) => err.error_response(),
    }
}

#[get("/{contest_id}")]
async fn get_contest_by_id(contest_id: web::Path<u32>) -> impl Responder {
    match contest_service::get_contest_by_id(*contest_id) {
        Ok(contest) => {
            storage_service::save_storage();
            HttpResponse::Ok().json(contest)
        }
        Err(err) => err.error_response(),
    }
}

#[get("/{contest_id}/ranklist")]
pub async fn get_ranklist(
    query: web::Query<QueryParams>,
    contest_id: web::Path<u32>,
) -> impl Responder {
    println!("query: {:?}", query);

    let scoring_rule = query.scoring_rule.unwrap_or(ScoringRule::Latest);

    let tie_breaker = query.tie_breaker;

    match contest_service::get_ranklist(*contest_id, scoring_rule, tie_breaker) {
        Ok(ranklist) => {
            storage_service::save_storage();
            HttpResponse::Ok().json(ranklist)
        }
        Err(err) => err.error_response(),
    }
}
