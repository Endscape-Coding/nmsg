//! Синхронизация сообщений - при запросе отдает сообщения из БД для синхронизации с клиентом.

use axum::Extension;
use axum::extract::{Query, State};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::MgrState;
use crate::functions::inerror_res;

#[derive(Debug, Deserialize)]
pub struct SyncQuery {
    pub since_seq: i64,

    #[serde(default)]
    pub with: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MessageItem {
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

pub async fn sync_msg(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    Query(q): Query<SyncQuery>,
) -> impl IntoResponse {
    let limit: i64 = 500;

    let rows = sqlx::query(
        r#"
        SELECT id, client_msg_id, from_login, to_login, text, seq, is_secret, created_at, read_at,
               revision, edited_at, deleted_at
        FROM messages
        WHERE (from_login = $1 OR to_login = $1)
          AND revision > $2
          AND ($3::text IS NULL
               OR ((from_login = $1 AND to_login = $3)
                   OR (from_login = $3 AND to_login = $1)))
        ORDER BY revision ASC
        LIMIT $4
        "#,
    )
    .bind(&login)
    .bind(q.since_seq)
    .bind(q.with.as_deref())
    .bind(limit)
    .fetch_all(&state.db)
    .await;

    match rows {
        Ok(rows) => {
            let messages: Vec<MessageItem> = rows
                .into_iter()
                .map(|r| MessageItem {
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
            axum::Json(messages).into_response()
        }
        Err(e) => {
            log::error!("SELECT messages failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
