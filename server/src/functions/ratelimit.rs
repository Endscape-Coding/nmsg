use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::MgrState;
use crate::functions::{
    CLEAN_EVERY, LOGIN_LIMIT, MESSAGE_LIMIT, MESSAGE_SYNC_LIMIT, REFRESH_LIMIT, REG_LIMIT,
    SECRET_UNLOCK_LIMIT, USERCHECK_LIMIT, WINDOW, too_many_requests,
};

#[derive(Clone)]
pub struct RateLimiter {
    hits: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    last_cleanup: Arc<Mutex<Instant>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            hits: Arc::new(Mutex::new(HashMap::new())),
            last_cleanup: Arc::new(Mutex::new(Instant::now())),
        }
    }

    pub fn allow(&self, key: &str, limit: usize, window: Duration) -> bool {
        if limit == 0 {
            return false;
        }

        let now = Instant::now();

        let mut hits = match self.hits.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let times = hits.entry(key.to_owned()).or_default();
        times.retain(|t| now.duration_since(*t) < window);

        if times.len() >= limit {
            return false;
        }
        times.push(now);
        drop(hits);

        self.maybe_cleanup(now, window);

        true
    }

    fn maybe_cleanup(&self, now: Instant, window: Duration) {
        let mut last = match self.last_cleanup.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if now.duration_since(*last) < CLEAN_EVERY {
            return;
        }
        *last = now;
        drop(last);

        let mut hits = match self.hits.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        hits.retain(|_, times| {
            times.retain(|t| now.duration_since(*t) < window);
            !times.is_empty()
        });
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

fn route_limit(path: &str) -> Option<usize> {
    match path {
        "/api/reg" => Some(REG_LIMIT),
        "/api/login" => Some(LOGIN_LIMIT),
        "/api/refresh" => Some(REFRESH_LIMIT),
        "/api/messages"
        | "/api/messages/edit"
        | "/api/messages/delete"
        | "/api/chats/delete" => Some(MESSAGE_LIMIT),
        "/api/messages/sync" | "/api/messages/history" | "/api/messages/read" => {
            Some(MESSAGE_SYNC_LIMIT)
        }
        "/api/users/exists" => Some(USERCHECK_LIMIT),
        "/api/secret/pubkey" => Some(USERCHECK_LIMIT),
        "/api/secret/setup" | "/api/secret/unlock" => Some(SECRET_UNLOCK_LIMIT),
        _ => None,
    }
}

fn client_ip(req: &Request) -> Option<IpAddr> {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip())
}

/// Проверяет лимит и, если он исчерпан, возвращает готовый ответ 429.
fn enforce(state: &MgrState, key: String, limit: usize) -> Option<Response> {
    if state.limiter.allow(&key, limit, WINDOW) {
        return None;
    }
    log::warn!("Rate limit превышен: {} (лимит {})", key, limit);
    Some(too_many_requests(
        "Слишком много запросов. Попробуйте позже.".to_string(),
    ))
}

pub async fn ratelimit_mware(State(state): State<MgrState>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();

    let Some(limit) = route_limit(&path) else {
        return next.run(req).await;
    };

    let Some(ip) = client_ip(&req) else {
        return next.run(req).await;
    };

    if let Some(too_many) = enforce(&state, format!("{path}:{ip}"), limit) {
        return too_many;
    }

    next.run(req).await
}

/// Лимит для запросов, прошедших аутентификацию.
///
/// Ключ — логин, а не адрес: смена IP не должна давать новый бюджет.
/// Подключается внутренним слоем относительно `auth_mware`, чтобы логин
/// уже лежал в extensions.
pub async fn user_ratelimit_mware(
    State(state): State<MgrState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_owned();

    let Some(limit) = route_limit(&path) else {
        return next.run(req).await;
    };

    let key = match req.extensions().get::<String>().cloned() {
        Some(login) => format!("{path}:user:{login}"),
        // Сюда можно попасть только при ошибке конфигурации слоёв:
        // деградируем до лимита по адресу, но не пропускаем без ограничений.
        None => match client_ip(&req) {
            Some(ip) => format!("{path}:{ip}"),
            None => return next.run(req).await,
        },
    };

    if let Some(too_many) = enforce(&state, key, limit) {
        return too_many;
    }

    next.run(req).await
}
