use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::MgrState;
use crate::functions::{inerror_res, valid_login};

#[derive(Debug, Deserialize)]
pub struct ExistsQuery {
    pub login: String,
}

#[derive(Debug, Serialize)]
pub struct ExistsResponse {
    pub exists: bool,
}

pub async fn user_exists(State(state): State<MgrState>, Query(q): Query<ExistsQuery>) -> Response {
    let login = q.login.trim();
    if !valid_login(login) {
        return axum::Json(ExistsResponse { exists: false }).into_response();
    }
    let row = sqlx::query("SELECT 1 FROM users WHERE login = $1")
        .bind(login)
        .fetch_optional(&state.db)
        .await;

    match row {
        Ok(user) => axum::Json(ExistsResponse {
            exists: user.is_some(),
        })
        .into_response(),
        Err(e) => {
            log::error!("SELECT user exists failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
