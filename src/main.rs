mod cli;
mod config;
mod error;
mod handlers;
mod models;
mod services;
mod utils;

use crate::services::contest_service;
use crate::services::storage_service;
use actix_web::{get, middleware::Logger, post, web, App, HttpServer, Responder};
use clap::Parser;
use config::{Config, PROBLEM_ID_LIST};
use env_logger;
use log;
use serde_json;

#[get("/hello/{name}")]
async fn greet(name: web::Path<String>) -> impl Responder {
    log::info!(target: "greet_handler", "Greeting {}", name);
    format!("Hello {name}!")
}

// DO NOT REMOVE: used in automatic testing
#[post("/internal/exit")]
#[allow(unreachable_code)]
async fn exit() -> impl Responder {
    log::info!("Shutdown as requested");
    std::process::exit(0);
    format!("Exited")
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let cli = cli::Cli::parse();
    let config_str = std::fs::read_to_string(cli.config).unwrap();
    let config: Config = serde_json::from_str(&config_str).unwrap();
    let bind_address = config.server.bind_address();

    // 处理存储
    storage_service::create_tmp_dir();
    if storage_service::storage_file_exists() {
        if cli.flush_data {
            storage_service::delete_storage_file();
            storage_service::crate_storage_file();
        }
        storage_service::load_storage();
    } else {
        storage_service::crate_storage_file();
    }
    
    // 初始化问题列表
    let mut problem_id_list = PROBLEM_ID_LIST.lock().unwrap();
    for problem in config.problems.iter() {
        problem_id_list.push(problem.id);
    }
    drop(problem_id_list);

    // 添加比赛 0 的统计信息
    contest_service::add_new_contest_stat(0).unwrap();

    HttpServer::new(move || {
        App::new()
            .wrap(Logger::default())
            .app_data(web::Data::new(config.clone()))
            .configure(handlers::init)
            .route("/hello", web::get().to(|| async { "Hello World!" }))
            .service(greet)
            // DO NOT REMOVE: used in automatic testing
            .service(exit)
    })
    .bind(bind_address)?
    .run()
    .await
}
