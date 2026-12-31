-- Add migration script here
CREATE TABLE messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    client_msg_id UUID NOT NULL UNIQUE,
    from_login VARCHAR(255) NOT NULL REFERENCES users(login),
    to_login VARCHAR(255) NOT NULL REFERENCES users(login),
    text TEXT NOT NULL,
    is_secret BOOLEAN NOT NULL DEFAULT FALSE,
    seq BIGSERIAL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_messages_to_seq ON messages(to_login, seq);
CREATE INDEX idx_messages_from_seq ON messages(from_login, seq);
CREATE INDEX idx_messages_secret ON messages(to_login, is_secret, seq);
