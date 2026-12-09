CREATE INDEX IF NOT EXISTS idx_events_summary
    ON events(host, user, severity, source_id, event_ts_epoch);
