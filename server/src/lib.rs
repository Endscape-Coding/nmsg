//! Все структурки именно здесь
pub use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
pub use serde::{Deserialize, Serialize};
pub use sqlx::PgPool;

pub mod functions;

pub use axum::{routing::{get, post}, middleware, Router};
pub use crate::functions::{
    login_responce, reg_responce, refresh_responce, logout_responce, auth_mware, me,
    user_exists, send_message, edit_message, delete_message, delete_chat, sync_msg, latest_seq,
    history_msg, read_msg, ratelimit_mware, user_ratelimit_mware, secret_status, secret_pubkey,
    secret_setup, secret_unlock, RateLimiter,
};
pub use thiserror::Error;

/// Ответ на аунтефикацию: выдает поздравление и токены
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub message: String,
    pub access_token: String,
    pub refresh_token: String,
}

/// Инфа о токене
#[derive(Debug, Serialize, Deserialize)]
pub struct TokenData {
    sub: String,
    exp: usize,
}

/// Ошибки
#[derive(Debug, Error)]
pub enum Errors {
    #[error("JWT error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),

    #[error("Argon2 error: {0}")]
    Argon2(#[from] argon2::Error),
}

/// Запрос на логин: логин пароль
#[derive(Debug, Deserialize, Clone, Zeroize, ZeroizeOnDrop)]
pub struct LoginRequest {
    pub login: String,
    pub password: String,
}

/// Запрос на регистрацию: так же логин пароль
#[derive(Debug, Deserialize, Clone, Zeroize, ZeroizeOnDrop)]
pub struct RegRequest {
    pub login: String,
    pub password: String,
}

/// Состояние БД, лимитера и секретного ключа
#[derive(Clone)]
pub struct MgrState {
    pub db: PgPool,
    pub limiter: RateLimiter,
    pub secret: Zeroizing<String>,
}

/// Запрос на обновление токена
#[derive(Debug, Deserialize,  Zeroize, ZeroizeOnDrop)]
pub struct RefreshRequest {
    pub refresh_token: String,
}
