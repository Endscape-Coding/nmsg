//! Редактирование и удаление сообщений

use axum::Extension;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::MgrState;
use crate::functions::{bad_request, inerror_res, not_found};

#[derive(Debug, Deserialize)]
pub struct EditMessageRequest {
    pub id: Uuid,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct DeleteMessageRequest {
    pub id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub id: Uuid,
    pub client_msg_id: Uuid,
    pub from_login: String,
    pub to_login: String,
    pub text: String,
    pub seq: i64,
    pub is_secret: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub read_at: Option<chrono::DateTime<chrono::Utc>>,
    pub revision: i64,
    pub edited_at: Option<chrono::DateTime<chrono::Utc>>,
    pub deleted_at: Option<chrono::DateTime<chrono::Utc>>,
}

fn row_to_message(r: sqlx::postgres::PgRow) -> MessageResponse {
    MessageResponse {
        id: r.get("id"),
        client_msg_id: r.get("client_msg_id"),
        from_login: r.get("from_login"),
        to_login: r.get("to_login"),
        text: r.get("text"),
        seq: r.get("seq"),
        is_secret: r.get("is_secret"),
        created_at: r.get("created_at"),
        read_at: r.get("read_at"),
        revision: r.get("revision"),
        edited_at: r.get("edited_at"),
        deleted_at: r.get("deleted_at"),
    }
}

pub async fn edit_message(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    axum::Json(input): axum::Json<EditMessageRequest>,
) -> Response {
    if input.text.trim().is_empty() {
        log::warn!("Пустая правка сообщения от {}", login);
        return bad_request("Пустое сообщение".to_string());
    }

    let existing = sqlx::query(
        "SELECT is_secret, deleted_at FROM messages WHERE id = $1 AND from_login = $2",
    )
    .bind(input.id)
    .bind(&login)
    .fetch_optional(&state.db)
    .await;

    let (is_secret, deleted_at) = match existing {
        Ok(Some(r)) => (r.get::<bool, _>("is_secret"), r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")),
        Ok(None) => {
            log::warn!("Правка чужого или несуществующего сообщения: {}", input.id);
            return not_found("Сообщение не найдено".to_string());
        }
        Err(e) => {
            log::error!("SELECT message for edit failed: {}", e);
            return inerror_res("Ошибка БД".to_string());
        }
    };

    if deleted_at.is_some() {
        log::warn!("Правка удалённого сообщения: {}", input.id);
        return bad_request("Сообщение удалено".to_string());
    }

    let max_chars = if is_secret { 20_000 } else { 10_000 };
    if input.text.chars().count() > max_chars {
        log::warn!("Слишком длинная правка сообщения от {}", login);
        return bad_request(format!("Сообщение: максимум {max_chars} символов"));
    }

    let row = sqlx::query(
        r#"
        UPDATE messages
        SET text = $1, edited_at = NOW(), revision = nextval('messages_revision_seq')
        WHERE id = $2 AND from_login = $3 AND deleted_at IS NULL
        RETURNING id, client_msg_id, from_login, to_login, text, seq, is_secret,
                  created_at, read_at, revision, edited_at, deleted_at
        "#,
    )
        .bind(&input.text)
        .bind(input.id)
        .bind(&login)
        .fetch_optional(&state.db)
        .await;

    match row {
        Ok(Some(r)) => {
            log::info!("Сообщение отредактировано: {} ({})", input.id, login);
            axum::Json(row_to_message(r)).into_response()
        }
        Ok(None) => not_found("Сообщение не найдено".to_string()),
        Err(e) => {
            log::error!("UPDATE message edit failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}

pub async fn delete_message(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    axum::Json(input): axum::Json<DeleteMessageRequest>,
) -> Response {
    let row = sqlx::query(
        r#"
        UPDATE messages
        SET text = '',
            deleted_at = COALESCE(deleted_at, NOW()),
            edited_at = CASE WHEN deleted_at IS NULL THEN NULL ELSE edited_at END,
            revision = CASE WHEN deleted_at IS NULL
                            THEN nextval('messages_revision_seq')
                            ELSE revision END
        WHERE id = $1 AND from_login = $2
        RETURNING id, client_msg_id, from_login, to_login, text, seq, is_secret,
                  created_at, read_at, revision, edited_at, deleted_at
        "#,
    )
        .bind(input.id)
        .bind(&login)
        .fetch_optional(&state.db)
        .await;

    match row {
        Ok(Some(r)) => {
            log::info!("Сообщение удалено: {} ({})", input.id, login);
            axum::Json(row_to_message(r)).into_response()
        }
        Ok(None) => {
            log::warn!("Удаление чужого или несуществующего сообщения: {}", input.id);
            not_found("Сообщение не найдено".to_string())
        }
        Err(e) => {
            log::error!("UPDATE message delete failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
