//! Секретные ключи (Phase 2). status и pubkey уже рабочие:
//! без них нельзя проверить конфигурацию и зашифровать для получателя.
//! setup/unlock — заглушки до KEK-фазы.

use axum::{
    Extension, Json,
    extract::{Query, State},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::MgrState;
use crate::functions::{bad_request, inerror_res, not_found, not_implemented, valid_login};

#[derive(Debug, Serialize)]
pub struct SecretStatusResponse {
    pub configured: bool,
}

pub async fn secret_status(
    State(state): State<MgrState>,
    Extension(login): Extension<String>,
) -> Response {
    let row = sqlx::query("SELECT 1 FROM secret_keys WHERE user_login = $1")
        .bind(&login)
        .fetch_optional(&state.db)
        .await;

    match row {
        Ok(row) => Json(SecretStatusResponse {
            configured: row.is_some(),
        })
        .into_response(),
        Err(e) => {
            log::error!("SELECT secret status failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PubkeyQuery {
    pub login: String,
}

#[derive(Debug, Serialize)]
pub struct PubkeyResponse {
    pub login: String,
    /// base64 X25519 public key.
    pub public_key: String,
}

/// Публичный ключ собеседника — не секрет (как user_exists):
/// без него отправитель не сможет зашифровать для получателя.
pub async fn secret_pubkey(
    State(state): State<MgrState>,
    Query(q): Query<PubkeyQuery>,
) -> Response {
    let login = q.login.trim();
    if !valid_login(login) {
        return bad_request("Логин: 4-32 байта, [a-zA-Z0-9_-]".to_string());
    }

    let row = sqlx::query("SELECT public_key FROM secret_keys WHERE user_login = $1")
        .bind(login)
        .fetch_optional(&state.db)
        .await;

    match row {
        Ok(Some(r)) => {
            let public_key: String = r.get("public_key");
            Json(PubkeyResponse {
                login: login.to_owned(),
                public_key,
            })
            .into_response()
        }
        Ok(None) => not_found(format!("У {login} нет секретного ключа")),
        Err(e) => {
            log::error!("SELECT pubkey failed: {}", e);
            inerror_res("Ошибка БД".to_string())
        }
    }
}

pub async fn secret_setup(Extension(login): Extension<String>) -> Response {
    log::info!("secret/setup (Phase 2, заглушка): {}", login);
    not_implemented("Секретные ключи: setup появится в Фазе 2".to_string())
}

pub async fn secret_unlock(Extension(login): Extension<String>) -> Response {
    log::info!("secret/unlock (Phase 2, заглушка): {}", login);
    not_implemented("Секретные ключи: unlock появится в Фазе 2".to_string())
}
