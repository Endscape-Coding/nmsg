use axum::Extension;
use axum::extract::State;
use axum::response::IntoResponse;
use serde::Serialize;
use sqlx::Row;

use crate::MgrState;
use crate::functions::inerror_res;

#[derive(Debug, Serialize)]
pub struct LatestSeqResponse {
    pub seq: i64,
}

pub async fn latest_seq(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
) -> impl IntoResponse {
    let row = sqlx::query(
        r#"
        SELECT COALESCE(MAX(revision), 0) AS max_seq
        FROM messages
        WHERE from_login = $1 OR to_login = $1
        "#,
    )
    .bind(&login)
    .fetch_one(&state.db)
    .await;

    match row {
        Ok(r) => {
            let seq: i64 = r.get("max_seq");
            axum::Json(LatestSeqResponse { seq }).into_response()
        }
        Err(e) => {
            log::error!("SELECT latest seq failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}
