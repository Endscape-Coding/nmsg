//! Работа с локальным кэшем сообщений

use std::path::Path;

use crate::Result;
use crate::models::Message;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS messages (
    id            TEXT PRIMARY KEY,
    client_msg_id TEXT NOT NULL,
    from_login    TEXT NOT NULL,
    to_login      TEXT NOT NULL,
    text          TEXT NOT NULL,
    seq           INTEGER NOT NULL,
    is_secret     INTEGER NOT NULL DEFAULT 0,
    created_at    TEXT NOT NULL,
    read_at       TEXT,
    revision      INTEGER NOT NULL DEFAULT 0,
    edited_at     TEXT,
    deleted_at    TEXT
);
CREATE INDEX IF NOT EXISTS idx_messages_peer ON messages (from_login, to_login, seq);
CREATE INDEX IF NOT EXISTS idx_messages_seq ON messages (seq);

CREATE TABLE IF NOT EXISTS drafts (
    peer TEXT PRIMARY KEY,
    text TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub struct Storage {
    conn: Connection,
}

/// Список чатов
#[derive(Debug, Clone)]
pub struct ChatSummary {
    pub peer: String,
    pub order_seq: i64,
    pub unread: i64,
    pub last_time: Option<String>,
}

impl Storage {
    /// Открывает БД по заданному клиентом пути.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        prepare_database_file(path)?;
        let conn = Connection::open(path)?;
        let storage = Self::connect(conn)?;
        secure_sidecar_files(path);
        Ok(storage)
    }

    /// Заготовка под будущую KEK-фазу.
    /// В plain-SQLite сборке не притворяемся, что файл зашифрован.
    pub fn open_encrypted(_path: &Path, _key_hex: &str) -> Result<Self> {
        Err("Шифрование локальной БД (SQLCipher) не включено в этой сборке".into())
    }

    /// Открывает изолированное in-memory хранилище для тестов и временных профилей.
    pub fn open_in_memory() -> Result<Self> {
        Self::connect(Connection::open_in_memory()?)
    }

    /// Подключение БД
    fn connect(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "secure_delete", "ON")?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    /// Заполнение БД сообщениями
    pub fn put_messages(&mut self, batch: &[Message]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO messages
                    (id, client_msg_id, from_login, to_login, text,
                     seq, is_secret, created_at, read_at,
                     revision, edited_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT (id) DO UPDATE SET
                    text = excluded.text,
                    seq = excluded.seq,
                    revision = excluded.revision,
                    edited_at = excluded.edited_at,
                    deleted_at = excluded.deleted_at,
                    read_at = COALESCE(messages.read_at, excluded.read_at)
                 WHERE excluded.revision >= messages.revision",
            )?;
            for m in batch {
                if m.deleted_at.is_some() {
                    tx.execute(
                        "DELETE FROM messages WHERE id = ?1 AND revision <= ?2",
                        params![m.id, m.revision],
                    )?;
                    continue;
                }
                stmt.execute(params![
                    m.id,
                    m.client_msg_id,
                    m.from_login,
                    m.to_login,
                    m.text,
                    m.seq,
                    m.is_secret,
                    m.created_at.to_rfc3339(),
                    m.read_at.map(|t| t.to_rfc3339()),
                    m.revision,
                    m.edited_at.map(|t| t.to_rfc3339()),
                    m.deleted_at.map(|t| t.to_rfc3339()),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Последние сообщения с собеседником от старых к новым
    pub fn history(&self, me: &str, peer: &str, limit: i64) -> Result<Vec<Message>> {
        let limit = limit.clamp(0, 1000);
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, client_msg_id, from_login, to_login, text,
                    seq, is_secret, created_at, read_at,
                    revision, edited_at, deleted_at
             FROM messages
             WHERE ((from_login = ?1 AND to_login = ?2)
                OR (from_login = ?2 AND to_login = ?1))
               AND deleted_at IS NULL
             ORDER BY seq DESC
             LIMIT ?3",
        )?;
        let mut messages: Vec<Message> = stmt
            .query_map(params![me, peer, limit], row_to_message)?
            .collect::<rusqlite::Result<_>>()?;
        messages.reverse();
        Ok(messages)
    }

    /// Максимальная локальная revision для продолжения синхронизации
    pub fn max_seq(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(revision), 0) FROM messages",
            [],
            |row| row.get(0),
        )?)
    }

    /// Максимальная локальная revision только по сообщениям пользователя.
    /// Нужна при входе, чтобы не пропустить его старые переписки из-за
    /// сообщений другого аккаунта в той же локальной БД.
    pub fn max_seq_for(&self, me: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(revision), 0) FROM messages
             WHERE from_login = ?1 OR to_login = ?1",
            params![me],
            |row| row.get(0),
        )?)
    }

    /// Помечает входящие сообщения от собеседника прочитанными
    pub fn mark_read(&self, me: &str, peer: &str) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE messages SET read_at = ?3
             WHERE to_login = ?1 AND from_login = ?2 AND read_at IS NULL",
            params![me, peer, Utc::now().to_rfc3339()],
        )?)
    }

    /// Список собеседников, последнее сообщение, число непрочитанных
    pub fn chats(&self, me: &str) -> Result<Vec<ChatSummary>> {
        let mut stmt = self.conn.prepare_cached(
            "WITH conversation_messages AS (
                SELECT CASE WHEN from_login = ?1 THEN to_login ELSE from_login END AS peer,
                       seq, created_at,
                       CASE WHEN to_login = ?1 AND read_at IS NULL THEN 1 ELSE 0 END AS unread
                FROM messages
                WHERE (from_login = ?1 OR to_login = ?1)
                  AND deleted_at IS NULL
             )
             SELECT peer, MAX(seq) AS order_seq, SUM(unread) AS unread, MAX(created_at) AS last_time
             FROM conversation_messages
             GROUP BY peer
             ORDER BY order_seq DESC",
        )?;
        Ok(stmt
            .query_map(params![me], |row| {
                Ok(ChatSummary {
                    peer: row.get(0)?,
                    order_seq: row.get(1)?,
                    unread: row.get(2)?,
                    last_time: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Сохранение черновиков
    pub fn set_draft(&self, peer: &str, text: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO drafts (peer, text) VALUES (?1, ?2)
             ON CONFLICT (peer) DO UPDATE SET text = excluded.text",
            params![peer, text],
        )?;
        Ok(())
    }

    /// Полуение черновика из БД
    pub fn draft(&self, peer: &str) -> Result<String> {
        Ok(self
            .conn
            .query_row(
                "SELECT text FROM drafts WHERE peer = ?1",
                params![peer],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }

    /// Очистка черновика
    pub fn clear_draft(&self, peer: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM drafts WHERE peer = ?1", params![peer])?;
        Ok(())
    }

    /// Полностью очищает локальные данные: сообщения, черновики и настройки Юзаем при выходе из аккаунта
    pub fn wipe_all(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM messages", [])?;
        tx.execute("DELETE FROM drafts", [])?;
        tx.execute("DELETE FROM settings", [])?;
        tx.commit()?;
        self.conn
            .execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    /// Удаляет локальную переписку с собеседником и черновик с ним
    pub fn delete_chat(&mut self, me: &str, peer: &str) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let removed = tx.execute(
            "DELETE FROM messages
             WHERE (from_login = ?1 AND to_login = ?2)
                OR (from_login = ?2 AND to_login = ?1)",
            params![me, peer],
        )?;
        tx.execute("DELETE FROM drafts WHERE peer = ?1", params![peer])?;
        tx.commit()?;
        Ok(removed)
    }

    /// Настройки профиля
    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Получить из БД
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Удаляет настройку.
    pub fn remove(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(())
    }
}

/// Линуксоидные вещи для установки прав на БД
#[cfg(unix)]
fn prepare_database_file(path: &Path) -> std::io::Result<()> {
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::fs::PermissionsExt;

    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(file) => drop(file),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

#[cfg(not(unix))]
fn prepare_database_file(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// WAL/SHM содержат те же сообщения, поэтому не даём им остаться с правами 0644.
#[cfg(unix)]
fn secure_sidecar_files(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    for suffix in ["-wal", "-shm"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        let sidecar = std::path::PathBuf::from(name);
        if sidecar.exists() {
            let _ = std::fs::set_permissions(sidecar, std::fs::Permissions::from_mode(0o600));
        }
    }
}

#[cfg(not(unix))]
fn secure_sidecar_files(_path: &Path) {}

fn row_to_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    let created_at: String = row.get(7)?;
    let read_at: Option<String> = row.get(8)?;
    let edited_at: Option<String> = row.get(10)?;
    let deleted_at: Option<String> = row.get(11)?;
    Ok(Message {
        id: row.get(0)?,
        client_msg_id: row.get(1)?,
        from_login: row.get(2)?,
        to_login: row.get(3)?,
        text: row.get(4)?,
        seq: row.get(5)?,
        is_secret: row.get(6)?,
        created_at: parse_rfc3339(&created_at)?,
        read_at: read_at.map(|time| parse_rfc3339(&time)).transpose()?,
        revision: row.get(9)?,
        edited_at: edited_at.map(|time| parse_rfc3339(&time)).transpose()?,
        deleted_at: deleted_at.map(|time| parse_rfc3339(&time)).transpose()?,
    })
}

/// Добавляет новые колонки в уже существующие локальные БД.
fn migrate(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(messages)")?;
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<_>>()?;
    if !columns.iter().any(|c| c == "revision") {
        conn.execute(
            "ALTER TABLE messages ADD COLUMN revision INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        conn.execute("UPDATE messages SET revision = seq", [])?;
    }
    if !columns.iter().any(|c| c == "edited_at") {
        conn.execute("ALTER TABLE messages ADD COLUMN edited_at TEXT", [])?;
    }
    if !columns.iter().any(|c| c == "deleted_at") {
        conn.execute("ALTER TABLE messages ADD COLUMN deleted_at TEXT", [])?;
    }
    Ok(())
}

fn parse_rfc3339(value: &str) -> rusqlite::Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
}

/// Тесты
#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn msg(seq: i64, from: &str, to: &str) -> Message {
        Message {
            id: Uuid::new_v4(),
            client_msg_id: Uuid::new_v4(),
            from_login: from.into(),
            to_login: to.into(),
            text: format!("текст {seq}"),
            seq,
            is_secret: false,
            created_at: Utc::now(),
            read_at: None,
            revision: seq,
            edited_at: None,
            deleted_at: None,
        }
    }

    #[test]
    fn history_dedup_receipts_and_chat_summary() {
        let mut storage = Storage::open_in_memory().unwrap();
        let first = msg(1, "anna", "bob");
        let second = msg(2, "bob", "anna");

        storage
            .put_messages(&[first.clone(), second.clone()])
            .unwrap();
        storage.put_messages(&[first]).unwrap();
        let history = storage.history("anna", "bob", 10).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].seq, 1);

        let mut read = second.clone();
        read.read_at = Some(Utc::now());
        storage.put_messages(&[read]).unwrap();
        storage.put_messages(&[second]).unwrap();
        assert!(
            storage.history("anna", "bob", 10).unwrap()[1]
                .read_at
                .is_some()
        );

        let chats = storage.chats("anna").unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].peer, "bob");
        assert_eq!(chats[0].unread, 0);
        assert_eq!(storage.max_seq().unwrap(), 2);
    }

    #[test]
    fn max_seq_for_ignores_other_accounts() {
        let mut storage = Storage::open_in_memory().unwrap();
        storage.put_messages(&[msg(7, "alice", "carol")]).unwrap();
        assert_eq!(storage.max_seq().unwrap(), 7);
        assert_eq!(storage.max_seq_for("bob").unwrap(), 0);
        assert_eq!(storage.max_seq_for("alice").unwrap(), 7);
        assert_eq!(storage.max_seq_for("carol").unwrap(), 7);
    }

    #[test]
    fn drafts_and_settings_round_trip() {
        let storage = Storage::open_in_memory().unwrap();
        storage.set_draft("bob", "привет").unwrap();
        assert_eq!(storage.draft("bob").unwrap(), "привет");
        storage.clear_draft("bob").unwrap();
        assert_eq!(storage.draft("bob").unwrap(), "");
        storage.set("server", "https://example.org").unwrap();
        assert_eq!(
            storage.get("server").unwrap().as_deref(),
            Some("https://example.org")
        );
        storage.remove("server").unwrap();
        assert_eq!(storage.get("server").unwrap(), None);
    }

    #[test]
    fn wipe_all_removes_everything() {
        let mut storage = Storage::open_in_memory().unwrap();
        let first = msg(1, "anna", "bob");
        storage.put_messages(&[first]).unwrap();
        storage.set_draft("bob", "draft").unwrap();
        storage.set("login", "anna").unwrap();

        storage.wipe_all().unwrap();

        assert!(storage.history("anna", "bob", 10).unwrap().is_empty());
        assert_eq!(storage.max_seq().unwrap(), 0);
        assert_eq!(storage.max_seq_for("anna").unwrap(), 0);
        assert_eq!(storage.draft("bob").unwrap(), "");
        assert!(storage.chats("anna").unwrap().is_empty());
        assert_eq!(storage.get("login").unwrap(), None);
    }
}
