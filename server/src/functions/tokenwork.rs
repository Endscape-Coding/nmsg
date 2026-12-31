//! Работа с токенами - генерит и отзывает токены

use jsonwebtoken::{EncodingKey, Header, encode};
use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

use crate::Errors;
use crate::TokenData;

use crate::functions::{inerror_res, sha256_hex};

use axum::response::IntoResponse;
use axum::{body::Body, extract::State, http::StatusCode, response::Response};
use sqlx::Row;

use crate::{AuthResponse, MgrState, RefreshRequest};

pub async fn gen_token(secret: &Zeroizing<String>, lgn: &str) -> Result<String, Errors> {
    let expiration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as usize
        + 900;

    let tokendata = TokenData {
        sub: lgn.to_owned(),
        exp: expiration,
    };

    let token = encode(
        &Header::default(),
        &tokendata,
        &EncodingKey::from_secret(secret.as_bytes()).expect("Error"),
    )?;

    Ok(token)
}

pub fn genrtoken() -> String {
    let mut bytes = [0u8; 32];
    rand::fill(&mut bytes);

    let mut token = String::with_capacity(64);
    for b in bytes {
        let _ = write!(token, "{b:02x}");
    }
    token
}

pub async fn refresh_responce(
    State(state): State<MgrState>,
    axum::Json(input): axum::Json<RefreshRequest>,
) -> Response {
    let lookup = sha256_hex(&input.refresh_token);

    // Просроченные сессии больше никто не чистит; индекс уже есть.
    let _ = sqlx::query("DELETE FROM sessions WHERE expires_at < NOW()")
        .execute(&state.db)
        .await;

    //Ищем сессию и проверяем время
    let row = match sqlx::query(
        "SELECT user_login FROM sessions WHERE refresh_token_hash = $1 AND expires_at > NOW()",
    )
    .bind(&lookup)
    .fetch_optional(&state.db)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            log::error!("Ошибка БД при проверке refresh: {}", e);
            return inerror_res("Ошибка БД".to_string());
        }
    };

    let user_login: String = match row {
        Some(r) => r.get("user_login"),
        None => {
            log::warn!("Refresh token истёк или неверный");
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .header("content-type", "text/plain; charset=utf-8")
                .body(Body::new("Refresh token истёк или неверный".to_string()))
                .unwrap();
        }
    };

    //Генерим новые токены
    let new_access = match gen_token(&state.secret, &user_login).await {
        Ok(t) => t,
        Err(e) => {
            log::error!("Ошибка генерации access-токена для {}: {}", user_login, e);
            return inerror_res("Ошибка генерации токена".to_string());
        }
    };
    let new_refresh = genrtoken();
    let new_hash = sha256_hex(&new_refresh);
    let expires_at = chrono::Utc::now() + chrono::Duration::days(30);

    //Убираем старое добавляем новое
    let mut tx = match state.db.begin().await {
        Ok(tx) => tx,
        Err(_) => return inerror_res("Ошибка смены токена".to_string()),
    };

    if let Err(e) = sqlx::query("DELETE FROM sessions WHERE refresh_token_hash = $1")
        .bind(&lookup)
        .execute(&mut *tx)
        .await
    {
        log::error!("Ошибка БД при операции DELETE (refresh): {}", e);
        return inerror_res("Ошибка БД".to_string());
    }

    if let Err(e) = sqlx::query(
        "INSERT INTO sessions (user_login, refresh_token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(&user_login)
    .bind(&new_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    {
        log::error!("Ошибка БД при операции INSERT (refresh): {}", e);
        return inerror_res("Ошибка БД".to_string());
    }

    if let Err(e) = tx.commit().await {
        log::error!("Ошибка БД при коммите refresh: {}", e);
        return inerror_res("Ошибка БД".to_string());
    }

    log::info!("Токены обновлены: {}", user_login);

    axum::Json(AuthResponse {
        message: "Токены обновлены!".to_string(),
        access_token: new_access,
        refresh_token: new_refresh,
    })
    .into_response()
}
