//! Общие помощники для интеграционных тестов.
//!
//! Каждый тест поднимает собственный HTTP-сервер на случайном порту и работает
//! с настоящей PostgreSQL из `DATABASE_URL` (см. `.env.test`). Тесты запускаются
//! параллельно, поэтому доступ к общей базе сериализуется через advisory lock:
//! пока один тест держит блокировку, остальные ждут в `spawn_app`.

// Некоторые помощники используются не во всех тестовых бинарниках.
#![allow(dead_code)]

use std::net::SocketAddr;

use reqwest::Client;
use serde_json::{Value, json};
use sqlx::postgres::PgConnection;
use sqlx::{Connection, PgPool};
use tokio::net::TcpListener;

/// Ключ advisory-блокировки, под которым тесты монопольно работают с базой.
/// Значение произвольное, главное — совпадать во всех тестовых бинарниках.
const TEST_DB_LOCK_KEY: i64 = 0x6e6d_7367; // ASCII "nmsg"

pub struct App {
    pub addr: SocketAddr,
    pub client: Client,
    pub db: PgPool,
    /// Соединение, удерживающее advisory lock. Пока жив `App`, другие тесты
    /// не могут изменить общую тестовую базу. Поле объявлено последним, чтобы
    /// пул соединений закрывался раньше, чем снимется блокировка.
    _lock: PgConnection,
}

impl App {
    /// Полный URL эндпоинта на тестовом сервере.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Регистрирует пользователя и возвращает JSON с токенами.
    /// Используется как предусловие почти во всех тестах.
    pub async fn register(&self, login: &str, password: &str) -> Value {
        let resp = self
            .client
            .post(self.url("/api/reg"))
            .json(&json!({ "login": login, "password": password }))
            .send()
            .await
            .expect("reg request failed");

        assert!(
            resp.status().is_success(),
            "reg failed for {login}: {:?}",
            resp.text().await
        );

        resp.json().await.expect("reg response is not JSON")
    }

    /// Логинит уже зарегистрированного пользователя.
    pub async fn login(&self, login: &str, password: &str) -> Value {
        let resp = self
            .client
            .post(self.url("/api/login"))
            .json(&json!({ "login": login, "password": password }))
            .send()
            .await
            .expect("login request failed");

        assert!(
            resp.status().is_success(),
            "login failed for {login}: {:?}",
            resp.text().await
        );

        resp.json().await.expect("login response is not JSON")
    }

    /// Отправляет обычное (не секретное) сообщение и проверяет успех запроса.
    pub async fn send_msg(
        &self,
        token: &str,
        to: &str,
        text: &str,
        client_id: uuid::Uuid,
    ) -> Value {
        self.send_msg_with_secret(token, to, text, client_id, false)
            .await
    }

    /// Отправляет сообщение с явным флагом `is_secret`.
    pub async fn send_msg_with_secret(
        &self,
        token: &str,
        to: &str,
        text: &str,
        client_id: uuid::Uuid,
        is_secret: bool,
    ) -> Value {
        let resp = self
            .client
            .post(self.url("/api/messages"))
            .bearer_auth(token)
            .json(&json!({
                "client_msg_id": client_id,
                "to_login": to,
                "text": text,
                "is_secret": is_secret
            }))
            .send()
            .await
            .expect("send request failed");

        assert!(
            resp.status().is_success(),
            "send failed: {:?}",
            resp.text().await
        );

        resp.json().await.expect("send response is not JSON")
    }
}

/// Поднимает тестовое приложение: миграции, чистая БД, роутер на свободном порту.
pub async fn spawn_app() -> App {
    load_test_env();

    let base_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL must be set for tests (см. .env.test)");

    // 1. Захватываем эксклюзивную блокировку на тестовую базу.
    //    Благодаря этому тесты не мешают друг другу, даже запускаясь параллельно.
    let mut lock = PgConnection::connect(&base_url)
        .await
        .expect("connect db (advisory lock)");

    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(TEST_DB_LOCK_KEY)
        .execute(&mut lock)
        .await
        .expect("acquire test db lock");

    let db = PgPool::connect(&base_url).await.expect("connect db");

    // 2. Приводим схему к актуальной версии. Миграции идемпотентны и
    //    выполняются под блокировкой, поэтому гонок нет.
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("apply migrations");

    // 3. Чистим данные, оставшиеся от предыдущих тестов.
    sqlx::query("TRUNCATE TABLE secret_keys, messages, sessions, users RESTART IDENTITY CASCADE")
        .execute(&db)
        .await
        .expect("truncate");

    // 4. Собираем роутер точно так же, как в main.rs, чтобы тесты проверяли
    //    реальную конфигурацию маршрутов и middleware.
    let state = nmsg_server::MgrState {
        db: db.clone(),
        limiter: nmsg_server::functions::RateLimiter::new(),
        secret: nmsg_server::Zeroizing::new(
            std::env::var("SECRET_KEY").expect("SECRET_KEY must be set for tests"),
        ),
    };

    let protected = axum::Router::new()
        .route("/api/me", axum::routing::get(nmsg_server::functions::me))
        .route(
            "/api/logout",
            axum::routing::post(nmsg_server::functions::logout_responce),
        )
        .route(
            "/api/users/exists",
            axum::routing::get(nmsg_server::functions::user_exists),
        )
        .route(
            "/api/messages/sync",
            axum::routing::get(nmsg_server::functions::sync_msg),
        )
        .route(
            "/api/messages/latest",
            axum::routing::get(nmsg_server::functions::latest_seq),
        )
        .route(
            "/api/messages/history",
            axum::routing::get(nmsg_server::functions::history_msg),
        )
        .route(
            "/api/messages/read",
            axum::routing::post(nmsg_server::functions::read_msg),
        )
        .route(
            "/api/messages/edit",
            axum::routing::post(nmsg_server::functions::edit_message),
        )
        .route(
            "/api/messages/delete",
            axum::routing::post(nmsg_server::functions::delete_message),
        )
        .route(
            "/api/chats/delete",
            axum::routing::post(nmsg_server::functions::delete_chat),
        )
        .route(
            "/api/messages",
            axum::routing::post(nmsg_server::functions::send_message),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            nmsg_server::functions::user_ratelimit_mware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            nmsg_server::functions::auth_mware,
        ));

    let secret = axum::Router::new()
        .route(
            "/api/secret/status",
            axum::routing::get(nmsg_server::functions::secret_status),
        )
        .route(
            "/api/secret/pubkey",
            axum::routing::get(nmsg_server::functions::secret_pubkey),
        )
        .route(
            "/api/secret/setup",
            axum::routing::post(nmsg_server::functions::secret_setup),
        )
        .route(
            "/api/secret/unlock",
            axum::routing::post(nmsg_server::functions::secret_unlock),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            nmsg_server::functions::user_ratelimit_mware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            nmsg_server::functions::auth_mware,
        ));

    let auth = axum::Router::new()
        .route(
            "/api/login",
            axum::routing::post(nmsg_server::functions::login_responce),
        )
        .route(
            "/api/reg",
            axum::routing::post(nmsg_server::functions::reg_responce),
        )
        .route(
            "/api/refresh",
            axum::routing::post(nmsg_server::functions::refresh_responce),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            nmsg_server::functions::ratelimit_mware,
        ));

    let server = axum::Router::new()
        .merge(auth)
        .merge(protected)
        .merge(secret)
        .with_state(state);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        axum::serve(
            listener,
            server.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });

    App {
        addr,
        client: Client::new(),
        db,
        _lock: lock,
    }
}

/// Загружает тестовые переменные из `.env.test`.
/// Переменные, заданные снаружи, имеют приоритет.
///
/// Намеренно не читаем `.env`: тесты очищают таблицы, и подхватывать из него
/// рабочую базу было бы опасно.
fn load_test_env() {
    dotenvy::from_filename(".env.test").ok();
}

/// Уникальное имя пользователя, помещающееся в ограничение логина (4..=32).
pub fn unique(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();

    // Например: "alice_1765480000123_7" — коротко и уникально в пределах прогона.
    format!("{prefix}_{ts}_{n}")
}
