-- Храним read/delivered время с зоной, чтобы клиент мог отдать его как UTC.
ALTER TABLE messages
    ALTER COLUMN delivered_at TYPE TIMESTAMPTZ
    USING delivered_at AT TIME ZONE current_setting('TimeZone'),
    ALTER COLUMN read_at TYPE TIMESTAMPTZ
    USING read_at AT TIME ZONE current_setting('TimeZone');
