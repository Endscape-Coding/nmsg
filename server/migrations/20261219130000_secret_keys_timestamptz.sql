-- Приводим временные колонки secret_keys к TIMESTAMPTZ, как и остальные таблицы.
ALTER TABLE secret_keys
    ALTER COLUMN created_at     TYPE TIMESTAMPTZ USING created_at     AT TIME ZONE current_setting('TimeZone'),
    ALTER COLUMN locked_until   TYPE TIMESTAMPTZ USING locked_until   AT TIME ZONE current_setting('TimeZone'),
    ALTER COLUMN last_unlock_at TYPE TIMESTAMPTZ USING last_unlock_at AT TIME ZONE current_setting('TimeZone');
