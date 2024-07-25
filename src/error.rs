use actix_web::{HttpResponse, ResponseError};
use serde::Serialize;
use std::fmt;

// 内部错误类型，可以转换为 ResponseError
#[derive(Debug, Serialize)]
pub enum OJError {
    InvalidArgument(String),
    InvalidState(String),
    NotFound(String),
    RateLimit(String),
    External(String),
    Internal(String),
}

impl fmt::Display for OJError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OJError::InvalidArgument(_) => write!(f, "ERR_INVALID_ARGUMENT"),
            OJError::InvalidState(_) => write!(f, "ERR_INVALID_STATE"),
            OJError::NotFound(_) => write!(f, "ERR_NOT_FOUND"),
            OJError::RateLimit(_) => write!(f, "ERR_RATE_LIMIT"),
            OJError::External(_) => write!(f, "ERR_EXTERNAL"),
            OJError::Internal(_) => write!(f, "ERR_INTERNAL"),
        }
    }
}

impl ResponseError for OJError {
    fn error_response(&self) -> HttpResponse {
        match self {
            OJError::InvalidArgument(msg) => HttpResponse::BadRequest().json(ErrorResponse {
                reason: self.to_string(),
                code: 1,
                message: msg.clone(),
            }),
            OJError::InvalidState(msg) => HttpResponse::BadRequest().json(ErrorResponse {
                reason: self.to_string(),
                code: 2,
                message: msg.clone(),
            }),
            OJError::NotFound(msg) => HttpResponse::NotFound().json(ErrorResponse {
                reason: self.to_string(),
                code: 3,
                message: msg.clone(),
            }),
            OJError::RateLimit(msg) => HttpResponse::BadRequest().json(ErrorResponse {
                reason: self.to_string(),
                code: 4,
                message: msg.clone(),
            }),
            OJError::External(msg) => HttpResponse::InternalServerError().json(ErrorResponse {
                reason: self.to_string(),
                code: 5,
                message: msg.clone(),
            }),
            OJError::Internal(msg) => HttpResponse::InternalServerError().json(ErrorResponse {
                reason: self.to_string(),
                code: 6,
                message: msg.clone(),
            }),
        }
    }
}

#[derive(Serialize)]
struct ErrorResponse {
    reason: String,
    code: i32,
    message: String,
}
