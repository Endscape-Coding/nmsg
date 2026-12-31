//! Пропускает в приватные функции
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{DecodingKey, Validation, decode};

use crate::{MgrState, TokenData};

pub async fn auth_mware(
    State(state): State<MgrState>,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let path = req.uri().path().to_owned();

    let token = match req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
    {
        Some(token) => token,
        None => {
            log::warn!("Запрос без Bearer-токена: {}", path);
            return Err(StatusCode::UNAUTHORIZED);
        }
    };

    let decoding_key = match DecodingKey::from_secret(state.secret.as_bytes()) {
        Ok(key) => key,
        Err(e) => {
            log::error!("Не удалось создать ключ для проверки токена: {}", e);
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let token_data = match decode::<TokenData>(token, &decoding_key, &Validation::default()) {
        Ok(data) => data,
        Err(e) => {
            log::warn!("Невалидный токен на {}: {}", path, e);
            return Err(StatusCode::UNAUTHORIZED);
        }
    };

    req.extensions_mut().insert(token_data.claims.sub);

    Ok(next.run(req).await)
}
