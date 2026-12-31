//! Записывает факт прочтения сообщения

use axum::Extension;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::MgrState;
use crate::functions::{bad_request, inerror_res};

#[derive(Debug, Deserialize)]
pub struct ReadReq {
    pub with: String,
}

#[derive(Debug, Serialize)]
pub struct ReadRes {
    pub updated: u64,
}

pub async fn read_msg(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    axum::Json(input): axum::Json<ReadReq>,
) -> Response {
    if input.with.is_empty() {
        return bad_request("Параметр 'with' пустой".to_string());
    }

    let res = sqlx::query(
        "UPDATE messages SET read_at = NOW() WHERE to_login = $1 AND from_login = $2 AND read_at IS NULL AND deleted_at IS NULL",
    )
    .bind(&login)
    .bind(&input.with)
    .execute(&state.db)
    .await;

    match res {
        Ok(r) => {
            let n = r.rows_affected();
            if n > 0 {
                log::info!("Прочитано {} сообщений: {} -> {}", n, input.with, login);
            }
            axum::Json(ReadRes { updated: n }).into_response()
        }
        Err(e) => {
            log::error!("UPDATE read failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
