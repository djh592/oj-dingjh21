use actix_web::{get, post, web, HttpResponse, Responder, ResponseError};

use crate::models::user::PostUser;
use crate::services::storage_service;
use crate::services::user_service::{self, get_user_list};

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(web::scope("/users").service(post_user).service(get_users));
}

#[post("")]
async fn post_user(body: web::Json<PostUser>) -> impl Responder {
    let user = match user_service::post_user(&body) {
        Ok(user) => user,
        Err(err) => return err.error_response(),
    };

    storage_service::save_storage();
    HttpResponse::Ok().json(user)
}

#[get("")]
async fn get_users() -> impl Responder {
    let user_list = match get_user_list() {
        Ok(user_list) => user_list,
        Err(err) => return err.error_response(),
    };

    storage_service::save_storage();
    HttpResponse::Ok().json(user_list)
}
