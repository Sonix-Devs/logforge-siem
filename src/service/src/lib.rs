pub mod demo;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use logforge_core::*;
use logforge_detect::{
    compute_attack_coverage, dry_run_rule, starter_rule_pack, CorrelationEngine, FiredDetection,
    RulePack, RulePackDiff,
};
use logforge_ingest::{
    bounded_intake_queue, expand_directory_glob, read_file_from_offset, IntakeReceiver,
    IntakeSender, RawIntakeItem,
};
use logforge_notify::{
    install_notifier_at, is_within_quiet_hours, notifier_status_at, sanitize_notification_text,
    uninstall_notifier_at, user_autostart_path, NotifierStatus,
};
use logforge_parse::{
    compute_dedup_hash, detect_format, parse_and_normalize, FormatGuess, LocalEnricher,
    ParseContext, RedactPattern, Redactor,
};
use logforge_report::{
    export_alerts_csv, export_dashboard_json, export_events, render_case_report, ExportFormat,
};
use logforge_store::{
    OverviewSnapshot, SearchRequest, SearchResponse, SqliteStore, StorageBreakdown,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

mod admin;
mod detections;
mod intake;

use intake::{handle_fired_detection, reload_engine};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestSummary {
    pub lines_read: u64,
    pub inserted_events: u64,
    pub duplicate_events: u64,
    pub malformed_events: u64,
    pub dropped_events: u64,
    pub alerts_raised: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub database_path: PathBuf,
    pub integrity_status: String,
    pub audit_verified_rows: u64,
    pub audit_healthy: bool,
    pub enabled_sources: usize,
    pub enabled_rules: usize,
    pub network_listeners_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsBundle {
    pub config: AppConfig,
    pub redaction_patterns: Vec<RedactPattern>,
    pub retention_policies: Vec<RetentionPolicy>,
    pub category_colors: Vec<(String, String, String, String)>,
}

#[derive(Clone)]
pub struct LogforgeService {
    inner: Arc<Mutex<ServiceState>>,
    clock: Arc<dyn Clock>,
}

struct ServiceState {
    store: SqliteStore,
    config: AppConfig,
    redactor: Redactor,
    redaction_patterns: Vec<RedactPattern>,
    engine: CorrelationEngine,
    intake_tx: IntakeSender,
    intake_rx: IntakeReceiver,
}

impl LogforgeService {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_clock(db_path, Arc::new(SystemClock))
    }

    pub fn open_with_clock(db_path: impl AsRef<Path>, clock: Arc<dyn Clock>) -> Result<Self> {
        let store = SqliteStore::open(db_path)?;
        Self::from_store(store, clock)
    }

    pub fn in_memory_with_clock(clock: Arc<dyn Clock>) -> Result<Self> {
        let store = SqliteStore::open_in_memory()?;
        Self::from_store(store, clock)
    }

    fn from_store(store: SqliteStore, clock: Arc<dyn Clock>) -> Result<Self> {
        let config = store.load_config()?;
        let redaction_patterns = Redactor::default_patterns();
        let redactor = Redactor::with_patterns(&redaction_patterns)?;

        let now = clock.now();
        if store.list_rules()?.is_empty() {
            for rule in starter_rule_pack(now).rules {
                let _ = store.upsert_rule(&rule, now)?;
            }
        }

        let rules = store.list_rules()?;
        let rule_states = store.load_all_rule_states()?;
        let mut engine = CorrelationEngine::new();
        engine.load_rules(&rules, &rule_states)?;

        let (intake_tx, intake_rx) =
            bounded_intake_queue(config.queue_capacity, config.drop_policy);

        Ok(Self {
            inner: Arc::new(Mutex::new(ServiceState {
                store,
                config,
                redactor,
                redaction_patterns,
                engine,
                intake_tx,
                intake_rx,
            })),
            clock,
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, ServiceState>> {
        self.inner.lock().map_err(|_| {
            LogforgeError::storage(
                "service state mutex poisoned",
                "Restart the LogForge-SIEM process.",
            )
        })
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }
}

pub use logforge_store::{
    FacetCount as ServiceFacetCount, HistogramBucket as ServiceHistogramBucket,
    OverviewSnapshot as ServiceOverview, SearchResponse as ServiceSearchResponse,
    StorageBreakdown as ServiceStorageBreakdown,
};
