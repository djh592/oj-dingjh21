use crate::error::OJError;
use crate::models::user::{PostUser, User, NEXT_USER_ID, USER_LIST};

// 用户名 => 用户 ID
pub fn user_name_to_id(name: &str) -> Result<Option<u32>, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };

    for user in lock.iter() {
        if user.name == name {
            return Ok(Some(user.id));
        }
    }

    Ok(None)
}

// 获取所有用户的 ID
pub fn get_all_user_ids() -> Result<Vec<u32>, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };
    let user_ids: Vec<u32> = lock.iter().map(|user| user.id).collect();
    Ok(user_ids)
}

// 获取下一个用户 ID
fn get_next_user_id() -> Result<u32, OJError> {
    let mut lock = match NEXT_USER_ID.lock() {
        Ok(lock) => lock,
        Err(_) => {
            return Err(OJError::Internal(
                "Failed to lock next user id.".to_string(),
            ))
        }
    };

    let new_id = *lock;
    *lock += 1;

    Ok(new_id)
}

// 用户名是否存在
pub fn user_name_exists(name: &str) -> Result<bool, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };

    Ok(lock.iter().any(|user| user.name == name))
}

// 用户 ID 是否存在
pub fn user_id_exists(id: u32) -> Result<bool, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };

    Ok(lock.iter().any(|user| user.id == id))
}

// 根据用户 ID 获取用户
pub fn get_user_by_id(id: u32) -> Result<User, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };

    let user = lock
        .iter()
        .find(|user| user.id == id)
        .ok_or(OJError::NotFound(format!("User {} not found.", id)))?;

    Ok(user.clone())
}

pub fn post_user(post_user: &PostUser) -> Result<User, OJError> {
    if user_name_exists(&post_user.name)? {
        return Err(OJError::InvalidArgument(format!(
            "User name {} already exists.",
            post_user.name
        )));
    }

    let mut lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };

    if let Some(id) = post_user.id {
        let user = lock
            .iter_mut()
            .find(|user| user.id == id)
            .ok_or(OJError::NotFound(format!("User {} not found.", id)))?;
        user.name = post_user.name.clone();
        Ok(user.clone())
    } else {
        let next_id = get_next_user_id()?;
        let user = User {
            id: next_id,
            name: post_user.name.clone(),
        };
        lock.push(user.clone());
        Ok(user)
    }
}

// 获取用户列表
pub fn get_user_list() -> Result<Vec<User>, OJError> {
    let lock = match USER_LIST.lock() {
        Ok(lock) => lock,
        Err(_) => return Err(OJError::Internal("Failed to lock user list.".to_string())),
    };
    let mut user_list = lock.clone();
    drop(lock);

    // 按照 ID 升序排列
    user_list.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(user_list)
}
