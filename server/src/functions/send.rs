//! Отправка сообщений

use axum::Extension;
use axum::response::IntoResponse;
use axum::{body::Body, extract::State, http::StatusCode, response::Response};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::MgrState;
use crate::functions::{bad_request, inerror_res, valid_login};

#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub client_msg_id: Uuid,
    pub to_login: String,
    pub text: String,
    #[serde(default)]
    pub is_secret: bool,
}

#[derive(Debug, Serialize)]
pub struct SendMessageResponse {
    pub id: Uuid,
    pub seq: i64,
    pub revision: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn send_message(
    State(state): State<MgrState>,
    Extension(from_login): Extension<String>,
    axum::Json(input): axum::Json<SendMessageRequest>,
) -> Response {
    if input.text.trim().is_empty() {
        log::warn!("Пустое сообщение от {}", from_login);
        return bad_request("Пустое сообщение".to_string());
    }
    // Секретное поедет base64 (~1.34x) — без запаса plaintext режется до ~7.4k.
    let max_chars = if input.is_secret { 20_000 } else { 10_000 };
    if input.text.chars().count() > max_chars {
        log::warn!("Слишком длинное сообщение от {}", from_login);
        return bad_request(format!("Сообщение: максимум {max_chars} символов"));
    }

    if input.to_login == from_login {
        log::warn!("Попытка отправить сообщение самому себе: {}", from_login);
        return bad_request("Нельзя отправить сообщение самому себе".to_string());
    }
    if !valid_login(&input.to_login) {
        return bad_request("Логин получателя: 4-32 байта, [a-zA-Z0-9_-]".to_string());
    }

    let getter = sqlx::query("SELECT 1 FROM users WHERE login = $1")
        .bind(&input.to_login)
        .fetch_optional(&state.db)
        .await;

    match getter {
        Ok(Some(_)) => {}
        Ok(None) => {
            log::warn!(
                "Получатель не найден: {} (от {})",
                input.to_login,
                from_login
            );
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("content-type", "text/plain; charset=utf-8")
                .body(Body::new("Пользователь не найден".to_string()))
                .unwrap();
        }
        Err(e) => {
            log::error!("SELECT getter failed: {}", e);
            return inerror_res("Ошибка БД".to_string());
        }
    }

    let row = sqlx::query(
        r#"
        INSERT INTO messages (client_msg_id, from_login, to_login, text, is_secret)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (client_msg_id) DO UPDATE
    SET client_msg_id = EXCLUDED.client_msg_id
    WHERE messages.from_login = EXCLUDED.from_login
      AND messages.to_login = EXCLUDED.to_login
    RETURNING id, seq, revision, created_at
    "#,
    )
    .bind(input.client_msg_id)
    .bind(&from_login)
    .bind(&input.to_login)
    .bind(&input.text)
    .bind(input.is_secret)
    .fetch_optional(&state.db)
    .await;

    match row {
        Ok(Some(r)) => {
            let resp = SendMessageResponse {
                id: r.get("id"),
                seq: r.get("seq"),
                revision: r.get("revision"),
                created_at: r.get("created_at"),
            };
            log::info!(
                "Сообщение {} -> {} (seq {})",
                from_login,
                input.to_login,
                resp.seq
            );
            axum::Json(resp).into_response()
        }
        Ok(None) => {
            log::warn!("Повтор client_msg_id чужим пользователем: {}", from_login);
            bad_request("client_msg_id уже использован".to_string())
        }
        Err(e) => {
            log::error!("INSERT message failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
