//! Все структуры
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub client_msg_id: Uuid,
    pub from_login: String,
    pub to_login: String,
    pub text: String,
    pub seq: i64,
    pub is_secret: bool,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
    pub revision: i64,
    pub edited_at: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl Message {
    /// Время сообщения в часовом поясе пользователя
    pub fn local_time(&self) -> String {
        self.created_at
            .with_timezone(&Local)
            .format("%H:%M")
            .to_string()
    }
}

/// Ответ на аунтефикацию
#[derive(Clone, Deserialize)]
pub struct AuthResponse {
    pub message: String,
    pub access_token: String,
    pub refresh_token: String,
}

/// Вторияная инфа о сообщении
#[derive(Debug, Clone, Deserialize)]
pub struct SendResult {
    pub id: Uuid,
    pub seq: i64,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
}

/// Ответ /api/me - инфа о текущем юзере
#[derive(Debug, Clone, Deserialize)]
pub struct Me {
    pub login: String,
    pub messages_sent: i64,
    pub messages_received: i64,
    pub messages_unread: i64,
}

/// Ответ /api/messages/latest - текущий максимальный seq юзера
#[derive(Debug, Clone, Deserialize)]
pub struct LatestSeq {
    pub seq: i64,
}

/// Ответ /api/messages/read - сколько сообщений отмечено прочитанными
#[derive(Debug, Clone, Deserialize)]
pub struct ReadRes {
    pub updated: u64,
}

/// Ответ /api/chats/delete - сколько сообщений удалено
#[derive(Debug, Clone, Deserialize)]
pub struct DeleteChatRes {
    pub updated: u64,
}

/// Ответ /api/users/exists - существует ли пользователь
#[derive(Debug, Clone, Deserialize)]
pub struct UserExists {
    pub exists: bool,
}

/// Ответ /api/secret/status - настроен ли секретный ключ
#[derive(Debug, Clone, Deserialize)]
pub struct SecretStatus {
    pub configured: bool,
}

/// Ответ /api/secret/pubkey - публичный ключ собеседника
#[derive(Debug, Clone, Deserialize)]
pub struct PubKey {
    pub login: String,
    pub public_key: String,
}

impl std::fmt::Debug for AuthResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AuthResponse { .. }")
    }
}

impl Message {
    pub fn local_date(&self) -> String {
        self.created_at
            .with_timezone(&Local)
            .format("%d.%m.%Y")
            .to_string()
    }
}
