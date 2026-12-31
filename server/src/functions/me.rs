use axum::Extension;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sqlx::Row;

use crate::MgrState;
use crate::functions::inerror_res;

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub login: String,
    pub messages_sent: i64,
    pub messages_received: i64,
    pub messages_unread: i64,
}

pub async fn me(State(state): State<MgrState>, Extension(login): Extension<String>) -> Response {
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE from_login = $1) AS messages_sent,
            COUNT(*) FILTER (WHERE to_login = $1) AS messages_received,
            COUNT(*) FILTER (WHERE to_login = $1 AND read_at IS NULL) AS messages_unread
        FROM messages
        WHERE from_login = $1 OR to_login = $1
        "#,
    )
    .bind(&login)
    .fetch_one(&state.db)
    .await;

    match row {
        Ok(r) => axum::Json(MeResponse {
            login,
            messages_sent: r.get("messages_sent"),
            messages_received: r.get("messages_received"),
            messages_unread: r.get("messages_unread"),
        })
        .into_response(),
        Err(e) => {
            log::error!("SELECT me stats failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
