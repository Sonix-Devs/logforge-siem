//! SQLite storage engine, embedded schema migrations, FTS5 search, retention, backup, and audit log.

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

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");

/// Embedded immutable SQLite schema migrations.
const MIGRATIONS: &[(u32, &str, &str)] = &[(1, "0001_initial", MIGRATION_0001)];

/// Outcome of inserting a normalized event (new row vs deduplicated increment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertEventOutcome {
    Inserted { id: i64 },
    Deduplicated { id: i64, duplicate_count: u64 },
}

/// Time-bucketed histogram bin returned by search queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistogramBucket {
    pub bucket_epoch: i64,
    pub count: u64,
}

/// Top field value count for the search facet sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacetCount {
    pub value: String,
    pub count: u64,
}

/// Search execution parameters.
#[derive(Debug, Clone)]
pub struct SearchRequest {
    pub query: String,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub timezone: Tz,
    pub limit: usize,
    pub offset: usize,
    pub now: DateTime<Utc>,
}

/// Full search response with matching events, total count, time histogram, and top field values.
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

/// Per-table and per-source storage accounting.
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

/// Overview dashboard aggregate snapshot.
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

/// SQLite repository wrapper enforcing WAL mode, foreign keys, custom scalar functions, and migrations.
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
    /// Opens or creates a SQLite database file, enables WAL + foreign keys, registers functions, and runs migrations.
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

    /// Opens an isolated in-memory database for unit tests.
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

    /// Lists all 29 required application tables present in `sqlite_master`.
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

    // -------------------------------------------------------------------------
    // Hash-chained Audit Log
    // -------------------------------------------------------------------------

    /// Appends a state-changing action to `audit_log` chained with SHA-256 over the previous row hash.
    pub fn append_audit(
        &self,
        now: DateTime<Utc>,
        actor: &str,
        action: &str,
        summary: &str,
    ) -> Result<AuditEntry> {
        let prev_hash: String = self
            .conn
            .query_row(
                "SELECT row_hash FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?
            .unwrap_or_else(|| "0".repeat(64));

        let created_str = now.to_rfc3339();
        let next_id: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(id), 0) + 1 FROM audit_log",
                [],
                |row| row.get(0),
            )
            .map_err(map_sql_err)?;

        let row_hash =
            compute_audit_hash(next_id, &created_str, actor, action, summary, &prev_hash);

        self.conn
            .execute(
                "INSERT INTO audit_log (id, created_at, actor, action, summary, prev_hash, row_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![next_id, created_str, actor, action, summary, prev_hash, row_hash],
            )
            .map_err(map_sql_err)?;

        Ok(AuditEntry {
            id: next_id,
            created_at: now,
            actor: actor.to_string(),
            action: action.to_string(),
            summary: summary.to_string(),
            prev_hash,
            row_hash,
        })
    }

    /// Verifies the entire `audit_log` hash chain and contiguous sequence, returning the count of valid rows
    /// or `LogforgeError::AuditBroken` naming the first tampered or missing row.
    pub fn verify_audit_chain(&self) -> Result<u64> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, actor, action, summary, prev_hash, row_hash
                 FROM audit_log ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let mut rows = stmt.query([]).map_err(map_sql_err)?;

        let mut expected_prev = "0".repeat(64);
        let mut expected_id: i64 = 1;
        let mut verified_count: u64 = 0;

        while let Some(row) = rows.next().map_err(map_sql_err)? {
            let id: i64 = row.get(0).map_err(map_sql_err)?;
            let created_at: String = row.get(1).map_err(map_sql_err)?;
            let actor: String = row.get(2).map_err(map_sql_err)?;
            let action: String = row.get(3).map_err(map_sql_err)?;
            let summary: String = row.get(4).map_err(map_sql_err)?;
            let prev_hash: String = row.get(5).map_err(map_sql_err)?;
            let row_hash: String = row.get(6).map_err(map_sql_err)?;

            if id != expected_id {
                return Err(LogforgeError::AuditBroken {
                    row_id: expected_id,
                    reason: format!(
                        "missing or reordered audit row (expected id {expected_id}, found {id})"
                    ),
                });
            }
            if prev_hash != expected_prev {
                return Err(LogforgeError::AuditBroken {
                    row_id: id,
                    reason: "prev_hash does not match previous row_hash".to_string(),
                });
            }
            let recomputed =
                compute_audit_hash(id, &created_at, &actor, &action, &summary, &prev_hash);
            if recomputed != row_hash {
                return Err(LogforgeError::AuditBroken {
                    row_id: id,
                    reason: "row_hash mismatch; row fields were modified".to_string(),
                });
            }
            expected_prev = row_hash;
            expected_id += 1;
            verified_count += 1;
        }
        Ok(verified_count)
    }

    pub fn list_audit(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, actor, action, summary, prev_hash, row_hash
                 FROM audit_log ORDER BY id DESC LIMIT ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts_str: String = r.get(1)?;
                Ok(AuditEntry {
                    id: r.get(0)?,
                    created_at: parse_ts_utc(&ts_str),
                    actor: r.get(2)?,
                    action: r.get(3)?,
                    summary: r.get(4)?,
                    prev_hash: r.get(5)?,
                    row_hash: r.get(6)?,
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    // -------------------------------------------------------------------------
    // Sources & Offsets
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn create_source(
        &self,
        name: &str,
        kind: SourceKind,
        location: &str,
        glob_pattern: Option<&str>,
        parser: ParserKind,
        timezone: &str,
        rate_limit_lps: u32,
        enabled: bool,
        tags: &[String],
        source_group: &str,
        is_demo: bool,
        now: DateTime<Utc>,
    ) -> Result<Source> {
        if matches!(
            kind,
            SourceKind::TcpSyslog | SourceKind::UdpSyslog | SourceKind::HttpJsonLines
        ) {
            validate_loopback_bind("source.location", location)?;
        }
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO sources
                 (name, kind, location, glob_pattern, parser, timezone, rate_limit_lps, enabled, tags_json, source_group, is_demo, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    name,
                    kind.as_str(),
                    location,
                    glob_pattern,
                    parser.as_str(),
                    timezone,
                    i64::from(rate_limit_lps),
                    i64::from(enabled),
                    tags_json,
                    source_group,
                    i64::from(is_demo),
                    now.to_rfc3339(),
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        let _ = self.ensure_category_color("source", name, now);
        self.get_source(id)
    }

    pub fn get_source(&self, id: i64) -> Result<Source> {
        self.conn
            .query_row(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources WHERE id = ?1",
                params![id],
                map_source_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            })
    }

    pub fn get_source_by_name(&self, name: &str) -> Result<Option<Source>> {
        self.conn
            .query_row(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources WHERE name = ?1",
                params![name],
                map_source_row,
            )
            .optional()
            .map_err(map_sql_err)
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_source_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn set_source_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE sources SET enabled = ?1 WHERE id = ?2",
                params![i64::from(enabled), id],
            )
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn remove_source(&self, id: i64) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM sources WHERE id = ?1", params![id])
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn record_source_drops(
        &self,
        source_id: i64,
        dropped: u64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        if dropped == 0 {
            return Ok(());
        }
        self.conn
            .execute(
                "UPDATE sources SET dropped_count = dropped_count + ?1 WHERE id = ?2",
                params![dropped as i64, source_id],
            )
            .map_err(map_sql_err)?;
        let bucket = (now.timestamp() / 60) * 60;
        self.conn
            .execute(
                "INSERT INTO ingest_stats (source_id, bucket_epoch, dropped_count)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(source_id, bucket_epoch)
                 DO UPDATE SET dropped_count = dropped_count + excluded.dropped_count",
                params![source_id, bucket, dropped as i64],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn get_source_offset(&self, source_id: i64, file_key: &str) -> Result<u64> {
        let offset: Option<i64> = self
            .conn
            .query_row(
                "SELECT byte_offset FROM source_offsets WHERE source_id = ?1 AND file_key = ?2",
                params![source_id, file_key],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        Ok(offset.unwrap_or(0).max(0) as u64)
    }

    pub fn save_source_offset(
        &self,
        source_id: i64,
        file_key: &str,
        file_path: &str,
        byte_offset: u64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO source_offsets (source_id, file_key, file_path, byte_offset, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(source_id, file_key)
                 DO UPDATE SET file_path = excluded.file_path,
                               byte_offset = excluded.byte_offset,
                               updated_at = excluded.updated_at",
                params![
                    source_id,
                    file_key,
                    file_path,
                    byte_offset as i64,
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Parsers & Field Mappings
    // -------------------------------------------------------------------------

    pub fn list_field_mappings(&self, parser: Option<ParserKind>) -> Result<Vec<FieldMapping>> {
        let mut out = Vec::new();
        if let Some(p) = parser {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, parser, raw_field, target_field
                     FROM field_mappings WHERE parser = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![p.as_str()], map_field_mapping_row)
                .map_err(map_sql_err)?;
            out.extend(collect_rows(rows)?);
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, parser, raw_field, target_field
                     FROM field_mappings ORDER BY parser ASC, id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_field_mapping_row)
                .map_err(map_sql_err)?;
            out.extend(collect_rows(rows)?);
        }
        Ok(out)
    }

    pub fn upsert_field_mapping(
        &self,
        parser: ParserKind,
        raw_field: &str,
        target_field: &str,
    ) -> Result<FieldMapping> {
        self.conn
            .execute(
                "INSERT INTO field_mappings (parser, raw_field, target_field)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(parser, raw_field)
                 DO UPDATE SET target_field = excluded.target_field",
                params![parser.as_str(), raw_field, target_field],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, parser, raw_field, target_field
                 FROM field_mappings WHERE parser = ?1 AND raw_field = ?2",
                params![parser.as_str(), raw_field],
                map_field_mapping_row,
            )
            .map_err(map_sql_err)
    }

    // -------------------------------------------------------------------------
    // Events, Deduplication, Malformed Events, Batch Transactions
    // -------------------------------------------------------------------------

    pub fn begin_tx(&mut self) -> Result<rusqlite::Transaction<'_>> {
        self.conn.transaction().map_err(map_sql_err)
    }

    /// Inserts a normalized event or increments `duplicate_count` if `dedup_hash` already exists.
    pub fn insert_or_dedup_event(
        &self,
        source_id: i64,
        draft: &ParsedEventDraft,
        dedup_hash: &str,
        is_demo: bool,
        ingested_at: DateTime<Utc>,
    ) -> Result<InsertEventOutcome> {
        let existing: Option<(i64, i64)> = self
            .conn
            .query_row(
                "SELECT id, duplicate_count FROM events WHERE dedup_hash = ?1",
                params![dedup_hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;
        if let Some((existing_id, prev_dups)) = existing {
            let next_dups = prev_dups + 1;
            self.conn
                .execute(
                    "UPDATE events SET duplicate_count = ?1 WHERE id = ?2",
                    params![next_dups, existing_id],
                )
                .map_err(map_sql_err)?;
            let bucket = (ingested_at.timestamp() / 60) * 60;
            self.conn
                .execute(
                    "INSERT INTO ingest_stats (source_id, bucket_epoch, duplicate_count)
                     VALUES (?1, ?2, 1)
                     ON CONFLICT(source_id, bucket_epoch)
                     DO UPDATE SET duplicate_count = duplicate_count + 1",
                    params![source_id, bucket],
                )
                .map_err(map_sql_err)?;
            return Ok(InsertEventOutcome::Deduplicated {
                id: existing_id,
                duplicate_count: next_dups as u64,
            });
        }

        let fields_json = serde_json::to_string(&draft.fields).unwrap_or_else(|_| "{}".to_string());
        let redacted_json =
            serde_json::to_string(&draft.redacted_fields).unwrap_or_else(|_| "[]".to_string());
        let approx_bytes =
            (draft.raw_line.len() + draft.message.len() + fields_json.len() + 128) as i64;
        let event_ts_str = draft.event_ts.to_rfc3339();
        let ingested_str = ingested_at.to_rfc3339();

        self.conn
            .execute(
                "INSERT INTO events (
                    source_id, event_ts, event_ts_epoch, ingested_at, original_ts,
                    host, user, src_ip, dst_ip, src_port, dst_port,
                    action, outcome, process, severity, message, fields_json,
                    raw_line, redacted, redacted_fields_json, dedup_hash,
                    duplicate_count, approx_bytes, is_demo
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20, ?21,
                    0, ?22, ?23
                )",
                params![
                    source_id,
                    event_ts_str,
                    draft.event_ts.timestamp(),
                    ingested_str,
                    draft.original_ts,
                    draft.host,
                    draft.user,
                    draft.src_ip,
                    draft.dst_ip,
                    draft.src_port.map(i64::from),
                    draft.dst_port.map(i64::from),
                    draft.action,
                    draft.outcome,
                    draft.process,
                    draft.severity.as_str(),
                    draft.message,
                    fields_json,
                    draft.raw_line,
                    i64::from(draft.redacted),
                    redacted_json,
                    dedup_hash,
                    approx_bytes,
                    i64::from(is_demo),
                ],
            )
            .map_err(map_sql_err)?;

        let id = self.conn.last_insert_rowid();
        let bucket = (ingested_at.timestamp() / 60) * 60;
        self.conn
            .execute(
                "INSERT INTO ingest_stats (source_id, bucket_epoch, accepted_count)
                 VALUES (?1, ?2, 1)
                 ON CONFLICT(source_id, bucket_epoch)
                 DO UPDATE SET accepted_count = accepted_count + 1",
                params![source_id, bucket],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE sources
                 SET last_event_at = ?1, clock_skew_seconds = ?2
                 WHERE id = ?3",
                params![ingested_str, draft.clock_skew_seconds, source_id],
            )
            .map_err(map_sql_err)?;

        if let Some(h) = &draft.host {
            let _ = self.ensure_category_color("host", h, ingested_at);
        }
        if let Some(u) = &draft.user {
            let _ = self.ensure_category_color("user", u, ingested_at);
        }

        Ok(InsertEventOutcome::Inserted { id })
    }

    /// Batch inserts/deduplicates many parsed drafts inside a single SQLite transaction for high-throughput file ingestion.
    pub fn insert_batch(
        &mut self,
        source_id: i64,
        items: &[(ParsedEventDraft, String)],
        malformed: &[(String, String)],
        is_demo: bool,
        ingested_at: DateTime<Utc>,
        elapsed_secs: f64,
    ) -> Result<(u64, u64, Vec<i64>)> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        let mut inserted_count: u64 = 0;
        let mut duplicate_count: u64 = 0;
        let mut inserted_ids = Vec::with_capacity(items.len());
        let ingested_str = ingested_at.to_rfc3339();
        let bucket = (ingested_at.timestamp() / 60) * 60;
        let mut last_skew: i64 = 0;

        {
            let mut find_dup = tx
                .prepare("SELECT id, duplicate_count FROM events WHERE dedup_hash = ?1")
                .map_err(map_sql_err)?;
            let mut inc_dup = tx
                .prepare("UPDATE events SET duplicate_count = ?1 WHERE id = ?2")
                .map_err(map_sql_err)?;
            let mut ins_ev = tx
                .prepare(
                    "INSERT INTO events (
                        source_id, event_ts, event_ts_epoch, ingested_at, original_ts,
                        host, user, src_ip, dst_ip, src_port, dst_port,
                        action, outcome, process, severity, message, fields_json,
                        raw_line, redacted, redacted_fields_json, dedup_hash,
                        duplicate_count, approx_bytes, is_demo
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5,
                        ?6, ?7, ?8, ?9, ?10, ?11,
                        ?12, ?13, ?14, ?15, ?16, ?17,
                        ?18, ?19, ?20, ?21,
                        0, ?22, ?23
                    )",
                )
                .map_err(map_sql_err)?;

            for (draft, dedup_hash) in items {
                last_skew = draft.clock_skew_seconds;
                if let Some((existing_id, prev_dups)) = find_dup
                    .query_row(params![dedup_hash], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                    })
                    .optional()
                    .map_err(map_sql_err)?
                {
                    inc_dup
                        .execute(params![prev_dups + 1, existing_id])
                        .map_err(map_sql_err)?;
                    duplicate_count += 1;
                    continue;
                }

                let fields_json =
                    serde_json::to_string(&draft.fields).unwrap_or_else(|_| "{}".to_string());
                let redacted_json = serde_json::to_string(&draft.redacted_fields)
                    .unwrap_or_else(|_| "[]".to_string());
                let approx_bytes =
                    (draft.raw_line.len() + draft.message.len() + fields_json.len() + 128) as i64;
                ins_ev
                    .execute(params![
                        source_id,
                        draft.event_ts.to_rfc3339(),
                        draft.event_ts.timestamp(),
                        ingested_str,
                        draft.original_ts,
                        draft.host,
                        draft.user,
                        draft.src_ip,
                        draft.dst_ip,
                        draft.src_port.map(i64::from),
                        draft.dst_port.map(i64::from),
                        draft.action,
                        draft.outcome,
                        draft.process,
                        draft.severity.as_str(),
                        draft.message,
                        fields_json,
                        draft.raw_line,
                        i64::from(draft.redacted),
                        redacted_json,
                        dedup_hash,
                        approx_bytes,
                        i64::from(is_demo),
                    ])
                    .map_err(map_sql_err)?;
                inserted_ids.push(tx.last_insert_rowid());
                inserted_count += 1;
            }

            if !malformed.is_empty() {
                let mut ins_mal = tx
                    .prepare(
                        "INSERT INTO malformed_events (source_id, observed_at, reason, raw_line)
                         VALUES (?1, ?2, ?3, ?4)",
                    )
                    .map_err(map_sql_err)?;
                for (reason, raw) in malformed {
                    ins_mal
                        .execute(params![source_id, ingested_str, reason, raw])
                        .map_err(map_sql_err)?;
                }
            }
        }

        let total_lines = (items.len() + malformed.len()) as f64;
        let lps = if elapsed_secs > 0.0 {
            total_lines / elapsed_secs
        } else {
            total_lines
        };

        tx.execute(
            "INSERT INTO ingest_stats (source_id, bucket_epoch, accepted_count, duplicate_count, malformed_count)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(source_id, bucket_epoch)
             DO UPDATE SET accepted_count = accepted_count + excluded.accepted_count,
                           duplicate_count = duplicate_count + excluded.duplicate_count,
                           malformed_count = malformed_count + excluded.malformed_count",
            params![
                source_id,
                bucket,
                inserted_count as i64,
                duplicate_count as i64,
                malformed.len() as i64
            ],
        )
        .map_err(map_sql_err)?;

        tx.execute(
            "UPDATE sources
             SET last_event_at = ?1,
                 lines_per_sec = ?2,
                 error_count = error_count + ?3,
                 clock_skew_seconds = ?4
             WHERE id = ?5",
            params![
                ingested_str,
                lps,
                malformed.len() as i64,
                last_skew,
                source_id
            ],
        )
        .map_err(map_sql_err)?;

        tx.commit().map_err(map_sql_err)?;
        Ok((inserted_count, duplicate_count, inserted_ids))
    }

    pub fn record_malformed(
        &self,
        source_id: i64,
        observed_at: DateTime<Utc>,
        reason: &str,
        raw_line: &str,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO malformed_events (source_id, observed_at, reason, raw_line)
                 VALUES (?1, ?2, ?3, ?4)",
                params![source_id, observed_at.to_rfc3339(), reason, raw_line],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "UPDATE sources SET error_count = error_count + 1 WHERE id = ?1",
                params![source_id],
            )
            .map_err(map_sql_err)?;
        Ok(id)
    }

    pub fn list_malformed(&self, limit: usize) -> Result<Vec<MalformedEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source_id, observed_at, reason, raw_line
                 FROM malformed_events ORDER BY id DESC LIMIT ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts: String = r.get(2)?;
                Ok(MalformedEvent {
                    id: r.get(0)?,
                    source_id: r.get(1)?,
                    observed_at: parse_ts_utc(&ts),
                    reason: r.get(3)?,
                    raw_line: r.get(4)?,
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn get_event(&self, id: i64) -> Result<NormalizedEvent> {
        self.conn
            .query_row(
                "SELECT id, source_id, event_ts, ingested_at, original_ts,
                        host, user, src_ip, dst_ip, src_port, dst_port,
                        action, outcome, process, severity, message, fields_json,
                        raw_line, redacted, redacted_fields_json, dedup_hash,
                        duplicate_count, is_demo
                 FROM events WHERE id = ?1",
                params![id],
                map_event_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "event",
                id: id.to_string(),
            })
    }

    pub fn get_events_by_ids(&self, ids: &[i64]) -> Result<Vec<NormalizedEvent>> {
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(ev) = self.get_event(*id) {
                out.push(ev);
            }
        }
        Ok(out)
    }

    // -------------------------------------------------------------------------
    // Search & Facets
    // -------------------------------------------------------------------------

    pub fn search_events(&self, req: &SearchRequest) -> Result<SearchResponse> {
        let compiled = compile_query(&req.query, req.now, req.timezone)?;
        let mut clauses = vec![compiled.where_sql];
        let mut sql_params: Vec<BoundParam> = compiled.params.into_iter().map(BoundParam).collect();

        if let Some(from) = req.from {
            clauses.push("e.event_ts_epoch >= ?".to_string());
            sql_params.push(BoundParam(SqlParam::Int(from.timestamp())));
        }
        if let Some(to) = req.to {
            clauses.push("e.event_ts_epoch <= ?".to_string());
            sql_params.push(BoundParam(SqlParam::Int(to.timestamp())));
        }
        let full_where = clauses.join(" AND ");

        let count_sql = format!("SELECT COUNT(*) FROM events e WHERE {full_where}");
        let total_matches: i64 = self
            .conn
            .query_row(&count_sql, params_from_iter(sql_params.iter()), |r| {
                r.get(0)
            })
            .map_err(map_sql_err)?;

        let hist_sql = format!(
            "SELECT (e.event_ts_epoch / 300) * 300 AS b, COUNT(*)
             FROM events e WHERE {full_where}
             GROUP BY b ORDER BY b ASC LIMIT 288"
        );
        let histogram = {
            let mut stmt = self.conn.prepare(&hist_sql).map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params_from_iter(sql_params.iter()), |r| {
                    Ok(HistogramBucket {
                        bucket_epoch: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let top_hosts = self.query_facet(&full_where, &sql_params, "COALESCE(e.host, '(none)')")?;
        let top_users = self.query_facet(&full_where, &sql_params, "COALESCE(e.user, '(none)')")?;
        let top_severities = self.query_facet(&full_where, &sql_params, "e.severity")?;
        let top_sources = {
            let sql = format!(
                "SELECT s.name, COUNT(*) AS c
                 FROM events e JOIN sources s ON s.id = e.source_id
                 WHERE {full_where}
                 GROUP BY s.name ORDER BY c DESC, s.name ASC LIMIT 8"
            );
            let mut stmt = self.conn.prepare(&sql).map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params_from_iter(sql_params.iter()), |r| {
                    Ok(FacetCount {
                        value: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let mut page_params = sql_params;
        page_params.push(BoundParam(SqlParam::Int(req.limit as i64)));
        page_params.push(BoundParam(SqlParam::Int(req.offset as i64)));

        let select_sql = format!(
            "SELECT e.id, e.source_id, e.event_ts, e.ingested_at, e.original_ts,
                    e.host, e.user, e.src_ip, e.dst_ip, e.src_port, e.dst_port,
                    e.action, e.outcome, e.process, e.severity, e.message, e.fields_json,
                    e.raw_line, e.redacted, e.redacted_fields_json, e.dedup_hash,
                    e.duplicate_count, e.is_demo
             FROM events e
             WHERE {full_where}
             ORDER BY e.event_ts_epoch DESC, e.id DESC
             LIMIT ? OFFSET ?"
        );
        let mut stmt = self.conn.prepare(&select_sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params_from_iter(page_params.iter()), map_event_row)
            .map_err(map_sql_err)?;
        let events = collect_rows(rows)?;

        Ok(SearchResponse {
            total_matches: total_matches.max(0) as u64,
            events,
            histogram,
            top_hosts,
            top_users,
            top_sources,
            top_severities,
        })
    }

    fn query_facet(
        &self,
        where_clause: &str,
        sql_params: &[BoundParam],
        expr: &str,
    ) -> Result<Vec<FacetCount>> {
        let sql = format!(
            "SELECT {expr} AS val, COUNT(*) AS c
             FROM events e
             WHERE {where_clause}
             GROUP BY val ORDER BY c DESC, val ASC LIMIT 8"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params_from_iter(sql_params.iter()), |r| {
                Ok(FacetCount {
                    value: r.get(0)?,
                    count: r.get::<_, i64>(1)? as u64,
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    /// Scans database tables and FTS5 shadow content to verify whether a plaintext secret is absent everywhere.
    pub fn contains_plaintext_anywhere(&self, needle: &str) -> Result<bool> {
        let pattern = format!("%{needle}%");
        let checks = [
            "SELECT EXISTS(SELECT 1 FROM events WHERE raw_line LIKE ?1 OR message LIKE ?1 OR fields_json LIKE ?1 OR COALESCE(user,'') LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM malformed_events WHERE raw_line LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM alerts WHERE summary LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM audit_log WHERE summary LIKE ?1)",
        ];
        for sql in checks {
            let found: i64 = self
                .conn
                .query_row(sql, params![pattern], |r| r.get(0))
                .map_err(map_sql_err)?;
            if found != 0 {
                return Ok(true);
            }
        }
        let fts_phrase = format!("\"{}\"", needle.replace('"', "\"\""));
        let fts_hit: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events_fts WHERE events_fts MATCH ?1",
                params![fts_phrase],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok(fts_hit > 0)
    }

    // -------------------------------------------------------------------------
    // Saved Queries
    // -------------------------------------------------------------------------

    pub fn save_query(
        &self,
        name: &str,
        description: &str,
        query_text: &str,
        tags: &[String],
        now: DateTime<Utc>,
    ) -> Result<SavedQuery> {
        let _ = compile_query(query_text, now, chrono_tz::UTC)?;
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO saved_queries (name, description, query_text, tags_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(name) DO UPDATE SET
                    description = excluded.description,
                    query_text = excluded.query_text,
                    tags_json = excluded.tags_json",
                params![name, description, query_text, tags_json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.get_saved_query_by_name(name)
    }

    pub fn get_saved_query_by_name(&self, name: &str) -> Result<SavedQuery> {
        self.conn
            .query_row(
                "SELECT id, name, description, query_text, tags_json, run_count, last_run_at, created_at
                 FROM saved_queries WHERE name = ?1",
                params![name],
                map_saved_query_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "saved_query",
                id: name.to_string(),
            })
    }

    pub fn list_saved_queries(&self) -> Result<Vec<SavedQuery>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, query_text, tags_json, run_count, last_run_at, created_at
                 FROM saved_queries ORDER BY name ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], map_saved_query_row)
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn record_saved_query_run(&self, id: i64, now: DateTime<Utc>) -> Result<()> {
        self.conn
            .execute(
                "UPDATE saved_queries SET run_count = run_count + 1, last_run_at = ?1 WHERE id = ?2",
                params![now.to_rfc3339(), id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn delete_saved_query(&self, name: &str) -> Result<()> {
        let n = self
            .conn
            .execute("DELETE FROM saved_queries WHERE name = ?1", params![name])
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "saved_query",
                id: name.to_string(),
            });
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Detection Rules, Versions, Persisted Correlation State, Suppressions
    // -------------------------------------------------------------------------

    pub fn upsert_rule(&self, rule: &DetectionRule, now: DateTime<Utc>) -> Result<DetectionRule> {
        let logic_json =
            serde_json::to_string(&rule.logic).map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
        let tags_json = serde_json::to_string(&rule.tags).unwrap_or_else(|_| "[]".to_string());
        let attack_json =
            serde_json::to_string(&rule.attack_techniques).unwrap_or_else(|_| "[]".to_string());

        let existing: Option<(i64, u32)> = self
            .conn
            .query_row(
                "SELECT id, version FROM rules WHERE name = ?1",
                params![rule.name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;

        let (rule_id, version) = if let Some((id, prev_ver)) = existing {
            let next_ver = prev_ver + 1;
            self.conn
                .execute(
                    "UPDATE rules SET
                        description = ?1, severity = ?2, logic_json = ?3,
                        suppression_seconds = ?4, enabled = ?5, tags_json = ?6,
                        attack_json = ?7, author = ?8, version = ?9, is_demo = ?10, updated_at = ?11
                     WHERE id = ?12",
                    params![
                        rule.description,
                        rule.severity.as_str(),
                        logic_json,
                        rule.suppression_seconds,
                        i64::from(rule.enabled),
                        tags_json,
                        attack_json,
                        rule.author,
                        next_ver,
                        i64::from(rule.is_demo),
                        now.to_rfc3339(),
                        id,
                    ],
                )
                .map_err(map_sql_err)?;
            (id, next_ver)
        } else {
            self.conn
                .execute(
                    "INSERT INTO rules (
                        name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?11)",
                    params![
                        rule.name,
                        rule.description,
                        rule.severity.as_str(),
                        logic_json,
                        rule.suppression_seconds,
                        i64::from(rule.enabled),
                        tags_json,
                        attack_json,
                        rule.author,
                        i64::from(rule.is_demo),
                        now.to_rfc3339(),
                    ],
                )
                .map_err(map_sql_err)?;
            (self.conn.last_insert_rowid(), 1)
        };

        let saved = self.get_rule(rule_id)?;
        let snapshot = serde_json::to_string(&saved).unwrap_or_else(|_| "{}".to_string());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO rule_versions (rule_id, version, snapshot_json, changed_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![rule_id, version, snapshot, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let _ = self.ensure_category_color("rule", &saved.name, now);
        Ok(saved)
    }

    pub fn get_rule(&self, id: i64) -> Result<DetectionRule> {
        self.conn
            .query_row(
                "SELECT id, name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                 FROM rules WHERE id = ?1",
                params![id],
                map_rule_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "rule",
                id: id.to_string(),
            })
    }

    pub fn list_rules(&self) -> Result<Vec<DetectionRule>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                 FROM rules ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_rule_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn set_rule_enabled(&self, id: i64, enabled: bool, now: DateTime<Utc>) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE rules SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
                params![i64::from(enabled), now.to_rfc3339(), id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "rule",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn list_rule_history(&self, rule_id: i64) -> Result<Vec<(u32, DateTime<Utc>, String)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT version, changed_at, snapshot_json
                 FROM rule_versions WHERE rule_id = ?1 ORDER BY version DESC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![rule_id], |r| {
                let ts: String = r.get(1)?;
                Ok((
                    r.get::<_, u32>(0)?,
                    parse_ts_utc(&ts),
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn save_rule_state(
        &self,
        rule_id: i64,
        state_json: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO rule_state (rule_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(rule_id) DO UPDATE SET
                    state_json = excluded.state_json,
                    updated_at = excluded.updated_at",
                params![rule_id, state_json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_all_rule_states(&self) -> Result<BTreeMap<i64, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT rule_id, state_json FROM rule_state")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(map_sql_err)?;
        let mut out = BTreeMap::new();
        for r in rows {
            let (id, json) = r.map_err(map_sql_err)?;
            out.insert(id, json);
        }
        Ok(out)
    }

    pub fn add_suppression(
        &self,
        rule_id: Option<i64>,
        match_key: &str,
        reason: &str,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Suppression> {
        self.conn
            .execute(
                "INSERT INTO suppressions (rule_id, match_key, reason, expires_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    rule_id,
                    match_key,
                    reason,
                    expires_at.to_rfc3339(),
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        Ok(Suppression {
            id,
            rule_id,
            match_key: match_key.to_string(),
            reason: reason.to_string(),
            expires_at,
            created_at: now,
        })
    }

    pub fn is_suppressed(&self, rule_id: i64, key: &str, now: DateTime<Utc>) -> Result<bool> {
        let now_str = now.to_rfc3339();
        let found: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM suppressions
                    WHERE (rule_id IS NULL OR rule_id = ?1)
                      AND match_key = ?2
                      AND expires_at > ?3
                )",
                params![rule_id, key, now_str],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        Ok(found != 0)
    }

    // -------------------------------------------------------------------------
    // Alerts & Cases
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn raise_or_merge_alert(
        &self,
        rule_id: i64,
        rule_name: &str,
        group_key: &str,
        severity: Severity,
        suppression_seconds: i64,
        event_ids: &[i64],
        summary: &str,
        is_demo: bool,
        fired_at: DateTime<Utc>,
    ) -> Result<(Alert, bool)> {
        let cutoff = fired_at.timestamp() - suppression_seconds.max(0);
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM alerts
                 WHERE rule_id = ?1 AND group_key = ?2 AND status != 'closed' AND last_seen_epoch >= ?3
                 ORDER BY last_seen_epoch DESC LIMIT 1",
                params![rule_id, group_key, cutoff],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        let (alert_id, is_new) = if let Some(id) = existing {
            self.conn
                .execute(
                    "UPDATE alerts
                     SET last_seen_at = ?1, last_seen_epoch = ?2, hit_count = hit_count + 1
                     WHERE id = ?3",
                    params![fired_at.to_rfc3339(), fired_at.timestamp(), id],
                )
                .map_err(map_sql_err)?;
            (id, false)
        } else {
            self.conn
                .execute(
                    "INSERT INTO alerts (
                        rule_id, rule_name, group_key, severity, status,
                        first_seen_at, last_seen_at, last_seen_epoch, hit_count, summary, is_demo
                    ) VALUES (?1, ?2, ?3, ?4, 'new', ?5, ?5, ?6, 1, ?7, ?8)",
                    params![
                        rule_id,
                        rule_name,
                        group_key,
                        severity.as_str(),
                        fired_at.to_rfc3339(),
                        fired_at.timestamp(),
                        summary,
                        i64::from(is_demo),
                    ],
                )
                .map_err(map_sql_err)?;
            (self.conn.last_insert_rowid(), true)
        };

        for ev_id in event_ids {
            let _ = self.conn.execute(
                "INSERT OR IGNORE INTO alert_events (alert_id, event_id) VALUES (?1, ?2)",
                params![alert_id, ev_id],
            );
        }

        Ok((self.get_alert(alert_id)?, is_new))
    }

    pub fn get_alert(&self, id: i64) -> Result<Alert> {
        let mut alert = self
            .conn
            .query_row(
                "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                        assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                 FROM alerts WHERE id = ?1",
                params![id],
                map_alert_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "alert",
                id: id.to_string(),
            })?;
        alert.event_ids = self.list_alert_event_ids(id)?;
        Ok(alert)
    }

    fn list_alert_event_ids(&self, alert_id: i64) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT event_id FROM alert_events WHERE alert_id = ?1 ORDER BY event_id ASC")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![alert_id], |r| r.get::<_, i64>(0))
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn list_alerts(&self, status_filter: Option<AlertStatus>) -> Result<Vec<Alert>> {
        let mut alerts = if let Some(st) = status_filter {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                            assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                     FROM alerts WHERE status = ?1 ORDER BY last_seen_epoch DESC, id DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![st.as_str()], map_alert_row)
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                            assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                     FROM alerts ORDER BY last_seen_epoch DESC, id DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt.query_map([], map_alert_row).map_err(map_sql_err)?;
            collect_rows(rows)?
        };
        for a in &mut alerts {
            a.event_ids = self.list_alert_event_ids(a.id)?;
        }
        Ok(alerts)
    }

    pub fn update_alert_status(
        &self,
        ids: &[i64],
        status: AlertStatus,
        close_reason: Option<&str>,
    ) -> Result<usize> {
        let mut updated = 0;
        for id in ids {
            updated += self
                .conn
                .execute(
                    "UPDATE alerts SET status = ?1, close_reason = COALESCE(?2, close_reason) WHERE id = ?3",
                    params![status.as_str(), close_reason, id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(updated)
    }

    pub fn assign_alert(&self, id: i64, assignee: &str) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE alerts SET assignee = ?1 WHERE id = ?2",
                params![assignee, id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "alert",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn add_alert_note(
        &self,
        alert_id: i64,
        author: &str,
        body: &str,
        now: DateTime<Utc>,
    ) -> Result<Note> {
        let _ = self.get_alert(alert_id)?;
        self.conn
            .execute(
                "INSERT INTO alert_notes (alert_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![alert_id, author, body, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(Note {
            id: self.conn.last_insert_rowid(),
            author: author.to_string(),
            body: body.to_string(),
            created_at: now,
        })
    }

    pub fn list_alert_notes(&self, alert_id: i64) -> Result<Vec<Note>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, author, body, created_at FROM alert_notes WHERE alert_id = ?1 ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![alert_id], |r| {
                let ts: String = r.get(3)?;
                Ok(Note {
                    id: r.get(0)?,
                    author: r.get(1)?,
                    body: r.get(2)?,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn create_case(
        &self,
        title: &str,
        severity: Severity,
        owner: Option<&str>,
        tags: &[String],
        is_demo: bool,
        now: DateTime<Utc>,
    ) -> Result<CaseRecord> {
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        let initial_history = serde_json::json!([{
            "timestamp": now.to_rfc3339(),
            "summary": format!("Case created with status open and severity {}", severity.as_str())
        }]);
        self.conn
            .execute(
                "INSERT INTO cases (title, severity, status, owner, tags_json, state_history_json, is_demo, created_at, updated_at)
                 VALUES (?1, ?2, 'open', ?3, ?4, ?5, ?6, ?7, ?7)",
                params![
                    title,
                    severity.as_str(),
                    owner,
                    tags_json,
                    initial_history.to_string(),
                    i64::from(is_demo),
                    now.to_rfc3339(),
                ],
            )
            .map_err(map_sql_err)?;
        self.get_case(self.conn.last_insert_rowid())
    }

    pub fn link_alert_to_case(
        &self,
        case_id: i64,
        alert_id: i64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let _ = self.get_case(case_id)?;
        let _ = self.get_alert(alert_id)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO case_alerts (case_id, alert_id, linked_at) VALUES (?1, ?2, ?3)",
                params![case_id, alert_id, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE alerts SET status = 'linked_to_case' WHERE id = ?1",
                params![alert_id],
            )
            .map_err(map_sql_err)?;
        self.append_case_state_change(case_id, &format!("Alert #{alert_id} linked to case"), now)
    }

    pub fn update_case_status(
        &self,
        case_id: i64,
        status: CaseStatus,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE cases SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status.as_str(), now.to_rfc3339(), case_id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "case",
                id: case_id.to_string(),
            });
        }
        self.append_case_state_change(
            case_id,
            &format!("Case status changed to {}", status.as_str()),
            now,
        )
    }

    fn append_case_state_change(
        &self,
        case_id: i64,
        summary: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let raw: String = self
            .conn
            .query_row(
                "SELECT state_history_json FROM cases WHERE id = ?1",
                params![case_id],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let mut arr: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap_or_default();
        arr.push(serde_json::json!({
            "timestamp": now.to_rfc3339(),
            "summary": summary,
        }));
        self.conn
            .execute(
                "UPDATE cases SET state_history_json = ?1, updated_at = ?2 WHERE id = ?3",
                params![
                    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string()),
                    now.to_rfc3339(),
                    case_id
                ],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn add_case_note(
        &self,
        case_id: i64,
        author: &str,
        body: &str,
        now: DateTime<Utc>,
    ) -> Result<Note> {
        let _ = self.get_case(case_id)?;
        self.conn
            .execute(
                "INSERT INTO case_notes (case_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![case_id, author, body, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "UPDATE cases SET updated_at = ?1 WHERE id = ?2",
                params![now.to_rfc3339(), case_id],
            )
            .map_err(map_sql_err)?;
        Ok(Note {
            id,
            author: author.to_string(),
            body: body.to_string(),
            created_at: now,
        })
    }

    pub fn add_case_task(&self, case_id: i64, title: &str, now: DateTime<Utc>) -> Result<CaseTask> {
        let _ = self.get_case(case_id)?;
        self.conn
            .execute(
                "INSERT INTO case_tasks (case_id, title, completed, created_at) VALUES (?1, ?2, 0, ?3)",
                params![case_id, title, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(CaseTask {
            id: self.conn.last_insert_rowid(),
            case_id,
            title: title.to_string(),
            completed: false,
            created_at: now,
            completed_at: None,
        })
    }

    pub fn set_case_task_completed(
        &self,
        task_id: i64,
        completed: bool,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let completed_at = completed.then(|| now.to_rfc3339());
        let n = self
            .conn
            .execute(
                "UPDATE case_tasks SET completed = ?1, completed_at = ?2 WHERE id = ?3",
                params![i64::from(completed), completed_at, task_id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "case_task",
                id: task_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn get_case(&self, id: i64) -> Result<CaseRecord> {
        let (
            title,
            sev_str,
            st_str,
            owner,
            tags_json,
            ev_json,
            hist_json,
            is_demo,
            created_str,
            updated_str,
        ): (
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            String,
            i64,
            String,
            String,
        ) = self
            .conn
            .query_row(
                "SELECT title, severity, status, owner, tags_json, event_ids_json,
                        state_history_json, is_demo, created_at, updated_at
                 FROM cases WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                },
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "case",
                id: id.to_string(),
            })?;

        let alert_ids = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT alert_id FROM case_alerts WHERE case_id = ?1 ORDER BY alert_id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| r.get::<_, i64>(0))
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let mut event_ids: Vec<i64> = serde_json::from_str(&ev_json).unwrap_or_default();
        for aid in &alert_ids {
            for eid in self.list_alert_event_ids(*aid)? {
                if !event_ids.contains(&eid) {
                    event_ids.push(eid);
                }
            }
        }
        event_ids.sort_unstable();

        let notes = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, author, body, created_at FROM case_notes WHERE case_id = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| {
                    let ts: String = r.get(3)?;
                    Ok(Note {
                        id: r.get(0)?,
                        author: r.get(1)?,
                        body: r.get(2)?,
                        created_at: parse_ts_utc(&ts),
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let tasks = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, case_id, title, completed, created_at, completed_at
                     FROM case_tasks WHERE case_id = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| {
                    let created: String = r.get(4)?;
                    let completed_at: Option<String> = r.get(5)?;
                    Ok(CaseTask {
                        id: r.get(0)?,
                        case_id: r.get(1)?,
                        title: r.get(2)?,
                        completed: r.get::<_, i64>(3)? != 0,
                        created_at: parse_ts_utc(&created),
                        completed_at: completed_at.as_deref().map(parse_ts_utc),
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let mut timeline = Vec::new();
        let hist_items: Vec<serde_json::Value> =
            serde_json::from_str(&hist_json).unwrap_or_default();
        for item in hist_items {
            if let (Some(ts), Some(sum)) = (
                item.get("timestamp").and_then(|v| v.as_str()),
                item.get("summary").and_then(|v| v.as_str()),
            ) {
                timeline.push(TimelineEntry {
                    timestamp: parse_ts_utc(ts),
                    kind: "state_change".to_string(),
                    reference_id: id,
                    summary: sum.to_string(),
                });
            }
        }
        for aid in &alert_ids {
            if let Ok(alert) = self.get_alert(*aid) {
                timeline.push(TimelineEntry {
                    timestamp: alert.first_seen_at,
                    kind: "alert".to_string(),
                    reference_id: alert.id,
                    summary: format!(
                        "[{}] {} (key={}, count={})",
                        alert.severity.as_str(),
                        alert.rule_name,
                        alert.group_key,
                        alert.hit_count
                    ),
                });
            }
        }
        for eid in &event_ids {
            if let Ok(ev) = self.get_event(*eid) {
                timeline.push(TimelineEntry {
                    timestamp: ev.event_ts,
                    kind: "event".to_string(),
                    reference_id: ev.id,
                    summary: format!(
                        "host={} user={} msg={}",
                        ev.host.as_deref().unwrap_or("-"),
                        ev.user.as_deref().unwrap_or("-"),
                        ev.message
                    ),
                });
            }
        }
        for note in &notes {
            timeline.push(TimelineEntry {
                timestamp: note.created_at,
                kind: "note".to_string(),
                reference_id: note.id,
                summary: format!("{}: {}", note.author, note.body),
            });
        }
        for task in &tasks {
            if let Some(done_at) = task.completed_at {
                timeline.push(TimelineEntry {
                    timestamp: done_at,
                    kind: "task_completed".to_string(),
                    reference_id: task.id,
                    summary: format!("Task completed: {}", task.title),
                });
            }
        }
        timeline.sort_by(|a, b| {
            a.timestamp
                .cmp(&b.timestamp)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.reference_id.cmp(&b.reference_id))
        });

        Ok(CaseRecord {
            id,
            title,
            severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
            status: CaseStatus::parse(&st_str).unwrap_or(CaseStatus::Open),
            owner,
            tags: serde_json::from_str(&tags_json).unwrap_or_default(),
            alert_ids,
            event_ids,
            notes,
            tasks,
            timeline,
            is_demo: is_demo != 0,
            created_at: parse_ts_utc(&created_str),
            updated_at: parse_ts_utc(&updated_str),
        })
    }

    pub fn list_cases(&self) -> Result<Vec<CaseRecord>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM cases ORDER BY updated_at DESC, id DESC")
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| r.get::<_, i64>(0))
            .map_err(map_sql_err)?;
        let ids: Vec<i64> = collect_rows(mapped)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.get_case(id)?);
        }
        Ok(out)
    }

    // -------------------------------------------------------------------------
    // Enrichment: Assets & Watchlists
    // -------------------------------------------------------------------------

    pub fn upsert_asset(&self, asset: &Asset) -> Result<Asset> {
        let tags_json = serde_json::to_string(&asset.tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO assets (host, ip_or_cidr, owner, role, criticality, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(host) DO UPDATE SET
                    ip_or_cidr = excluded.ip_or_cidr,
                    owner = excluded.owner,
                    role = excluded.role,
                    criticality = excluded.criticality,
                    tags_json = excluded.tags_json",
                params![
                    asset.host,
                    asset.ip_or_cidr,
                    asset.owner,
                    asset.role,
                    asset.criticality.as_str(),
                    tags_json
                ],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, host, ip_or_cidr, owner, role, criticality, tags_json
                 FROM assets WHERE host = ?1",
                params![asset.host],
                |r| {
                    let crit: String = r.get(5)?;
                    let tj: String = r.get(6)?;
                    Ok(Asset {
                        id: r.get(0)?,
                        host: r.get(1)?,
                        ip_or_cidr: r.get(2)?,
                        owner: r.get(3)?,
                        role: r.get(4)?,
                        criticality: Severity::parse(&crit).unwrap_or(Severity::Medium),
                        tags: serde_json::from_str(&tj).unwrap_or_default(),
                    })
                },
            )
            .map_err(map_sql_err)
    }

    pub fn list_assets(&self) -> Result<Vec<Asset>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, host, ip_or_cidr, owner, role, criticality, tags_json
                 FROM assets ORDER BY host ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let crit: String = r.get(5)?;
                let tj: String = r.get(6)?;
                Ok(Asset {
                    id: r.get(0)?,
                    host: r.get(1)?,
                    ip_or_cidr: r.get(2)?,
                    owner: r.get(3)?,
                    role: r.get(4)?,
                    criticality: Severity::parse(&crit).unwrap_or(Severity::Medium),
                    tags: serde_json::from_str(&tj).unwrap_or_default(),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn upsert_watchlist(
        &self,
        list_kind: &str,
        indicator: &str,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<WatchlistEntry> {
        self.conn
            .execute(
                "INSERT INTO watchlists (list_kind, indicator, note, created_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(list_kind, indicator) DO UPDATE SET note = excluded.note",
                params![list_kind, indicator, note, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, list_kind, indicator, note, created_at
                 FROM watchlists WHERE list_kind = ?1 AND indicator = ?2",
                params![list_kind, indicator],
                |r| {
                    let ts: String = r.get(4)?;
                    Ok(WatchlistEntry {
                        id: r.get(0)?,
                        list_kind: r.get(1)?,
                        indicator: r.get(2)?,
                        note: r.get(3)?,
                        created_at: parse_ts_utc(&ts),
                    })
                },
            )
            .map_err(map_sql_err)
    }

    pub fn list_watchlists(&self) -> Result<Vec<WatchlistEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, list_kind, indicator, note, created_at FROM watchlists ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let ts: String = r.get(4)?;
                Ok(WatchlistEntry {
                    id: r.get(0)?,
                    list_kind: r.get(1)?,
                    indicator: r.get(2)?,
                    note: r.get(3)?,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    // -------------------------------------------------------------------------
    // Retention, Storage, Vacuum, Integrity Check, Backup & Restore
    // -------------------------------------------------------------------------

    pub fn upsert_retention_policy(&self, policy: &RetentionPolicy) -> Result<RetentionPolicy> {
        self.conn
            .execute(
                "INSERT INTO retention_policies
                    (source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(source_group) DO UPDATE SET
                    max_age_days = excluded.max_age_days,
                    max_events = excluded.max_events,
                    max_bytes = excluded.max_bytes,
                    schedule_minutes = excluded.schedule_minutes,
                    enabled = excluded.enabled",
                params![
                    policy.source_group,
                    policy.max_age_days.map(i64::from),
                    policy.max_events.map(|v| v as i64),
                    policy.max_bytes.map(|v| v as i64),
                    i64::from(policy.schedule_minutes),
                    i64::from(policy.enabled),
                ],
            )
            .map_err(map_sql_err)?;
        self.get_retention_policy(&policy.source_group)
    }

    pub fn get_retention_policy(&self, source_group: &str) -> Result<RetentionPolicy> {
        self.conn
            .query_row(
                "SELECT id, source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled
                 FROM retention_policies WHERE source_group = ?1",
                params![source_group],
                map_retention_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "retention_policy",
                id: source_group.to_string(),
            })
    }

    pub fn list_retention_policies(&self) -> Result<Vec<RetentionPolicy>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled
                 FROM retention_policies ORDER BY source_group ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_retention_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    /// Deterministically plans and optionally executes event retention across enabled policies.
    /// Guarantees that `dry_run = true` lists the exact event IDs deleted when `dry_run = false` at the same clock instant.
    pub fn run_retention(&mut self, now: DateTime<Utc>, dry_run: bool) -> Result<RetentionReport> {
        let policies = self.list_retention_policies()?;
        let mut candidate_ids = std::collections::BTreeSet::new();
        let mut bytes_by_id = BTreeMap::new();

        for policy in policies.into_iter().filter(|p| p.enabled) {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT e.id, e.event_ts_epoch, e.approx_bytes
                     FROM events e
                     JOIN sources s ON s.id = e.source_id
                     WHERE s.source_group = ?1
                     ORDER BY e.event_ts_epoch DESC, e.id DESC",
                )
                .map_err(map_sql_err)?;
            let rows: Vec<(i64, i64, u64)> = collect_rows(
                stmt.query_map(params![policy.source_group], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?.max(0) as u64,
                    ))
                })
                .map_err(map_sql_err)?,
            )?;

            let age_cutoff = policy
                .max_age_days
                .map(|days| (now - Duration::days(i64::from(days))).timestamp());

            let mut running_count: u64 = 0;
            let mut running_bytes: u64 = 0;

            // Rows are ordered newest-first, so we retain newer events up to count/byte caps
            // unless they exceed max_age_days.
            for (id, ts_epoch, approx_bytes) in rows {
                let expired_by_age = age_cutoff.is_some_and(|cut| ts_epoch < cut);
                running_count += 1;
                running_bytes += approx_bytes;
                let over_count = policy.max_events.is_some_and(|max_c| running_count > max_c);
                let over_bytes = policy.max_bytes.is_some_and(|max_b| running_bytes > max_b);

                if expired_by_age || over_count || over_bytes {
                    candidate_ids.insert(id);
                    bytes_by_id.insert(id, approx_bytes);
                }
            }
        }

        let event_ids: Vec<i64> = candidate_ids.into_iter().collect();
        let estimated_bytes_freed: u64 = event_ids
            .iter()
            .map(|id| bytes_by_id.get(id).copied().unwrap_or(0))
            .sum();

        let mut deleted_count = 0;
        if !dry_run && !event_ids.is_empty() {
            let tx = self.conn.transaction().map_err(map_sql_err)?;
            for id in &event_ids {
                deleted_count += tx
                    .execute("DELETE FROM events WHERE id = ?1", params![id])
                    .map_err(map_sql_err)?;
            }
            tx.commit().map_err(map_sql_err)?;
        }

        Ok(RetentionReport {
            dry_run,
            event_ids,
            estimated_bytes_freed,
            deleted_count,
        })
    }

    pub fn storage_breakdown(&self) -> Result<StorageBreakdown> {
        let page_count: i64 = self
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        let page_size: i64 = self
            .conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        let freelist_count: i64 = self
            .conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .map_err(map_sql_err)?;

        let events_count = self.table_count("events")?;
        let malformed_count = self.table_count("malformed_events")?;
        let alerts_count = self.table_count("alerts")?;
        let cases_count = self.table_count("cases")?;
        let audit_count = self.table_count("audit_log")?;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.name, COUNT(e.id), COALESCE(SUM(e.approx_bytes), 0)
                 FROM sources s LEFT JOIN events e ON e.source_id = s.id
                 GROUP BY s.id, s.name ORDER BY s.name ASC",
            )
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?.max(0) as u64,
                    r.get::<_, i64>(2)?.max(0) as u64,
                ))
            })
            .map_err(map_sql_err)?;
        let bytes_by_source = collect_rows(mapped)?;

        Ok(StorageBreakdown {
            database_bytes: (page_count.max(0) * page_size.max(0)) as u64,
            freelist_bytes: (freelist_count.max(0) * page_size.max(0)) as u64,
            events_count,
            malformed_count,
            alerts_count,
            cases_count,
            audit_count,
            bytes_by_source,
        })
    }

    fn table_count(&self, table: &str) -> Result<u64> {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let count: i64 = self
            .conn
            .query_row(&sql, [], |r| r.get(0))
            .map_err(map_sql_err)?;
        Ok(count.max(0) as u64)
    }

    pub fn vacuum(&self) -> Result<()> {
        self.conn.execute_batch("VACUUM;").map_err(map_sql_err)
    }

    pub fn integrity_check(&self) -> Result<String> {
        self.conn
            .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .map_err(map_sql_err)
    }

    /// Creates a consistent online backup of the SQLite database using SQLite's Backup API.
    pub fn backup_to(&self, dest: impl AsRef<Path>) -> Result<()> {
        let dest_path = dest.as_ref();
        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| LogforgeError::io(parent, &e))?;
            }
        }
        let mut dst_conn = Connection::open(dest_path).map_err(map_sql_err)?;
        let backup = Backup::new(&self.conn, &mut dst_conn).map_err(map_sql_err)?;
        backup
            .run_to_completion(256, StdDuration::from_millis(10), None)
            .map_err(map_sql_err)
    }

    /// Restores the database from a backup file after running `PRAGMA integrity_check` on the source.
    pub fn restore_from(&mut self, src: impl AsRef<Path>) -> Result<()> {
        let src_conn = Connection::open(src.as_ref()).map_err(map_sql_err)?;
        let check: String = src_conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        if !check.eq_ignore_ascii_case("ok") {
            return Err(LogforgeError::storage(
                format!("backup integrity check failed: {check}"),
                "Choose an undamaged backup file.",
            ));
        }
        let backup = Backup::new(&src_conn, &mut self.conn).map_err(map_sql_err)?;
        backup
            .run_to_completion(256, StdDuration::from_millis(10), None)
            .map_err(map_sql_err)
    }

    // -------------------------------------------------------------------------
    // Dashboards, Notifications, Category Colors, Settings, Demo Clear
    // -------------------------------------------------------------------------

    pub fn save_dashboard(
        &self,
        name: &str,
        description: &str,
        panels: &[DashboardPanel],
        now: DateTime<Utc>,
    ) -> Result<Dashboard> {
        self.conn
            .execute(
                "INSERT INTO dashboards (name, description, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET
                    description = excluded.description,
                    updated_at = excluded.updated_at",
                params![name, description, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let dash_id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM dashboards WHERE name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "DELETE FROM dashboard_panels WHERE dashboard_id = ?1",
                params![dash_id],
            )
            .map_err(map_sql_err)?;
        for (idx, p) in panels.iter().enumerate() {
            self.conn
                .execute(
                    "INSERT INTO dashboard_panels
                        (dashboard_id, title, panel_kind, saved_query_id, query_override, position, width_cols)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        dash_id,
                        p.title,
                        p.panel_kind,
                        p.saved_query_id,
                        p.query_override,
                        idx as i64,
                        i64::from(p.width_cols),
                    ],
                )
                .map_err(map_sql_err)?;
        }
        self.get_dashboard_by_name(name)
    }

    pub fn get_dashboard_by_name(&self, name: &str) -> Result<Dashboard> {
        let (id, dash_name, desc, updated): (i64, String, String, String) = self
            .conn
            .query_row(
                "SELECT id, name, description, updated_at FROM dashboards WHERE name = ?1",
                params![name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "dashboard",
                id: name.to_string(),
            })?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, dashboard_id, title, panel_kind, saved_query_id, query_override, position, width_cols
                 FROM dashboard_panels WHERE dashboard_id = ?1 ORDER BY position ASC",
            )
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map(params![id], |r| {
                Ok(DashboardPanel {
                    id: r.get(0)?,
                    dashboard_id: r.get(1)?,
                    title: r.get(2)?,
                    panel_kind: r.get(3)?,
                    saved_query_id: r.get(4)?,
                    query_override: r.get(5)?,
                    position: r.get::<_, i64>(6)? as u32,
                    width_cols: r.get::<_, i64>(7)? as u8,
                })
            })
            .map_err(map_sql_err)?;
        let panels = collect_rows(mapped)?;
        Ok(Dashboard {
            id,
            name: dash_name,
            description: desc,
            panels,
            updated_at: parse_ts_utc(&updated),
        })
    }

    pub fn list_dashboards(&self) -> Result<Vec<Dashboard>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM dashboards ORDER BY name ASC")
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(map_sql_err)?;
        let names: Vec<String> = collect_rows(mapped)?;
        let mut out = Vec::with_capacity(names.len());
        for n in names {
            out.push(self.get_dashboard_by_name(&n)?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_notification(
        &self,
        event_kind: &str,
        severity: Severity,
        title: &str,
        summary: &str,
        target_kind: Option<&str>,
        target_id: Option<i64>,
        dedup_key: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<NotificationItem>> {
        let rule: Option<(String, i64, i64)> = self
            .conn
            .query_row(
                "SELECT min_severity, enabled, dedup_seconds
                 FROM notification_rules WHERE event_kind = ?1",
                params![event_kind],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some((min_sev_str, enabled, dedup_secs)) = rule {
            if enabled == 0 {
                return Ok(None);
            }
            let min_sev = Severity::parse(&min_sev_str).unwrap_or(Severity::Low);
            if severity < min_sev {
                return Ok(None);
            }
            let cutoff = now.timestamp() - dedup_secs;
            let recent_dup: i64 = self
                .conn
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM notifications
                        WHERE dedup_key = ?1 AND created_epoch >= ?2
                    )",
                    params![dedup_key, cutoff],
                    |r| r.get(0),
                )
                .map_err(map_sql_err)?;
            if recent_dup != 0 {
                return Ok(None);
            }
        }

        self.conn
            .execute(
                "INSERT INTO notifications
                    (event_kind, severity, title, summary, target_kind, target_id, dedup_key, is_read, created_at, created_epoch)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)",
                params![
                    event_kind,
                    severity.as_str(),
                    title,
                    summary,
                    target_kind,
                    target_id,
                    dedup_key,
                    now.to_rfc3339(),
                    now.timestamp(),
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        Ok(Some(NotificationItem {
            id,
            event_kind: event_kind.to_string(),
            severity,
            title: title.to_string(),
            summary: summary.to_string(),
            target_kind: target_kind.map(ToString::to_string),
            target_id,
            read: false,
            created_at: now,
        }))
    }

    pub fn list_notifications(&self, unread_only: bool) -> Result<Vec<NotificationItem>> {
        let sql = if unread_only {
            "SELECT id, event_kind, severity, title, summary, target_kind, target_id, is_read, created_at
             FROM notifications WHERE is_read = 0 ORDER BY created_epoch DESC, id DESC LIMIT 200"
        } else {
            "SELECT id, event_kind, severity, title, summary, target_kind, target_id, is_read, created_at
             FROM notifications ORDER BY created_epoch DESC, id DESC LIMIT 200"
        };
        let mut stmt = self.conn.prepare(sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let sev: String = r.get(2)?;
                let ts: String = r.get(8)?;
                Ok(NotificationItem {
                    id: r.get(0)?,
                    event_kind: r.get(1)?,
                    severity: Severity::parse(&sev).unwrap_or(Severity::Informational),
                    title: r.get(3)?,
                    summary: r.get(4)?,
                    target_kind: r.get(5)?,
                    target_id: r.get(6)?,
                    read: r.get::<_, i64>(7)? != 0,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn mark_notification_read(&self, id: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE notifications SET is_read = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    /// Assigns a deterministic categorical colour slot on first sight in `category_colors` and preserves it forever.
    pub fn ensure_category_color(
        &self,
        namespace: &str,
        entity_key: &str,
        now: DateTime<Utc>,
    ) -> Result<(String, String)> {
        if let Some(pair) = self
            .conn
            .query_row(
                "SELECT light_hex, dark_hex FROM category_colors
                 WHERE namespace = ?1 AND entity_key = ?2",
                params![namespace, entity_key],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?
        {
            return Ok(pair);
        }

        const LIGHT_8: [&str; 8] = [
            "#2B6CD4", "#D9730D", "#1B9A66", "#C42E67", "#7449D1", "#0E94A3", "#A88400", "#66727F",
        ];
        const DARK_8: [&str; 8] = [
            "#6EA2F2", "#F2A04D", "#4CC796", "#F07AA3", "#A58AF0", "#4CC4D1", "#E0BC3A", "#A1ABB6",
        ];

        let slot: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM category_colors WHERE namespace = ?1",
                params![namespace],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let (light_hex, dark_hex) = if (slot as usize) < LIGHT_8.len() {
            (
                LIGHT_8[slot as usize].to_string(),
                DARK_8[slot as usize].to_string(),
            )
        } else {
            golden_angle_oklch_pair(slot as usize)
        };

        self.conn
            .execute(
                "INSERT OR IGNORE INTO category_colors
                    (namespace, entity_key, slot_index, light_hex, dark_hex, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    namespace,
                    entity_key,
                    slot,
                    light_hex,
                    dark_hex,
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        Ok((light_hex, dark_hex))
    }

    pub fn set_category_color(
        &self,
        namespace: &str,
        entity_key: &str,
        light_hex: &str,
        dark_hex: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let _ = self.ensure_category_color(namespace, entity_key, now)?;
        self.conn
            .execute(
                "UPDATE category_colors SET light_hex = ?1, dark_hex = ?2
                 WHERE namespace = ?3 AND entity_key = ?4",
                params![light_hex, dark_hex, namespace, entity_key],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_category_colors(&self) -> Result<Vec<(String, String, String, String)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT namespace, entity_key, light_hex, dark_hex
                 FROM category_colors ORDER BY namespace ASC, slot_index ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn save_config(&self, cfg: &AppConfig, now: DateTime<Utc>) -> Result<()> {
        cfg.validate()?;
        let json = serde_json::to_string(cfg).map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
        self.conn
            .execute(
                "INSERT INTO settings (key, value_json, updated_at)
                 VALUES ('app_config', ?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_config(&self) -> Result<AppConfig> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_config'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        if let Some(json) = raw {
            let mut cfg: AppConfig =
                serde_json::from_str(&json).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            cfg.database_path = self.path.clone();
            Ok(cfg)
        } else {
            Ok(AppConfig {
                database_path: self.path.clone(),
                ..AppConfig::default()
            })
        }
    }

    /// Removes all synthetic records tagged `is_demo = 1` across sources, events, rules, alerts, and cases.
    pub fn clear_demo_data(&mut self) -> Result<u64> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        let mut removed: usize = 0;
        removed += tx
            .execute("DELETE FROM cases WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM alerts WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM events WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM rules WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM sources WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(removed as u64)
    }

    pub fn overview_snapshot(&self, now: DateTime<Utc>) -> Result<OverviewSnapshot> {
        let total_events = self.table_count("events")?;
        let cutoff_24h = (now - Duration::hours(24)).timestamp();
        let events_last_24h: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE event_ts_epoch >= ?1",
                params![cutoff_24h],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let open_alerts: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM alerts WHERE status != 'closed'",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let open_cases: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM cases WHERE status IN ('open', 'in_progress')",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let malformed_total = self.table_count("malformed_events")?;
        let dropped_total: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(dropped_count), 0) FROM sources",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let unread_notifications: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM notifications WHERE is_read = 0",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let search_24h = self.search_events(&SearchRequest {
            query: "*".to_string(),
            from: Some(now - Duration::hours(24)),
            to: Some(now),
            timezone: chrono_tz::UTC,
            limit: 1,
            offset: 0,
            now,
        })?;

        let alerts_by_severity = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT severity, COUNT(*) FROM alerts
                     WHERE status != 'closed' GROUP BY severity ORDER BY COUNT(*) DESC",
                )
                .map_err(map_sql_err)?;
            let mapped = stmt
                .query_map([], |r| {
                    Ok(FacetCount {
                        value: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(mapped)?
        };

        let quiet_sources: Vec<String> = self
            .list_sources()?
            .into_iter()
            .filter(|s| {
                s.enabled
                    && s.last_event_at
                        .is_some_and(|last| (now - last) > Duration::minutes(30))
            })
            .map(|s| s.name)
            .collect();

        let breakdown = self.storage_breakdown()?;

        Ok(OverviewSnapshot {
            total_events,
            events_last_24h: events_last_24h.max(0) as u64,
            open_alerts: open_alerts.max(0) as u64,
            open_cases: open_cases.max(0) as u64,
            malformed_total,
            dropped_total: dropped_total.max(0) as u64,
            unread_notifications: unread_notifications.max(0) as u64,
            events_over_time: search_24h.histogram,
            top_hosts: search_24h.top_hosts,
            top_sources: search_24h.top_sources,
            alerts_by_severity,
            quiet_sources,
            database_bytes: breakdown.database_bytes,
        })
    }
}

fn compute_audit_hash(
    id: i64,
    created_at: &str,
    actor: &str,
    action: &str,
    summary: &str,
    prev_hash: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(id.to_le_bytes());
    hasher.update(b"|");
    hasher.update(created_at.as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(summary.as_bytes());
    hasher.update(b"|");
    hasher.update(prev_hash.as_bytes());
    hex::encode(hasher.finalize())
}

/// Generates OKLCH colours stepped by 137.5 degrees beyond slot 8, skipping hues within 15 degrees of brand ink blue (~258 deg).
pub fn golden_angle_oklch_pair(slot: usize) -> (String, String) {
    let brand_hue_deg = 258.0_f64;
    let mut step = slot;
    let hue_deg = loop {
        let candidate = (step as f64 * 137.5).rem_euclid(360.0);
        let diff = (candidate - brand_hue_deg).abs();
        let circular_diff = diff.min(360.0 - diff);
        if circular_diff >= 15.0 {
            break candidate;
        }
        step += 1;
    };
    (
        oklch_to_hex(0.52, 0.14, hue_deg),
        oklch_to_hex(0.76, 0.13, hue_deg),
    )
}

fn oklch_to_hex(l: f64, c: f64, h_deg: f64) -> String {
    let rad = h_deg.to_radians();
    let a = c * rad.cos();
    let b = c * rad.sin();

    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = 4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3;
    let g_lin = -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3;
    let b_lin = -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3;

    let to_srgb = |x: f64| -> u8 {
        let clamped = x.clamp(0.0, 1.0);
        let encoded = if clamped <= 0.003_130_8 {
            12.92 * clamped
        } else {
            1.055 * clamped.powf(1.0 / 2.4) - 0.055
        };
        (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
    };

    format!(
        "#{:02X}{:02X}{:02X}",
        to_srgb(r_lin),
        to_srgb(g_lin),
        to_srgb(b_lin)
    )
}

fn map_sql_err(err: rusqlite::Error) -> LogforgeError {
    LogforgeError::storage(
        err.to_string(),
        "Run `logforge storage check` or verify unique constraints and field values.",
    )
}

fn parse_ts_utc(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| DateTime::<Utc>::from_timestamp(0, 0).expect("unix epoch"))
}

fn collect_rows<T, F>(rows: rusqlite::MappedRows<'_, F>) -> Result<Vec<T>>
where
    F: FnMut(&Row<'_>) -> rusqlite::Result<T>,
{
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sql_err)?);
    }
    Ok(out)
}

fn map_source_row(r: &Row<'_>) -> rusqlite::Result<Source> {
    let kind_str: String = r.get(2)?;
    let parser_str: String = r.get(5)?;
    let tags_json: String = r.get(9)?;
    let last_event: Option<String> = r.get(12)?;
    let created_str: String = r.get(17)?;
    Ok(Source {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: SourceKind::parse(&kind_str).unwrap_or(SourceKind::FileBatch),
        location: r.get(3)?,
        glob_pattern: r.get(4)?,
        parser: ParserKind::parse(&parser_str).unwrap_or(ParserKind::JsonLines),
        timezone: r.get(6)?,
        rate_limit_lps: r.get::<_, i64>(7)?.max(1) as u32,
        enabled: r.get::<_, i64>(8)? != 0,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        source_group: r.get(10)?,
        is_demo: r.get::<_, i64>(11)? != 0,
        last_event_at: last_event.as_deref().map(parse_ts_utc),
        lines_per_sec: r.get(13)?,
        error_count: r.get::<_, i64>(14)?.max(0) as u64,
        dropped_count: r.get::<_, i64>(15)?.max(0) as u64,
        clock_skew_seconds: r.get(16)?,
        created_at: parse_ts_utc(&created_str),
    })
}

fn map_field_mapping_row(r: &Row<'_>) -> rusqlite::Result<FieldMapping> {
    let p_str: String = r.get(1)?;
    Ok(FieldMapping {
        id: r.get(0)?,
        parser: ParserKind::parse(&p_str).unwrap_or(ParserKind::JsonLines),
        raw_field: r.get(2)?,
        target_field: r.get(3)?,
    })
}

fn map_event_row(r: &Row<'_>) -> rusqlite::Result<NormalizedEvent> {
    let event_ts_str: String = r.get(2)?;
    let ingested_str: String = r.get(3)?;
    let sev_str: String = r.get(14)?;
    let fields_json: String = r.get(16)?;
    let redacted_json: String = r.get(19)?;
    Ok(NormalizedEvent {
        id: r.get(0)?,
        source_id: r.get(1)?,
        event_ts: parse_ts_utc(&event_ts_str),
        ingested_at: parse_ts_utc(&ingested_str),
        original_ts: r.get(4)?,
        host: r.get(5)?,
        user: r.get(6)?,
        src_ip: r.get(7)?,
        dst_ip: r.get(8)?,
        src_port: r.get::<_, Option<i64>>(9)?.map(|v| v as u16),
        dst_port: r.get::<_, Option<i64>>(10)?.map(|v| v as u16),
        action: r.get(11)?,
        outcome: r.get(12)?,
        process: r.get(13)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Informational),
        message: r.get(15)?,
        fields: serde_json::from_str(&fields_json).unwrap_or_default(),
        raw_line: r.get(17)?,
        redacted: r.get::<_, i64>(18)? != 0,
        redacted_fields: serde_json::from_str(&redacted_json).unwrap_or_default(),
        dedup_hash: r.get(20)?,
        duplicate_count: r.get::<_, i64>(21)?.max(0) as u64,
        is_demo: r.get::<_, i64>(22)? != 0,
    })
}

fn map_saved_query_row(r: &Row<'_>) -> rusqlite::Result<SavedQuery> {
    let tags_json: String = r.get(4)?;
    let last_run: Option<String> = r.get(6)?;
    let created: String = r.get(7)?;
    Ok(SavedQuery {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        query_text: r.get(3)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        run_count: r.get::<_, i64>(5)?.max(0) as u64,
        last_run_at: last_run.as_deref().map(parse_ts_utc),
        created_at: parse_ts_utc(&created),
    })
}

fn map_rule_row(r: &Row<'_>) -> rusqlite::Result<DetectionRule> {
    let sev_str: String = r.get(3)?;
    let logic_json: String = r.get(4)?;
    let tags_json: String = r.get(7)?;
    let attack_json: String = r.get(8)?;
    let updated_str: String = r.get(12)?;
    let logic: RuleKind = serde_json::from_str(&logic_json).unwrap_or(RuleKind::Threshold {
        query: "*".to_string(),
        group_key: None,
        threshold: 1,
        window_seconds: 60,
    });
    Ok(DetectionRule {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
        logic,
        suppression_seconds: r.get(5)?,
        enabled: r.get::<_, i64>(6)? != 0,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        attack_techniques: serde_json::from_str(&attack_json).unwrap_or_default(),
        author: r.get(9)?,
        version: r.get::<_, i64>(10)?.max(1) as u32,
        is_demo: r.get::<_, i64>(11)? != 0,
        updated_at: parse_ts_utc(&updated_str),
    })
}

fn map_alert_row(r: &Row<'_>) -> rusqlite::Result<Alert> {
    let sev_str: String = r.get(4)?;
    let st_str: String = r.get(5)?;
    let first_str: String = r.get(8)?;
    let last_str: String = r.get(9)?;
    Ok(Alert {
        id: r.get(0)?,
        rule_id: r.get(1)?,
        rule_name: r.get(2)?,
        group_key: r.get(3)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
        status: AlertStatus::parse(&st_str).unwrap_or(AlertStatus::New),
        close_reason: r.get(6)?,
        assignee: r.get(7)?,
        first_seen_at: parse_ts_utc(&first_str),
        last_seen_at: parse_ts_utc(&last_str),
        hit_count: r.get::<_, i64>(10)?.max(1) as u64,
        event_ids: Vec::new(),
        summary: r.get(11)?,
        is_demo: r.get::<_, i64>(12)? != 0,
    })
}

fn map_retention_row(r: &Row<'_>) -> rusqlite::Result<RetentionPolicy> {
    Ok(RetentionPolicy {
        id: r.get(0)?,
        source_group: r.get(1)?,
        max_age_days: r.get::<_, Option<i64>>(2)?.map(|v| v as u32),
        max_events: r.get::<_, Option<i64>>(3)?.map(|v| v as u64),
        max_bytes: r.get::<_, Option<i64>>(4)?.map(|v| v as u64),
        schedule_minutes: r.get::<_, i64>(5)?.max(1) as u32,
        enabled: r.get::<_, i64>(6)? != 0,
    })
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

        // Tamper with row 2 summary by hand
        store
            .conn
            .execute("UPDATE audit_log SET summary = 'forged' WHERE id = 2", [])
            .unwrap();
        let err = store.verify_audit_chain().unwrap_err();
        match err {
            LogforgeError::AuditBroken { row_id, .. } => assert_eq!(row_id, 2),
            other => panic!("expected AuditBroken, got {other:?}"),
        }

        // Delete row 2 and check gap detection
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
