mod contests;
mod jobs;
mod users;

use actix_web::web;

pub fn init(cfg: &mut web::ServiceConfig) {
    jobs::init(cfg);
    users::init(cfg);
    contests::init(cfg);
}
