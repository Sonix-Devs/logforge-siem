-- Initial LogForge-SIEM relational and FTS5 schema (Migration 0001).

CREATE TABLE IF NOT EXISTS sources (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    location TEXT NOT NULL,
    glob_pattern TEXT,
    parser TEXT NOT NULL,
    timezone TEXT NOT NULL DEFAULT 'UTC',
    rate_limit_lps INTEGER NOT NULL DEFAULT 50000,
    enabled INTEGER NOT NULL DEFAULT 1,
    tags_json TEXT NOT NULL DEFAULT '[]',
    source_group TEXT NOT NULL DEFAULT 'default',
    is_demo INTEGER NOT NULL DEFAULT 0,
    last_event_at TEXT,
    lines_per_sec REAL NOT NULL DEFAULT 0.0,
    error_count INTEGER NOT NULL DEFAULT 0,
    dropped_count INTEGER NOT NULL DEFAULT 0,
    clock_skew_seconds INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sources_group ON sources(source_group);

CREATE TABLE IF NOT EXISTS parsers (
    name TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    description TEXT NOT NULL,
    sample_line TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS field_mappings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    parser TEXT NOT NULL REFERENCES parsers(name) ON DELETE CASCADE,
    raw_field TEXT NOT NULL,
    target_field TEXT NOT NULL,
    UNIQUE(parser, raw_field)
);

CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    event_ts TEXT NOT NULL,
    event_ts_epoch INTEGER NOT NULL,
    ingested_at TEXT NOT NULL,
    original_ts TEXT NOT NULL,
    host TEXT,
    user TEXT,
    src_ip TEXT,
    dst_ip TEXT,
    src_port INTEGER,
    dst_port INTEGER,
    action TEXT,
    outcome TEXT,
    process TEXT,
    severity TEXT NOT NULL,
    message TEXT NOT NULL,
    fields_json TEXT NOT NULL DEFAULT '{}',
    raw_line TEXT NOT NULL,
    redacted INTEGER NOT NULL DEFAULT 0,
    redacted_fields_json TEXT NOT NULL DEFAULT '[]',
    dedup_hash TEXT NOT NULL UNIQUE,
    duplicate_count INTEGER NOT NULL DEFAULT 0,
    approx_bytes INTEGER NOT NULL DEFAULT 0,
    is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_events_ts_epoch ON events(event_ts_epoch DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_events_source_ts ON events(source_id, event_ts_epoch DESC);
CREATE INDEX IF NOT EXISTS idx_events_host_ts ON events(host, event_ts_epoch DESC);
CREATE INDEX IF NOT EXISTS idx_events_user_ts ON events(user, event_ts_epoch DESC);
CREATE INDEX IF NOT EXISTS idx_events_src_ip_ts ON events(src_ip, event_ts_epoch DESC);
CREATE INDEX IF NOT EXISTS idx_events_severity_ts ON events(severity, event_ts_epoch DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS events_fts USING fts5(
    message,
    host,
    user,
    src_ip,
    dst_ip,
    action,
    outcome,
    process,
    fields_json,
    content='events',
    content_rowid='id',
    tokenize='unicode61'
);

CREATE TRIGGER IF NOT EXISTS trg_events_ai AFTER INSERT ON events BEGIN
    INSERT INTO events_fts(rowid, message, host, user, src_ip, dst_ip, action, outcome, process, fields_json)
    VALUES (new.id, new.message, COALESCE(new.host, ''), COALESCE(new.user, ''), COALESCE(new.src_ip, ''), COALESCE(new.dst_ip, ''), COALESCE(new.action, ''), COALESCE(new.outcome, ''), COALESCE(new.process, ''), new.fields_json);
END;

CREATE TRIGGER IF NOT EXISTS trg_events_ad AFTER DELETE ON events BEGIN
    INSERT INTO events_fts(events_fts, rowid, message, host, user, src_ip, dst_ip, action, outcome, process, fields_json)
    VALUES ('delete', old.id, old.message, COALESCE(old.host, ''), COALESCE(old.user, ''), COALESCE(old.src_ip, ''), COALESCE(old.dst_ip, ''), COALESCE(old.action, ''), COALESCE(old.outcome, ''), COALESCE(old.process, ''), old.fields_json);
END;

CREATE TRIGGER IF NOT EXISTS trg_events_au AFTER UPDATE OF message, host, user, src_ip, dst_ip, action, outcome, process, fields_json ON events BEGIN
    INSERT INTO events_fts(events_fts, rowid, message, host, user, src_ip, dst_ip, action, outcome, process, fields_json)
    VALUES ('delete', old.id, old.message, COALESCE(old.host, ''), COALESCE(old.user, ''), COALESCE(old.src_ip, ''), COALESCE(old.dst_ip, ''), COALESCE(old.action, ''), COALESCE(old.outcome, ''), COALESCE(old.process, ''), old.fields_json);
    INSERT INTO events_fts(rowid, message, host, user, src_ip, dst_ip, action, outcome, process, fields_json)
    VALUES (new.id, new.message, COALESCE(new.host, ''), COALESCE(new.user, ''), COALESCE(new.src_ip, ''), COALESCE(new.dst_ip, ''), COALESCE(new.action, ''), COALESCE(new.outcome, ''), COALESCE(new.process, ''), new.fields_json);
END;

CREATE TABLE IF NOT EXISTS malformed_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    observed_at TEXT NOT NULL,
    reason TEXT NOT NULL,
    raw_line TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_malformed_source ON malformed_events(source_id, id DESC);

CREATE TABLE IF NOT EXISTS ingest_stats (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    bucket_epoch INTEGER NOT NULL,
    accepted_count INTEGER NOT NULL DEFAULT 0,
    duplicate_count INTEGER NOT NULL DEFAULT 0,
    malformed_count INTEGER NOT NULL DEFAULT 0,
    dropped_count INTEGER NOT NULL DEFAULT 0,
    UNIQUE(source_id, bucket_epoch)
);

CREATE TABLE IF NOT EXISTS source_offsets (
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    file_key TEXT NOT NULL,
    file_path TEXT NOT NULL,
    byte_offset INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY(source_id, file_key)
);

CREATE TABLE IF NOT EXISTS saved_queries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    query_text TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    run_count INTEGER NOT NULL DEFAULT 0,
    last_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    severity TEXT NOT NULL,
    logic_json TEXT NOT NULL,
    suppression_seconds INTEGER NOT NULL DEFAULT 600,
    enabled INTEGER NOT NULL DEFAULT 1,
    tags_json TEXT NOT NULL DEFAULT '[]',
    attack_json TEXT NOT NULL DEFAULT '[]',
    author TEXT NOT NULL DEFAULT 'local',
    version INTEGER NOT NULL DEFAULT 1,
    is_demo INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS rule_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER NOT NULL REFERENCES rules(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    changed_at TEXT NOT NULL,
    UNIQUE(rule_id, version)
);

CREATE TABLE IF NOT EXISTS rule_state (
    rule_id INTEGER PRIMARY KEY REFERENCES rules(id) ON DELETE CASCADE,
    state_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS suppressions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER REFERENCES rules(id) ON DELETE CASCADE,
    match_key TEXT NOT NULL,
    reason TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_suppressions_rule ON suppressions(rule_id, match_key);

CREATE TABLE IF NOT EXISTS alerts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER NOT NULL REFERENCES rules(id) ON DELETE CASCADE,
    rule_name TEXT NOT NULL,
    group_key TEXT NOT NULL,
    severity TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'new',
    close_reason TEXT,
    assignee TEXT,
    first_seen_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    last_seen_epoch INTEGER NOT NULL,
    hit_count INTEGER NOT NULL DEFAULT 1,
    summary TEXT NOT NULL,
    is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_alerts_rule_key ON alerts(rule_id, group_key, last_seen_epoch DESC);
CREATE INDEX IF NOT EXISTS idx_alerts_status_sev ON alerts(status, severity, last_seen_epoch DESC);

CREATE TABLE IF NOT EXISTS alert_events (
    alert_id INTEGER NOT NULL REFERENCES alerts(id) ON DELETE CASCADE,
    event_id INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    PRIMARY KEY(alert_id, event_id)
);

CREATE TABLE IF NOT EXISTS alert_notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    alert_id INTEGER NOT NULL REFERENCES alerts(id) ON DELETE CASCADE,
    author TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    severity TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    owner TEXT,
    tags_json TEXT NOT NULL DEFAULT '[]',
    event_ids_json TEXT NOT NULL DEFAULT '[]',
    state_history_json TEXT NOT NULL DEFAULT '[]',
    is_demo INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cases_status ON cases(status, updated_at DESC);

CREATE TABLE IF NOT EXISTS case_alerts (
    case_id INTEGER NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    alert_id INTEGER NOT NULL REFERENCES alerts(id) ON DELETE CASCADE,
    linked_at TEXT NOT NULL,
    PRIMARY KEY(case_id, alert_id)
);

CREATE TABLE IF NOT EXISTS case_notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    case_id INTEGER NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    author TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS case_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    case_id INTEGER NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    completed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE TABLE IF NOT EXISTS assets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    host TEXT NOT NULL UNIQUE,
    ip_or_cidr TEXT,
    owner TEXT NOT NULL DEFAULT '',
    role TEXT NOT NULL DEFAULT '',
    criticality TEXT NOT NULL DEFAULT 'medium',
    tags_json TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE IF NOT EXISTS watchlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    list_kind TEXT NOT NULL,
    indicator TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(list_kind, indicator)
);

CREATE TABLE IF NOT EXISTS retention_policies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_group TEXT NOT NULL UNIQUE,
    max_age_days INTEGER,
    max_events INTEGER,
    max_bytes INTEGER,
    schedule_minutes INTEGER NOT NULL DEFAULT 60,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS dashboards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dashboard_panels (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    dashboard_id INTEGER NOT NULL REFERENCES dashboards(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    panel_kind TEXT NOT NULL,
    saved_query_id INTEGER REFERENCES saved_queries(id) ON DELETE SET NULL,
    query_override TEXT,
    position INTEGER NOT NULL DEFAULT 0,
    width_cols INTEGER NOT NULL DEFAULT 6
);

CREATE TABLE IF NOT EXISTS notifications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    event_kind TEXT NOT NULL,
    severity TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    target_kind TEXT,
    target_id INTEGER,
    dedup_key TEXT NOT NULL,
    is_read INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    created_epoch INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_notifications_unread ON notifications(is_read, created_epoch DESC);

CREATE TABLE IF NOT EXISTS notification_rules (
    event_kind TEXT PRIMARY KEY,
    min_severity TEXT NOT NULL DEFAULT 'medium',
    enabled INTEGER NOT NULL DEFAULT 1,
    dedup_seconds INTEGER NOT NULL DEFAULT 300
);

CREATE TABLE IF NOT EXISTS category_colors (
    namespace TEXT NOT NULL,
    entity_key TEXT NOT NULL,
    slot_index INTEGER NOT NULL,
    light_hex TEXT NOT NULL,
    dark_hex TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY(namespace, entity_key)
);

CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    summary TEXT NOT NULL,
    prev_hash TEXT NOT NULL,
    row_hash TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
