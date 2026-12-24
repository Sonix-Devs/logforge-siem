use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use logforge_core::*;
use logforge_query::{compile_query, ip_matches_cidr, SqlParam};
use rusqlite::{
    backup::Backup,
    functions::FunctionFlags,
    params, params_from_iter,
    types::{ToSqlOutput, Value as SqlValue},
    Connection, OptionalExtension, Row, ToSql,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration as StdDuration;

mod alerts;
mod audit;
mod cases;
mod events;
mod helpers;
mod retention;
mod rules;
mod search_summary;
mod settings;
mod sources;

pub use helpers::golden_angle_oklch_pair;

use helpers::*;

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");
const MIGRATION_0002: &str = include_str!("../migrations/0002_summary_index.sql");

const MIGRATIONS: &[(u32, &str, &str)] = &[
    (1, "0001_initial", MIGRATION_0001),
    (2, "0002_summary_index", MIGRATION_0002),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertEventOutcome {
    Inserted { id: i64 },
    Deduplicated { id: i64, duplicate_count: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistogramBucket {
    pub bucket_epoch: i64,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacetCount {
    pub value: String,
    pub count: u64,
}

#[derive(Debug, Clone)]
pub struct SearchRequest {
    pub query: String,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub timezone: Tz,
    pub limit: usize,
    pub offset: usize,
    pub now: DateTime<Utc>,
    pub summary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResponse {
    pub total_matches: u64,
    pub events: Vec<NormalizedEvent>,
    pub histogram: Vec<HistogramBucket>,
    pub top_hosts: Vec<FacetCount>,
    pub top_users: Vec<FacetCount>,
    pub top_sources: Vec<FacetCount>,
    pub top_severities: Vec<FacetCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageBreakdown {
    pub database_bytes: u64,
    pub freelist_bytes: u64,
    pub events_count: u64,
    pub malformed_count: u64,
    pub alerts_count: u64,
    pub cases_count: u64,
    pub audit_count: u64,
    pub bytes_by_source: Vec<(String, u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverviewSnapshot {
    pub total_events: u64,
    pub events_last_24h: u64,
    pub open_alerts: u64,
    pub open_cases: u64,
    pub malformed_total: u64,
    pub dropped_total: u64,
    pub unread_notifications: u64,
    pub events_over_time: Vec<HistogramBucket>,
    pub top_hosts: Vec<FacetCount>,
    pub top_sources: Vec<FacetCount>,
    pub alerts_by_severity: Vec<FacetCount>,
    pub quiet_sources: Vec<String>,
    pub database_bytes: u64,
}

pub struct SqliteStore {
    conn: Connection,
    path: PathBuf,
}

struct BoundParam(SqlParam);

impl ToSql for BoundParam {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match &self.0 {
            SqlParam::Text(s) => Ok(ToSqlOutput::Owned(SqlValue::Text(s.clone()))),
            SqlParam::Int(n) => Ok(ToSqlOutput::Owned(SqlValue::Integer(*n))),
        }
    }
}

impl SqliteStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| LogforgeError::io(parent, &e))?;
            }
        }
        let conn = Connection::open(&path_buf).map_err(|e| {
            LogforgeError::storage(
                format!("failed to open database '{}': {e}", path_buf.display()),
                "Verify write permissions on the database directory.",
            )
        })?;
        let mut store = Self {
            conn,
            path: path_buf,
        };
        store.configure_connection()?;
        store.run_migrations()?;
        store.seed_reference_rows()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| {
            LogforgeError::storage(
                format!("failed to open in-memory database: {e}"),
                "Check bundled SQLite build configuration.",
            )
        })?;
        let mut store = Self {
            conn,
            path: PathBuf::from(":memory:"),
        };
        store.configure_connection()?;
        store.run_migrations()?;
        store.seed_reference_rows()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn configure_connection(&self) -> Result<()> {
        self.conn
            .busy_timeout(StdDuration::from_millis(5000))
            .map_err(|e| {
                LogforgeError::storage(
                    format!("failed to set busy_timeout: {e}"),
                    "Ensure no exclusive lock is held on the SQLite file.",
                )
            })?;
        self.conn
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;",
            )
            .map_err(|e| {
                LogforgeError::storage(
                    format!("failed to set SQLite pragmas: {e}"),
                    "Verify database file integrity with `logforge storage check`.",
                )
            })?;

        self.conn
            .create_scalar_function(
                "ip_in_cidr",
                2,
                FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
                move |ctx| {
                    let ip_opt: Option<String> = ctx.get(0)?;
                    let cidr: String = ctx.get(1)?;
                    let matched = ip_opt
                        .as_deref()
                        .is_some_and(|ip| ip_matches_cidr(ip, &cidr));
                    Ok(i64::from(matched))
                },
            )
            .map_err(|e| {
                LogforgeError::storage(
                    format!("failed to register ip_in_cidr function: {e}"),
                    "Reinstall or rebuild LogForge-SIEM.",
                )
            })?;
        Ok(())
    }

    fn run_migrations(&mut self) -> Result<()> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    applied_at TEXT NOT NULL
                );",
            )
            .map_err(|e| {
                LogforgeError::storage(
                    format!("failed to initialize schema_migrations: {e}"),
                    "Check database write access.",
                )
            })?;

        for (version, name, sql) in MIGRATIONS {
            let already: Option<u32> = self
                .conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .optional()
                .map_err(map_sql_err)?;

            if already.is_none() {
                let tx = self.conn.transaction().map_err(map_sql_err)?;
                tx.execute_batch(sql).map_err(map_sql_err)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![version, name, Utc::now().to_rfc3339()],
                )
                .map_err(map_sql_err)?;
                tx.commit().map_err(map_sql_err)?;
            }
        }
        Ok(())
    }

    fn seed_reference_rows(&self) -> Result<()> {
        let builtin_parsers = [
            (
                "rfc3164",
                "RFC 3164 Syslog",
                "BSD syslog header with month, day, time, host, and process tag",
                "<34>Oct 11 22:14:15 srv01 sshd[1992]: Failed password for admin from 198.51.100.24 port 51234 ssh2",
            ),
            (
                "rfc5424",
                "RFC 5424 Syslog",
                "Versioned syslog with ISO 8601 timestamp and structured data",
                "<165>1 2026-06-01T12:00:00Z fw01 kernel 412 - - action=deny src=203.0.113.9 dst=10.0.0.5 dpt=22",
            ),
            (
                "json_lines",
                "JSON Lines",
                "One structured JSON object per line",
                "{\"ts\":\"2026-06-01T12:00:00Z\",\"host\":\"dc01\",\"user\":\"alice\",\"action\":\"logon\",\"outcome\":\"failure\",\"src_ip\":\"10.10.4.19\"}",
            ),
            (
                "cef",
                "ArcSight CEF",
                "Common Event Format pipe header with key=value extension",
                "CEF:0|Vendor|Guard|1.0|100|Login Failure|8|src=198.51.100.7 dst=10.0.1.10 suser=root outcome=failure",
            ),
            (
                "leef",
                "QRadar LEEF",
                "Log Event Extended Format header with tab or custom delimiter attributes",
                "LEEF:2.0|Vendor|Edge|2.1|AuthFail|\tsrc=198.51.100.8\tdst=10.0.1.11\tusrName=admin\tsev=7",
            ),
            (
                "web_combined",
                "Nginx / Apache Combined",
                "Combined HTTP access log with client IP, user, timestamp, request, status, bytes, referer, and client header",
                "198.51.100.42 - frank [01/Jun/2026:12:00:05 +0000] \"GET /../../etc/passwd HTTP/1.1\" 404 512 \"-\" \"Scanner/1.0\"",
            ),
            (
                "key_value",
                "Key=Value",
                "Whitespace-separated key=value pairs with optional quoted values",
                "ts=2026-06-01T12:00:00Z host=vpn01 user=bob src_ip=203.0.113.55 action=tunnel_up outcome=success severity=low",
            ),
        ];

        for (name, display, desc, sample) in builtin_parsers {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO parsers (name, display_name, description, sample_line)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![name, display, desc, sample],
                )
                .map_err(map_sql_err)?;
        }

        for event_kind in [
            "alert_fired",
            "ingest_drop",
            "source_quiet",
            "retention_failed",
            "audit_failed",
        ] {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO notification_rules (event_kind, min_severity, enabled, dedup_seconds)
                     VALUES (?1, 'low', 1, 300)",
                    params![event_kind],
                )
                .map_err(map_sql_err)?;
        }

        self.conn
            .execute(
                "INSERT OR IGNORE INTO retention_policies (source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled)
                 VALUES ('default', 90, 5000000, NULL, 60, 1)",
                [],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_tables(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT name FROM sqlite_master
                 WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%'
                 ORDER BY name",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(map_sql_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(map_sql_err)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn migration_creates_all_twenty_nine_schema_tables() {
        let store = SqliteStore::open_in_memory().unwrap();
        let tables = store.list_tables().unwrap();
        let required = [
            "sources",
            "parsers",
            "field_mappings",
            "events",
            "events_fts",
            "malformed_events",
            "ingest_stats",
            "source_offsets",
            "saved_queries",
            "rules",
            "rule_versions",
            "rule_state",
            "suppressions",
            "alerts",
            "alert_events",
            "alert_notes",
            "cases",
            "case_alerts",
            "case_notes",
            "case_tasks",
            "assets",
            "watchlists",
            "retention_policies",
            "dashboards",
            "dashboard_panels",
            "notifications",
            "notification_rules",
            "category_colors",
            "audit_log",
            "settings",
        ];
        for tbl in required {
            assert!(tables.iter().any(|t| t == tbl), "missing table {tbl}");
        }
    }

    #[test]
    fn audit_hash_chain_detects_edits_deletions_and_reordering() {
        let store = SqliteStore::open_in_memory().unwrap();
        let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 10, 0, 0).unwrap();
        store
            .append_audit(t0, "cli", "source.add", "added syslog")
            .unwrap();
        store
            .append_audit(
                t0 + Duration::seconds(5),
                "cli",
                "rule.add",
                "added ssh rule",
            )
            .unwrap();
        store
            .append_audit(
                t0 + Duration::seconds(10),
                "cli",
                "demo.load",
                "loaded demo",
            )
            .unwrap();
        assert_eq!(store.verify_audit_chain().unwrap(), 3);

        store
            .conn
            .execute("UPDATE audit_log SET summary = 'forged' WHERE id = 2", [])
            .unwrap();
        let err = store.verify_audit_chain().unwrap_err();
        match err {
            LogforgeError::AuditBroken { row_id, .. } => assert_eq!(row_id, 2),
            other => panic!("expected AuditBroken, got {other:?}"),
        }

        let store2 = SqliteStore::open_in_memory().unwrap();
        store2.append_audit(t0, "cli", "a", "1").unwrap();
        store2.append_audit(t0, "cli", "b", "2").unwrap();
        store2.append_audit(t0, "cli", "c", "3").unwrap();
        store2
            .conn
            .execute("DELETE FROM audit_log WHERE id = 2", [])
            .unwrap();
        let err2 = store2.verify_audit_chain().unwrap_err();
        match err2 {
            LogforgeError::AuditBroken { row_id, .. } => assert_eq!(row_id, 2),
            other => panic!("expected AuditBroken on deleted row, got {other:?}"),
        }
    }

    #[test]
    fn retention_dry_run_matches_real_run_deleted_rows_exactly() {
        let mut store = SqliteStore::open_in_memory().unwrap();
        let now = Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap();
        let src = store
            .create_source(
                "app",
                SourceKind::FileBatch,
                "/var/log/app.log",
                None,
                ParserKind::JsonLines,
                "UTC",
                10_000,
                true,
                &[],
                "default",
                false,
                now,
            )
            .unwrap();

        store
            .upsert_retention_policy(&RetentionPolicy {
                id: 0,
                source_group: "default".to_string(),
                max_age_days: Some(3),
                max_events: Some(2),
                max_bytes: None,
                schedule_minutes: 60,
                enabled: true,
            })
            .unwrap();

        for idx in 0..5_i64 {
            let draft = ParsedEventDraft {
                event_ts: now - Duration::days(idx),
                original_ts: (now - Duration::days(idx)).to_rfc3339(),
                clock_skew_seconds: 0,
                host: Some("srv1".to_string()),
                user: None,
                src_ip: None,
                dst_ip: None,
                src_port: None,
                dst_port: None,
                action: Some("tick".to_string()),
                outcome: Some("success".to_string()),
                process: None,
                severity: Severity::Low,
                message: format!("event {idx}"),
                fields: BTreeMap::new(),
                raw_line: format!("{{\"seq\":{idx}}}"),
                redacted: false,
                redacted_fields: Vec::new(),
            };
            store
                .insert_or_dedup_event(src.id, &draft, &format!("hash-{idx}"), false, now)
                .unwrap();
        }

        let dry = store.run_retention(now, true).unwrap();
        assert_eq!(dry.event_ids, vec![3, 4, 5]);
        assert_eq!(dry.deleted_count, 0);

        let real = store.run_retention(now, false).unwrap();
        assert_eq!(real.event_ids, dry.event_ids);
        assert_eq!(real.deleted_count, 3);
        assert!(store.get_event(1).is_ok());
        assert!(store.get_event(2).is_ok());
        assert!(store.get_event(3).is_err());
    }
}
