use axum::Extension;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Serialize;

use crate::functions::{inerror_res, sha256_hex};
use crate::{MgrState, RefreshRequest};

#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    pub message: String,
}

pub async fn logout_responce(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
    axum::Json(input): axum::Json<RefreshRequest>,
) -> Response {
    let lookup = sha256_hex(&input.refresh_token);

    let result =
        sqlx::query("DELETE FROM sessions WHERE refresh_token_hash = $1 AND user_login = $2")
            .bind(&lookup)
            .bind(&login)
            .execute(&state.db)
            .await;

    if let Err(e) = result {
        log::error!("Ошибка БД при удалении сессии {}: {}", login, e);
        return inerror_res("Ошибка БД".to_string());
    }

    log::info!("Выход из системы: {}", login);

    let response_body = LogoutResponse {
        message: "Вы вышли из системы!".to_string(),
    };

    axum::Json(response_body).into_response()
}
