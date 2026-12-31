-- Store timestamps with a time zone so clients can convert them
-- to the user's local time.
ALTER TABLE messages
    ALTER COLUMN created_at TYPE TIMESTAMPTZ
    USING created_at AT TIME ZONE current_setting('TimeZone');

ALTER TABLE sessions
    ALTER COLUMN created_at TYPE TIMESTAMPTZ
    USING created_at AT TIME ZONE current_setting('TimeZone'),
    ALTER COLUMN expires_at TYPE TIMESTAMPTZ
    USING expires_at AT TIME ZONE current_setting('TimeZone');
