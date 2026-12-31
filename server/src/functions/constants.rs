//! Все константы. Можете использовать как конфиг, настраивать как угодно.

use std::time::Duration;
/// Длина окна, в течение которого считаются запросы
pub const WINDOW: Duration = Duration::from_secs(60);

/// Сколько попыток входа разрешено с одного адреса за WINDOW.
pub const LOGIN_LIMIT: usize = 10;

/// Сколько регистраций разрешено с одного адреса за WINDOW
pub const REG_LIMIT: usize = 5;

/// Сколько проверок существования логина разрешено за WINDOW
pub const USERCHECK_LIMIT: usize = 50;

/// Сколько обновлений токена разрешено с одного адреса за WINDOW
pub const REFRESH_LIMIT: usize = 20;

/// Сколько сообщений разрешено отправить одному пользователю за WINDOW
pub const MESSAGE_LIMIT: usize = 60;

/// Тяжёлых запросов (sync/history/read) за окно для одного пользователя.
pub const MESSAGE_SYNC_LIMIT: usize = 240;

/// Как часто подчищать просроченные записи rate limiter
pub const CLEAN_EVERY: Duration = Duration::from_secs(300);

/// Минимальная длина пароля в символах.
pub const PASSWORD_MIN_CHARS: usize = 4;

/// Максимальная длина пароля в символах.
pub const PASSWORD_MAX_CHARS: usize = 128;

/// Попыток разблокировки секретного кода за окно.
pub const SECRET_UNLOCK_LIMIT: usize = 3;

/// Блокировка после исчерпания попыток разблокировки.
pub const SECRET_LOCK_TIME: Duration = Duration::from_secs(60);

/// Полная блокировка после N неудачных попыток (восстановление — отдельный канал).
pub const SECRET_HARD_LOCK: usize = 20;

/// Лимит по запросу истории сообщений
pub const HISTORY_LIMIT: usize = 50;
