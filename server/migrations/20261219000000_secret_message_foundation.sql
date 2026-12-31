-- Схема для будущего E2E/KEK-пайплайна; API пока её не использует.
-- is_secret в обычных messages по-прежнему не означает шифрование текста.
CREATE TABLE secret_keys (
    user_login           VARCHAR(255) PRIMARY KEY REFERENCES users(login) ON DELETE CASCADE,
    code_hash            TEXT NOT NULL,
    encryption_salt      BYTEA NOT NULL CHECK (octet_length(encryption_salt) = 16),
    encrypted_secret_key BYTEA NOT NULL CHECK (octet_length(encrypted_secret_key) = 48),
    failed_attempts      INTEGER NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
    locked_until         TIMESTAMP NOT NULL DEFAULT NOW(),
    created_at           TIMESTAMP NOT NULL DEFAULT NOW(),
    last_unlock_at       TIMESTAMP NULL
);

CREATE TABLE secret_messages (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    client_msg_id UUID NOT NULL UNIQUE,
    from_login    VARCHAR(255) NOT NULL REFERENCES users(login),
    to_login      VARCHAR(255) NOT NULL REFERENCES users(login),
    ciphertext    BYTEA NOT NULL CHECK (octet_length(ciphertext) >= 28),
    seq           BIGSERIAL NOT NULL,
    created_at    TIMESTAMP NOT NULL DEFAULT NOW(),
    delivered_at  TIMESTAMP NULL,
    read_at       TIMESTAMP NULL
);

CREATE INDEX idx_secret_messages_seq ON secret_messages (seq);
CREATE INDEX idx_secret_messages_parties ON secret_messages (from_login, to_login, seq);
