-- Phase 2: X25519-ключи для секретных сообщений.
-- Сами сообщения остаются в messages: text = base64 шифротекста, is_secret = true.
-- Отдельная secret_messages больше не нужна — удаляем неиспользованный фундамент.

DROP TABLE IF EXISTS secret_messages;
DROP TABLE IF EXISTS secret_keys;

CREATE TABLE secret_keys (
    user_login            TEXT PRIMARY KEY REFERENCES users(login) ON DELETE CASCADE,
    public_key            TEXT NOT NULL,  -- base64 X25519 public, открыт всем
    code_hash             TEXT NOT NULL,  -- Argon2id PHC от кода
    encryption_salt       TEXT NOT NULL,  -- base64
    encrypted_secret_key  TEXT NOT NULL,  -- base64: nonce(12)+private(32)+tag(16)
    failed_attempts       INTEGER NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
    hard_lock             BOOLEAN NOT NULL DEFAULT FALSE,
    locked_until          TIMESTAMP NULL,
    created_at            TIMESTAMP NOT NULL DEFAULT NOW(),
    last_unlock_at        TIMESTAMP NULL
);

CREATE INDEX idx_sessions_expires ON sessions (expires_at);
