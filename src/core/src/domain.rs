//! Core SIEM domain records shared across storage, detection, search, and UI layers.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Five-level severity scale with fixed semantics across rules, events, alerts, and cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Informational,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Informational => "informational",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Informational => "Informational",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }

    pub fn icon_glyph(self) -> &'static str {
        match self {
            Self::Critical => "[!]",
            Self::High => "[▲]",
            Self::Medium => "[◆]",
            Self::Low => "[●]",
            Self::Informational => "[i]",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "informational" | "info" | "debug" | "notice" => Some(Self::Informational),
            "low" | "minor" => Some(Self::Low),
            "medium" | "warn" | "warning" => Some(Self::Medium),
            "high" | "err" | "error" | "alert" => Some(Self::High),
            "critical" | "crit" | "emerg" | "panic" | "fatal" => Some(Self::Critical),
            _ => None,
        }
    }
}

/// Supported built-in parser formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParserKind {
    Rfc3164,
    Rfc5424,
    JsonLines,
    Cef,
    Leef,
    WebCombined,
    KeyValue,
}

impl ParserKind {
    pub const ALL: [Self; 7] = [
        Self::Rfc3164,
        Self::Rfc5424,
        Self::JsonLines,
        Self::Cef,
        Self::Leef,
        Self::WebCombined,
        Self::KeyValue,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rfc3164 => "rfc3164",
            Self::Rfc5424 => "rfc5424",
            Self::JsonLines => "json_lines",
            Self::Cef => "cef",
            Self::Leef => "leef",
            Self::WebCombined => "web_combined",
            Self::KeyValue => "key_value",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "rfc3164" | "syslog3164" | "bsd_syslog" => Some(Self::Rfc3164),
            "rfc5424" | "syslog5424" | "syslog" => Some(Self::Rfc5424),
            "json" | "jsonl" | "json_lines" => Some(Self::JsonLines),
            "cef" => Some(Self::Cef),
            "leef" => Some(Self::Leef),
            "web" | "nginx" | "apache" | "web_combined" => Some(Self::WebCombined),
            "kv" | "key_value" | "key=value" => Some(Self::KeyValue),
            _ => None,
        }
    }
}

/// Ingestion source transport kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    FileBatch,
    FileTail,
    DirectoryWatch,
    TcpSyslog,
    UdpSyslog,
    HttpJsonLines,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FileBatch => "file_batch",
            Self::FileTail => "file_tail",
            Self::DirectoryWatch => "directory_watch",
            Self::TcpSyslog => "tcp_syslog",
            Self::UdpSyslog => "udp_syslog",
            Self::HttpJsonLines => "http_jsonl",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "file" | "file_batch" | "batch" => Some(Self::FileBatch),
            "tail" | "file_tail" => Some(Self::FileTail),
            "dir" | "directory_watch" | "watch" => Some(Self::DirectoryWatch),
            "tcp" | "tcp_syslog" => Some(Self::TcpSyslog),
            "udp" | "udp_syslog" => Some(Self::UdpSyslog),
            "http" | "http_jsonl" => Some(Self::HttpJsonLines),
            _ => None,
        }
    }
}

/// Configured log source and its health state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: i64,
    pub name: String,
    pub kind: SourceKind,
    pub location: String,
    pub glob_pattern: Option<String>,
    pub parser: ParserKind,
    pub timezone: String,
    pub rate_limit_lps: u32,
    pub enabled: bool,
    pub tags: Vec<String>,
    pub source_group: String,
    pub is_demo: bool,
    pub last_event_at: Option<DateTime<Utc>>,
    pub lines_per_sec: f64,
    pub error_count: u64,
    pub dropped_count: u64,
    pub clock_skew_seconds: i64,
    pub created_at: DateTime<Utc>,
}

/// Normalized event stored in `events` and indexed in `events_fts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedEvent {
    pub id: i64,
    pub source_id: i64,
    pub event_ts: DateTime<Utc>,
    pub ingested_at: DateTime<Utc>,
    pub original_ts: String,
    pub host: Option<String>,
    pub user: Option<String>,
    pub src_ip: Option<String>,
    pub dst_ip: Option<String>,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub action: Option<String>,
    pub outcome: Option<String>,
    pub process: Option<String>,
    pub severity: Severity,
    pub message: String,
    pub fields: BTreeMap<String, Value>,
    pub raw_line: String,
    pub redacted: bool,
    pub redacted_fields: Vec<String>,
    pub dedup_hash: String,
    pub duplicate_count: u64,
    pub is_demo: bool,
}

/// Candidate event produced by parsing and normalization prior to database insertion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedEventDraft {
    pub event_ts: DateTime<Utc>,
    pub original_ts: String,
    pub clock_skew_seconds: i64,
    pub host: Option<String>,
    pub user: Option<String>,
    pub src_ip: Option<String>,
    pub dst_ip: Option<String>,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub action: Option<String>,
    pub outcome: Option<String>,
    pub process: Option<String>,
    pub severity: Severity,
    pub message: String,
    pub fields: BTreeMap<String, Value>,
    pub raw_line: String,
    pub redacted: bool,
    pub redacted_fields: Vec<String>,
}

/// Malformed input record stored when parsing fails.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MalformedEvent {
    pub id: i64,
    pub source_id: i64,
    pub observed_at: DateTime<Utc>,
    pub reason: String,
    pub raw_line: String,
}

/// Custom field mapping from raw parser attribute to normalized schema attribute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldMapping {
    pub id: i64,
    pub parser: ParserKind,
    pub raw_field: String,
    pub target_field: String,
}

/// Saved search query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedQuery {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub query_text: String,
    pub tags: Vec<String>,
    pub run_count: u64,
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Supported detection rule algorithms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleKind {
    Threshold {
        query: String,
        group_key: Option<String>,
        threshold: u32,
        window_seconds: i64,
    },
    Sequence {
        steps: Vec<String>,
        group_key: String,
        window_seconds: i64,
    },
    RateChange {
        query: String,
        group_key: Option<String>,
        factor: f64,
        short_window_seconds: i64,
        baseline_window_seconds: i64,
        min_events: u32,
    },
    FirstSeen {
        query: String,
        value_field: String,
        scope_field: Option<String>,
    },
    Absence {
        query: String,
        group_key: String,
        max_silence_seconds: i64,
    },
    DistinctCount {
        query: String,
        group_key: String,
        distinct_field: String,
        threshold: u32,
        window_seconds: i64,
    },
}

impl RuleKind {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Threshold { .. } => "threshold",
            Self::Sequence { .. } => "sequence",
            Self::RateChange { .. } => "rate_change",
            Self::FirstSeen { .. } => "first_seen",
            Self::Absence { .. } => "absence",
            Self::DistinctCount { .. } => "distinct_count",
        }
    }
}

/// Detection rule definition with metadata and ATT&CK mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionRule {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub severity: Severity,
    pub logic: RuleKind,
    pub suppression_seconds: i64,
    pub enabled: bool,
    pub tags: Vec<String>,
    pub attack_techniques: Vec<String>,
    pub author: String,
    pub version: u32,
    pub is_demo: bool,
    pub updated_at: DateTime<Utc>,
}

/// Suppression allowlist entry with reason and expiry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suppression {
    pub id: i64,
    pub rule_id: Option<i64>,
    pub match_key: String,
    pub reason: String,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// Lifecycle states of an alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertStatus {
    New,
    Acknowledged,
    LinkedToCase,
    Closed,
}

impl AlertStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Acknowledged => "acknowledged",
            Self::LinkedToCase => "linked_to_case",
            Self::Closed => "closed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "new" => Some(Self::New),
            "ack" | "acknowledged" => Some(Self::Acknowledged),
            "linked" | "linked_to_case" => Some(Self::LinkedToCase),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Raised detection alert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    pub id: i64,
    pub rule_id: i64,
    pub rule_name: String,
    pub group_key: String,
    pub severity: Severity,
    pub status: AlertStatus,
    pub close_reason: Option<String>,
    pub assignee: Option<String>,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub hit_count: u64,
    pub event_ids: Vec<i64>,
    pub summary: String,
    pub is_demo: bool,
}

/// Analyst note attached to an alert or case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub author: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

/// Investigation case lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseStatus {
    Open,
    InProgress,
    Resolved,
    Closed,
}

impl CaseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::InProgress => "in_progress",
            Self::Resolved => "resolved",
            Self::Closed => "closed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "open" => Some(Self::Open),
            "in_progress" | "active" => Some(Self::InProgress),
            "resolved" => Some(Self::Resolved),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Checklist item inside a case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseTask {
    pub id: i64,
    pub case_id: i64,
    pub title: String,
    pub completed: bool,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// Chronological entry in a case timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub timestamp: DateTime<Utc>,
    pub kind: String,
    pub reference_id: i64,
    pub summary: String,
}

/// Investigation case record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseRecord {
    pub id: i64,
    pub title: String,
    pub severity: Severity,
    pub status: CaseStatus,
    pub owner: Option<String>,
    pub tags: Vec<String>,
    pub alert_ids: Vec<i64>,
    pub event_ids: Vec<i64>,
    pub notes: Vec<Note>,
    pub tasks: Vec<CaseTask>,
    pub timeline: Vec<TimelineEntry>,
    pub is_demo: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Local enrichment asset inventory row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub id: i64,
    pub host: String,
    pub ip_or_cidr: Option<String>,
    pub owner: String,
    pub role: String,
    pub criticality: Severity,
    pub tags: Vec<String>,
}

/// Watchlist or allow/deny list entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchlistEntry {
    pub id: i64,
    pub list_kind: String,
    pub indicator: String,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

/// Retention policy per source group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionPolicy {
    pub id: i64,
    pub source_group: String,
    pub max_age_days: Option<u32>,
    pub max_events: Option<u64>,
    pub max_bytes: Option<u64>,
    pub schedule_minutes: u32,
    pub enabled: bool,
}

/// Result of a retention dry-run or execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionReport {
    pub dry_run: bool,
    pub event_ids: Vec<i64>,
    pub estimated_bytes_freed: u64,
    pub deleted_count: usize,
}

/// Custom dashboard panel definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardPanel {
    pub id: i64,
    pub dashboard_id: i64,
    pub title: String,
    pub panel_kind: String,
    pub saved_query_id: Option<i64>,
    pub query_override: Option<String>,
    pub position: u32,
    pub width_cols: u8,
}

/// Saved custom dashboard layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dashboard {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub panels: Vec<DashboardPanel>,
    pub updated_at: DateTime<Utc>,
}

/// In-app and desktop notification item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: i64,
    pub event_kind: String,
    pub severity: Severity,
    pub title: String,
    pub summary: String,
    pub target_kind: Option<String>,
    pub target_id: Option<i64>,
    pub read: bool,
    pub created_at: DateTime<Utc>,
}

/// Hash-chained audit log record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: i64,
    pub created_at: DateTime<Utc>,
    pub actor: String,
    pub action: String,
    pub summary: String,
    pub prev_hash: String,
    pub row_hash: String,
}
