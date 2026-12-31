//! Регистрация

use axum::response::IntoResponse;
use axum::{body::Body, extract::State, http::StatusCode, response::Response};

use crate::functions::{
    bad_request, gen_token, genrtoken, hash_pass, inerror_res, password_error, sha256_hex,
    valid_login,
};
use crate::{AuthResponse, MgrState, RegRequest};

pub async fn reg_responce(
    State(state): State<MgrState>,
    axum::Json(input): axum::Json<RegRequest>,
) -> Response {
    let login = input.login.trim();
    if !valid_login(login) {
        log::warn!("Некорректный логин при регистрации");
        return bad_request("Логин: 4-32 байта, [a-zA-Z0-9_-]".to_string());
    }

    if let Some(err) = password_error(&input.password) {
        log::warn!("Пароль отклонён при регистрации {}: {}", login, err);
        return bad_request(err.to_string());
    }

    log::info!("Новый юзер: {}", login);

    //Хешируем пароль
    let password_hash = match hash_pass(&input.password) {
        Ok(hash) => hash,
        Err(e) => {
            log::error!("Ошибка хэширования пароля для {}: {}", login, e);
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .header("content-type", "text/plain; charset=utf-8")
                .body(Body::new("Ошибка хэширования.".to_string()))
                .unwrap();
        }
    };

    //Пишем юзера в БД
    let user_result = sqlx::query("INSERT INTO users (login, password_hash) VALUES ($1, $2)")
        .bind(login)
        .bind(&password_hash)
        .execute(&state.db)
        .await;

    if let Err(e) = user_result {
        log::warn!("Регистрация отклонена для {}: {}", login, e);
        return Response::builder()
            .status(StatusCode::CONFLICT)
            .header("content-type", "text/plain; charset=utf-8")
            .body(Body::new("Логин занят.".to_string()))
            .unwrap();
    }

    //Создаем ему токен
    let access_token = match gen_token(&state.secret, login).await {
        Ok(token) => token,
        Err(e) => {
            log::error!("Ошибка генерации access-токена для {}: {}", login, e);
            return inerror_res("Create token error".to_string());
        }
    };

    //Создаем ему длительный токен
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

    log::info!("Пользователь зарегистрирован: {}", login);

    //Отдаем все клиенту
    let response_body = AuthResponse {
        message: format!("Поздравляю с регистрацией, {login}!"),
        access_token,
        refresh_token,
    };

    axum::Json(response_body).into_response()
}
