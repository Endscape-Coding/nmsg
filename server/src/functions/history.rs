use axum::Extension;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::MgrState;
use crate::functions::{bad_request, inerror_res, HISTORY_LIMIT};

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    /// Собеседник
    pub with: String,
    /// Сколько последних сообщений вернуть
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    HISTORY_LIMIT
}

#[derive(Debug, Serialize)]
pub struct HistoryItem {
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

pub async fn history_msg(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    Query(q): Query<HistoryQuery>,
) -> Response {
    if q.with.is_empty() {
        return bad_request("Параметр 'with' пустой".to_string());
    }

    let limit = q.limit.clamp(1, 500);

    let rows = sqlx::query(
        r#"
        SELECT id, client_msg_id, from_login, to_login, text, seq, is_secret, created_at, read_at,
               revision, edited_at, deleted_at
        FROM messages
        WHERE ((from_login = $1 AND to_login = $2)
            OR (from_login = $2 AND to_login = $1))
          AND deleted_at IS NULL
        ORDER BY seq DESC
        LIMIT $3
        "#,
    )
    .bind(&login)
    .bind(&q.with)
    .bind(limit as i64)
    .fetch_all(&state.db)
    .await;

    match rows {
        Ok(rows) => {
            let mut messages: Vec<HistoryItem> = rows
                .into_iter()
                .map(|r| HistoryItem {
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
                })
                .collect();
            messages.reverse();
            axum::Json(messages).into_response()
        }
        Err(e) => {
            log::error!("SELECT history failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
