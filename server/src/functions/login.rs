use std::sync::LazyLock;

use axum::response::IntoResponse;
use axum::{body::Body, extract::State, http::StatusCode, response::Response};
use sqlx::Row;

use crate::functions::{
    bad_request, gen_token, genrtoken, hash_pass, inerror_res, password_too_long, sha256_hex,
    valid_login, verify_pass,
};
use crate::{AuthResponse, LoginRequest, MgrState};

/// Фиктивный Argon2-хэш: проверяем пароль даже для несуществующего логина,
/// чтобы по времени ответа нельзя было определить наличие аккаунта.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| hash_pass("dummy-password-for-timing").unwrap_or_default());

fn invalid_credentials() -> Response {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new("Неверный логин или пароль".to_string()))
        .expect("static login response is valid")
}

pub async fn login_responce(
    State(state): State<MgrState>,
    axum::Json(input): axum::Json<LoginRequest>,
) -> Response {
    let login = input.login.trim();
    if !valid_login(login) {
        log::warn!("Некорректный логин при входе");
        return bad_request("Логин: 4-32 байта, [a-zA-Z0-9_-]".to_string());
    }
    log::info!("Попытка входа: {}", login);

    if password_too_long(&input.password) {
        log::warn!("Слишком длинный пароль при входе: {}", login);
        return bad_request("Пароль: максимум 128 символов".to_string());
    }

    //Ищем в БД
    let record = match sqlx::query("SELECT password_hash FROM users WHERE login = $1")
        .bind(login)
        .fetch_optional(&state.db)
        .await
    {
        Ok(rec) => rec,
        Err(e) => {
            log::error!("Ошибка БД при входе {}: {}", login, e);
            return inerror_res("Внутренняя ошибка сервера (БД)".to_string());
        }
    };

    let db_hash = match record {
        Some(row) => row.get::<String, _>("password_hash"),
        None => {
            log::warn!("Логин не найден");
            let _ = verify_pass(&input.password, &DUMMY_HASH);
            return invalid_credentials();
        }
    };

    // Сверяем хэши
    if !verify_pass(&input.password, &db_hash) {
        log::warn!("Неверный пароль для {}", login);
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header("content-type", "text/plain; charset=utf-8")
            .body(Body::new("Неверный логин или пароль".to_string()))
            .expect("static login response is valid");
    }

    log::info!("Пароль верный, выдаём токены: {}", login);

    let access_token = match gen_token(&state.secret, login).await {
        Ok(token) => token,
        Err(e) => {
            log::error!("Ошибка генерации access-токена для {}: {}", login, e);
            return inerror_res("Внутренняя ошибка сервера: ошибка создания токена".to_string());
        }
    };

    let refresh_token = genrtoken();
    let refresh_hash = sha256_hex(&refresh_token);

    let expires_at = chrono::Utc::now() + chrono::Duration::days(30);

    if let Err(e) = sqlx::query(
        "INSERT INTO sessions (user_login, refresh_token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(login)
    .bind(&refresh_hash)
    .bind(expires_at)
    .execute(&state.db)
    .await
    {
        log::error!("Не удалось сохранить сессию для {}: {}", login, e);
    }

    log::info!("Успешный вход: {}", login);

    //Отдаем токены
    let response_body = AuthResponse {
        message: "Приветствуем!".to_string(),
        access_token,
        refresh_token,
    };

    axum::Json(response_body).into_response()
}
