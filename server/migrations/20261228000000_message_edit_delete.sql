-- Редактирование и удаление сообщений/чатов.
-- seq остаётся порядком сообщений в переписке, а revision растёт при каждом
-- изменении записи и используется для синхронизации с клиентами.
ALTER TABLE messages ADD COLUMN edited_at TIMESTAMPTZ;
ALTER TABLE messages ADD COLUMN deleted_at TIMESTAMPTZ;
ALTER TABLE messages ADD COLUMN revision BIGINT;

UPDATE messages SET revision = seq;

CREATE SEQUENCE messages_revision_seq;
SELECT setval('messages_revision_seq', COALESCE((SELECT MAX(revision) FROM messages), 0) + 1, false);
ALTER TABLE messages ALTER COLUMN revision SET DEFAULT nextval('messages_revision_seq');
ALTER TABLE messages ALTER COLUMN revision SET NOT NULL;
ALTER SEQUENCE messages_revision_seq OWNED BY messages.revision;

CREATE INDEX idx_messages_revision ON messages(revision);
CREATE INDEX idx_messages_from_revision ON messages(from_login, revision);
CREATE INDEX idx_messages_to_revision ON messages(to_login, revision);
