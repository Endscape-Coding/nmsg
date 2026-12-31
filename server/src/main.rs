//! Главный файл: импортирует lib(структуры) подключается к БД и создает роуты.

use nmsg_server::{functions::*, MgrState, PgPool, Router, get, post, middleware};
use rust_embed::RustEmbed;
use zeroize::Zeroizing;

#[derive(RustEmbed)]
#[folder = "."]
#[include = "log4rs.yaml"]
struct Asset;

/// Главная функция
#[tokio::main]
async fn main() {
    init_logging();

    dotenvy::dotenv().ok();
    log::info!("Nmsg server v{}", env!("CARGO_PKG_VERSION"));

    let secret = std::env::var("SECRET_KEY").unwrap_or_default();
    if secret.len() < 32 {
        log::error!("SECRET_KEY не задан или короче 32 байт ({})", secret.len());
        eprintln!("Сгенерируйте: openssl rand -base64 32  →  .env");
        std::process::exit(1);
    }

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL должен быть в .env");

    // Подключаемся к БД
    log::info!("Подключение к базе данных...");
    let pool = match PgPool::connect(&database_url).await {
        Ok(pool) => {
            log::info!("База данных подключена");
            pool
        }
        Err(e) => {
            log::error!("Не удалось подключиться к базе данных: {}", e);
            std::process::exit(1);
        }
    };

    log::info!("Применение миграций...");
    if let Err(e) = sqlx::migrate!("./migrations").run(&pool).await {
        log::error!("Не удалось применить миграции: {}", e);
        std::process::exit(1);
    }
    log::info!("Миграции применены");

    let state = MgrState {
        db: pool,
        limiter: RateLimiter::new(),
        secret: Zeroizing::new(secret),
    };

    let protected = Router::new()
        .route("/api/me", get(me))
        .route("/api/logout", post(logout_responce))
        .route("/api/users/exists", get(user_exists))
        .route("/api/messages/sync", get(sync_msg))
        .route("/api/messages/latest", get(latest_seq))
        .route("/api/messages/history", get(history_msg))
        .route("/api/messages/read", post(read_msg))
        .route("/api/messages/edit", post(edit_message))
        .route("/api/messages/delete", post(delete_message))
        .route("/api/chats/delete", post(delete_chat))
        .route("/api/messages", post(send_message))

        //Все что идет через лимитер
        .route_layer(middleware::from_fn_with_state(state.clone(), user_ratelimit_mware))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth_mware));

    let secret = Router::new()
        .route("/api/secret/status", get(secret_status))
        .route("/api/secret/pubkey", get(secret_pubkey))
        .route("/api/secret/setup", post(secret_setup))
        .route("/api/secret/unlock", post(secret_unlock))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            user_ratelimit_mware,
        ))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth_mware));

    let auth = Router::new()
        .route("/api/login", post(login_responce))
        .route("/api/reg", post(reg_responce))
        //Тоже ходит под лимитером
        .route("/api/refresh", post(refresh_responce))
        .route_layer(middleware::from_fn_with_state(state.clone(), ratelimit_mware));

    let server = Router::new()
        .merge(auth)
        .merge(protected)
        .merge(secret)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    log::info!("Сервер запущен на порту 8080. База данных подключена.");
    axum::serve(
        listener,
        server.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .unwrap();
}

fn init_logging() {
    let config = match Asset::get("log4rs.yaml") {
        Some(file) => file,
        None => {
            eprintln!("log4rs.yaml не найден во встроенных ресурсах");
            return;
        }
    };

    let text = match std::str::from_utf8(config.data.as_ref()) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("log4rs.yaml содержит невалидный UTF-8: {}", e);
            return;
        }
    };

    let raw: log4rs::config::RawConfig = match serde_yaml::from_str(text) {
        Ok(raw) => raw,
        Err(e) => {
            eprintln!("Не удалось разобрать log4rs.yaml: {}", e);
            return;
        }
    };

    if let Err(e) = std::fs::create_dir_all("logs") {
        eprintln!("Не удалось создать каталог logs: {}", e);
        return;
    }

    match log4rs::init_raw_config(raw) {
        Ok(()) => log::info!("Логирование инициализировано"),
        Err(e) => eprintln!("Не удалось инициализировать логирование: {}", e),
    }
}
