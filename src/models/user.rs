use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

lazy_static! {
    pub static ref USER_LIST: Arc<Mutex<Vec<User>>> = Arc::new(Mutex::new(vec![User {
        id: 0,
        name: "root".to_string(),
    }]));
    pub static ref NEXT_USER_ID: Arc<Mutex<u32>> = Arc::new(Mutex::new(1));
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostUser {
    pub id: Option<u32>,
    pub name: String,
}
