-- Add migration script here
ALTER TABLE messages ADD COLUMN delivered_at TIMESTAMP;
ALTER TABLE messages ADD COLUMN read_at TIMESTAMP;

CREATE INDEX idx_messages_unread ON messages(to_login, read_at) WHERE read_at IS NULL;
