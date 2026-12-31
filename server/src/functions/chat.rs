//! Удаление переписки (чата) целиком

use axum::Extension;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::MgrState;
use crate::functions::{bad_request, inerror_res, valid_login};

#[derive(Debug, Deserialize)]
pub struct DeleteChatRequest {
    pub with: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteChatResponse {
    pub updated: u64,
}

pub async fn delete_chat(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    axum::Json(input): axum::Json<DeleteChatRequest>,
) -> Response {
    let peer = input.with.trim();
    if peer.is_empty() {
        return bad_request("Параметр 'with' пустой".to_string());
    }
    if !valid_login(peer) {
        return bad_request("Логин собеседника: 4-32 байта, [a-zA-Z0-9_-]".to_string());
    }
    if peer == login {
        return bad_request("Нельзя удалить чат с самим собой".to_string());
    }

    let res = sqlx::query(
        r#"
        UPDATE messages
        SET text = '',
            deleted_at = COALESCE(deleted_at, NOW()),
            edited_at = NULL,
            revision = nextval('messages_revision_seq')
        WHERE ((from_login = $1 AND to_login = $2)
            OR (from_login = $2 AND to_login = $1))
          AND deleted_at IS NULL
        "#,
    )
    .bind(&login)
    .bind(peer)
    .execute(&state.db)
    .await;

    match res {
        Ok(r) => {
            let n = r.rows_affected();
            log::info!("Чат удалён: {} <-> {} ({} сообщений)", login, peer, n);
            axum::Json(DeleteChatResponse { updated: n }).into_response()
        }
        Err(e) => {
            log::error!("UPDATE delete chat failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
