//! Unified application service layer called by CLI, Terminal UI, and Desktop GUI.
//! No SQL lives outside `logforge-store`; all mutations record hash-chained audit entries.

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

/// Summary returned after file, directory, or queue ingestion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestSummary {
    pub lines_read: u64,
    pub inserted_events: u64,
    pub duplicate_events: u64,
    pub malformed_events: u64,
    pub dropped_events: u64,
    pub alerts_raised: u64,
}

/// Diagnostic health report produced by `logforge doctor` and the About -> Diagnostics screen.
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

/// Complete portable settings bundle for `config export` / `config import`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsBundle {
    pub config: AppConfig,
    pub redaction_patterns: Vec<RedactPattern>,
    pub retention_policies: Vec<RetentionPolicy>,
    pub category_colors: Vec<(String, String, String, String)>,
}

/// Thread-safe application service over a single SQLite writer lock, correlation engine, and bounded intake queue.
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
    /// Opens or initializes a database at `db_path` using the production system clock.
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_clock(db_path, Arc::new(SystemClock))
    }

    /// Opens or initializes a database with a custom deterministic [`Clock`].
    pub fn open_with_clock(db_path: impl AsRef<Path>, clock: Arc<dyn Clock>) -> Result<Self> {
        let store = SqliteStore::open(db_path)?;
        Self::from_store(store, clock)
    }

    /// Opens an isolated in-memory instance for tests.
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

    // -------------------------------------------------------------------------
    // Sources & Ingestion
    // -------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn add_source(
        &self,
        actor: &str,
        name: &str,
        kind: SourceKind,
        location: &str,
        glob_pattern: Option<&str>,
        parser: ParserKind,
        timezone: &str,
        rate_limit_lps: u32,
        tags: &[String],
        source_group: &str,
    ) -> Result<Source> {
        if timezone.parse::<Tz>().is_err() && !timezone.eq_ignore_ascii_case("UTC") {
            return Err(LogforgeError::validation(
                "source.timezone",
                format!("unknown timezone '{timezone}'"),
                "Provide a valid IANA zone name such as 'UTC' or 'Europe/Athens'.",
            ));
        }
        let now = self.now();
        let guard = self.lock()?;
        let enabled = !matches!(
            kind,
            SourceKind::TcpSyslog | SourceKind::UdpSyslog | SourceKind::HttpJsonLines
        );
        let src = guard.store.create_source(
            name,
            kind,
            location,
            glob_pattern,
            parser,
            timezone,
            rate_limit_lps,
            enabled,
            tags,
            source_group,
            false,
            now,
        )?;
        guard.store.append_audit(
            now,
            actor,
            "source.add",
            &format!("added source '{}' ({})", src.name, src.kind.as_str()),
        )?;
        Ok(src)
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        self.lock()?.store.list_sources()
    }

    pub fn get_source(&self, id: i64) -> Result<Source> {
        self.lock()?.store.get_source(id)
    }

    pub fn set_source_enabled(&self, actor: &str, id: i64, enabled: bool) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.set_source_enabled(id, enabled)?;
        guard.store.append_audit(
            now,
            actor,
            if enabled {
                "source.enable"
            } else {
                "source.disable"
            },
            &format!("source #{id} enabled={enabled}"),
        )?;
        Ok(())
    }

    pub fn remove_source(&self, actor: &str, id: i64) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.remove_source(id)?;
        guard.store.append_audit(
            now,
            actor,
            "source.remove",
            &format!("removed source #{id}"),
        )?;
        Ok(())
    }

    /// Tests a source or sample lines and returns format auto-detection plus preview parsed events.
    pub fn test_parser_lines(
        &self,
        parser: Option<ParserKind>,
        lines: &[&str],
    ) -> Result<(
        FormatGuess,
        Vec<std::result::Result<ParsedEventDraft, String>>,
    )> {
        let now = self.now();
        let guess = detect_format(lines);
        let chosen = parser.unwrap_or(guess.parser);
        let guard = self.lock()?;
        let ctx = build_parse_context(&guard, chrono_tz::UTC, None, now)?;
        let mut previews = Vec::with_capacity(lines.len());
        for line in lines {
            previews.push(parse_and_normalize(chosen, line, &ctx).map_err(|e| e.to_string()));
        }
        Ok((guess, previews))
    }

    /// Ingests an entire file in batches, optionally resuming from saved offset when `tail_resume = true`.
    pub fn ingest_file(
        &self,
        actor: &str,
        path: &Path,
        source_name: Option<&str>,
        parser_override: Option<ParserKind>,
        tail_resume: bool,
    ) -> Result<IngestSummary> {
        let now = self.now();
        let canon = path.to_string_lossy().to_string();

        let initial_read = read_file_from_offset(path, 0)?;
        let sample_refs: Vec<&str> = initial_read
            .lines
            .iter()
            .take(25)
            .map(String::as_str)
            .collect();
        let detected = detect_format(&sample_refs).parser;

        let source = {
            let guard = self.lock()?;
            let sname = source_name.map(ToString::to_string).unwrap_or_else(|| {
                format!(
                    "file:{}",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("input")
                )
            });
            if let Some(existing) = guard.store.get_source_by_name(&sname)? {
                existing
            } else {
                let kind = if tail_resume {
                    SourceKind::FileTail
                } else {
                    SourceKind::FileBatch
                };
                guard.store.create_source(
                    &sname,
                    kind,
                    &canon,
                    None,
                    parser_override.unwrap_or(detected),
                    &guard.config.default_timezone.clone(),
                    guard.config.default_rate_limit_lps,
                    true,
                    &[],
                    "default",
                    false,
                    now,
                )?
            }
        };

        let saved_offset = if tail_resume {
            self.lock()?.store.get_source_offset(source.id, &canon)?
        } else {
            0
        };

        let tail_res = read_file_from_offset(path, saved_offset)?;
        let active_parser = parser_override.unwrap_or(source.parser);
        let summary = self.ingest_lines_internal(
            source.id,
            active_parser,
            &source.timezone,
            &tail_res.lines,
            tail_res.file_mtime,
            false,
        )?;

        {
            let guard = self.lock()?;
            if tail_resume {
                guard.store.save_source_offset(
                    source.id,
                    &canon,
                    &canon,
                    tail_res.new_offset,
                    now,
                )?;
            }
            guard.store.append_audit(
                now,
                actor,
                "ingest.file",
                &format!(
                    "ingested '{}' (inserted={}, dup={}, malformed={})",
                    path.display(),
                    summary.inserted_events,
                    summary.duplicate_events,
                    summary.malformed_events
                ),
            )?;
        }
        Ok(summary)
    }

    /// Ingests all files matching `glob_pattern` inside `dir`.
    pub fn ingest_directory(
        &self,
        actor: &str,
        dir: &Path,
        glob_pattern: &str,
        parser_override: Option<ParserKind>,
    ) -> Result<IngestSummary> {
        let files = expand_directory_glob(dir, glob_pattern)?;
        let mut total = IngestSummary::default();
        for f in files {
            let sub = self.ingest_file(actor, &f, None, parser_override, true)?;
            total.lines_read += sub.lines_read;
            total.inserted_events += sub.inserted_events;
            total.duplicate_events += sub.duplicate_events;
            total.malformed_events += sub.malformed_events;
            total.dropped_events += sub.dropped_events;
            total.alerts_raised += sub.alerts_raised;
        }
        Ok(total)
    }

    /// Returns a clone of the bounded queue sender for concurrent reader / listener threads and tests.
    pub fn intake_sender(&self) -> Result<IntakeSender> {
        Ok(self.lock()?.intake_tx.clone())
    }

    /// Drains queued items from the bounded intake queue, persisting events, drop counts, and detections.
    pub fn drain_intake_queue(&self) -> Result<IngestSummary> {
        let now = self.now();
        let (items, drops) = {
            let guard = self.lock()?;
            let mut batch = Vec::new();
            while let Some(item) = guard.intake_rx.try_recv() {
                batch.push(item);
            }
            let drops = guard.intake_tx.drain_dropped_counts();
            (batch, drops)
        };

        let mut total = IngestSummary::default();
        {
            let guard = self.lock()?;
            for (src_id, count) in drops {
                guard.store.record_source_drops(src_id, count, now)?;
                total.dropped_events += count;
                if count > 0
                    && !is_within_quiet_hours(
                        now,
                        guard.config.quiet_hours_start,
                        guard.config.quiet_hours_end,
                    )
                {
                    let (title, summary) = sanitize_notification_text(
                        "ingest_drop",
                        Severity::High,
                        &format!("source #{src_id} dropped {count} lines"),
                        Some(src_id),
                    );
                    let _ = guard.store.push_notification(
                        "ingest_drop",
                        Severity::High,
                        &title,
                        &summary,
                        Some("source"),
                        Some(src_id),
                        &format!("drop:{src_id}"),
                        now,
                    )?;
                }
            }
        }

        let mut by_source: std::collections::BTreeMap<i64, Vec<RawIntakeItem>> =
            std::collections::BTreeMap::new();
        for item in items {
            by_source.entry(item.source_id).or_default().push(item);
        }

        for (src_id, group) in by_source {
            let src = self.get_source(src_id)?;
            let mtime = group.first().and_then(|g| g.file_mtime);
            let lines: Vec<String> = group.into_iter().map(|g| g.line).collect();
            let sub = self.ingest_lines_internal(
                src.id,
                src.parser,
                &src.timezone,
                &lines,
                mtime,
                src.is_demo,
            )?;
            total.lines_read += sub.lines_read;
            total.inserted_events += sub.inserted_events;
            total.duplicate_events += sub.duplicate_events;
            total.malformed_events += sub.malformed_events;
            total.alerts_raised += sub.alerts_raised;
        }

        Ok(total)
    }

    fn ingest_lines_internal(
        &self,
        source_id: i64,
        parser: ParserKind,
        tz_name: &str,
        lines: &[String],
        file_mtime: Option<DateTime<Utc>>,
        is_demo: bool,
    ) -> Result<IngestSummary> {
        let start = Instant::now();
        let now = self.now();
        let tz: Tz = tz_name.parse().unwrap_or(chrono_tz::UTC);

        let mut guard = self.lock()?;
        let ctx = build_parse_context(&guard, tz, file_mtime, now)?;
        let bucket_secs = guard.config.dedup_bucket_seconds;
        let raw_limit = guard.config.raw_line_limit_bytes;

        let mut parsed_batch = Vec::with_capacity(lines.len());
        let mut malformed_batch = Vec::new();

        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            match parse_and_normalize(parser, line, &ctx) {
                Ok(draft) => {
                    let hash = compute_dedup_hash(source_id, &draft, bucket_secs);
                    parsed_batch.push((draft, hash));
                }
                Err(err) => {
                    let (scrubbed, _) = guard.redactor.scrub_text(line);
                    let truncated = logforge_parse::parsers::truncate_utf8(&scrubbed, raw_limit);
                    malformed_batch.push((err.to_string(), truncated));
                }
            }
        }

        let elapsed = start.elapsed().as_secs_f64();
        let lines_read = (parsed_batch.len() + malformed_batch.len()) as u64;
        let malformed_count = malformed_batch.len() as u64;

        let (inserted_count, dup_count, inserted_ids) = guard.store.insert_batch(
            source_id,
            &parsed_batch,
            &malformed_batch,
            is_demo,
            now,
            elapsed,
        )?;

        let mut alerts_raised = 0u64;
        for ev_id in inserted_ids {
            let ev = guard.store.get_event(ev_id)?;
            let hits = guard.engine.evaluate_event(&ev);
            for hit in hits {
                if handle_fired_detection(&mut guard, &hit, is_demo, now)? {
                    alerts_raised += 1;
                }
            }
        }

        for (rule_id, state_json) in guard.engine.export_states() {
            guard.store.save_rule_state(rule_id, &state_json, now)?;
        }

        Ok(IngestSummary {
            lines_read,
            inserted_events: inserted_count,
            duplicate_events: dup_count,
            malformed_events: malformed_count,
            dropped_events: 0,
            alerts_raised,
        })
    }

    // -------------------------------------------------------------------------
    // Search & Saved Queries
    // -------------------------------------------------------------------------

    pub fn search(
        &self,
        query: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tz_name: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<SearchResponse> {
        let now = self.now();
        let guard = self.lock()?;
        let tz: Tz = tz_name
            .unwrap_or(&guard.config.default_timezone)
            .parse()
            .unwrap_or(chrono_tz::UTC);
        guard.store.search_events(&SearchRequest {
            query: if query.trim().is_empty() {
                "*".to_string()
            } else {
                query.to_string()
            },
            from,
            to,
            timezone: tz,
            limit: limit.clamp(1, 10_000),
            offset,
            now,
        })
    }

    pub fn save_query(
        &self,
        actor: &str,
        name: &str,
        description: &str,
        query_text: &str,
        tags: &[String],
    ) -> Result<SavedQuery> {
        let now = self.now();
        let guard = self.lock()?;
        let sq = guard
            .store
            .save_query(name, description, query_text, tags, now)?;
        guard
            .store
            .append_audit(now, actor, "query.save", &format!("saved query '{name}'"))?;
        Ok(sq)
    }

    pub fn list_saved_queries(&self) -> Result<Vec<SavedQuery>> {
        self.lock()?.store.list_saved_queries()
    }

    pub fn run_saved_query(&self, name: &str, limit: usize) -> Result<SearchResponse> {
        let now = self.now();
        let sq = {
            let guard = self.lock()?;
            let q = guard.store.get_saved_query_by_name(name)?;
            guard.store.record_saved_query_run(q.id, now)?;
            q
        };
        self.search(&sq.query_text, None, None, None, limit, 0)
    }

    pub fn delete_saved_query(&self, actor: &str, name: &str) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.delete_saved_query(name)?;
        guard.store.append_audit(
            now,
            actor,
            "query.delete",
            &format!("deleted query '{name}'"),
        )?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Schema Field Mappings & Malformed Events
    // -------------------------------------------------------------------------

    pub fn list_field_mappings(&self, parser: Option<ParserKind>) -> Result<Vec<FieldMapping>> {
        self.lock()?.store.list_field_mappings(parser)
    }

    pub fn upsert_field_mapping(
        &self,
        actor: &str,
        parser: ParserKind,
        raw_field: &str,
        target_field: &str,
    ) -> Result<FieldMapping> {
        let now = self.now();
        let guard = self.lock()?;
        let fm = guard
            .store
            .upsert_field_mapping(parser, raw_field, target_field)?;
        guard.store.append_audit(
            now,
            actor,
            "schema.map_field",
            &format!("{}:{raw_field}->{target_field}", parser.as_str()),
        )?;
        Ok(fm)
    }

    pub fn list_malformed_events(&self, limit: usize) -> Result<Vec<MalformedEvent>> {
        self.lock()?.store.list_malformed(limit)
    }

    // -------------------------------------------------------------------------
    // Detection Rules, Tester, Packs, ATT&CK Coverage
    // -------------------------------------------------------------------------

    pub fn upsert_rule(&self, actor: &str, rule: &DetectionRule) -> Result<DetectionRule> {
        let now = self.now();
        let mut guard = self.lock()?;
        let saved = guard.store.upsert_rule(rule, now)?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "rule.upsert",
            &format!("saved rule '{}' v{}", saved.name, saved.version),
        )?;
        Ok(saved)
    }

    pub fn list_rules(&self) -> Result<Vec<DetectionRule>> {
        self.lock()?.store.list_rules()
    }

    pub fn get_rule(&self, id: i64) -> Result<DetectionRule> {
        self.lock()?.store.get_rule(id)
    }

    pub fn set_rule_enabled(&self, actor: &str, id: i64, enabled: bool) -> Result<()> {
        let now = self.now();
        let mut guard = self.lock()?;
        guard.store.set_rule_enabled(id, enabled, now)?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            if enabled {
                "rule.enable"
            } else {
                "rule.disable"
            },
            &format!("rule #{id} enabled={enabled}"),
        )?;
        Ok(())
    }

    pub fn list_rule_history(&self, id: i64) -> Result<Vec<(u32, DateTime<Utc>, String)>> {
        self.lock()?.store.list_rule_history(id)
    }

    pub fn test_rule_dry_run(&self, rule_id: i64, limit: usize) -> Result<Vec<FiredDetection>> {
        let now = self.now();
        let guard = self.lock()?;
        let rule = guard.store.get_rule(rule_id)?;
        let resp = guard.store.search_events(&SearchRequest {
            query: "*".to_string(),
            from: None,
            to: None,
            timezone: chrono_tz::UTC,
            limit: limit.clamp(1, 50_000),
            offset: 0,
            now,
        })?;
        dry_run_rule(&rule, &resp.events)
    }

    pub fn export_rule_pack(&self) -> Result<RulePack> {
        let rules = self.list_rules()?;
        Ok(RulePack {
            pack_name: "logforge-exported-rules".to_string(),
            version: "1.0.0".to_string(),
            rules,
        })
    }

    pub fn preview_rule_pack_import(&self, pack: &RulePack) -> Result<RulePackDiff> {
        pack.validate()?;
        let existing = self.list_rules()?;
        Ok(pack.diff_against(&existing))
    }

    pub fn import_rule_pack(&self, actor: &str, pack: &RulePack) -> Result<RulePackDiff> {
        pack.validate()?;
        let now = self.now();
        let mut guard = self.lock()?;
        let existing = guard.store.list_rules()?;
        let diff = pack.diff_against(&existing);
        for rule in &pack.rules {
            guard.store.upsert_rule(rule, now)?;
        }
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "rule.import_pack",
            &format!(
                "imported pack '{}' (added={}, modified={})",
                pack.pack_name,
                diff.added.len(),
                diff.modified.len()
            ),
        )?;
        Ok(diff)
    }

    pub fn attack_coverage(&self) -> Result<Vec<(String, Vec<String>)>> {
        let rules = self.list_rules()?;
        Ok(compute_attack_coverage(&rules))
    }

    pub fn evaluate_absence_rules(&self) -> Result<u64> {
        let now = self.now();
        let mut guard = self.lock()?;
        let hits = guard.engine.check_absences(now);
        let mut count = 0;
        for hit in hits {
            if handle_fired_detection(&mut guard, &hit, false, now)? {
                count += 1;
            }
        }
        for (rule_id, state_json) in guard.engine.export_states() {
            guard.store.save_rule_state(rule_id, &state_json, now)?;
        }
        Ok(count)
    }

    pub fn add_suppression(
        &self,
        actor: &str,
        rule_id: Option<i64>,
        match_key: &str,
        reason: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Suppression> {
        let now = self.now();
        let guard = self.lock()?;
        let sup = guard
            .store
            .add_suppression(rule_id, match_key, reason, expires_at, now)?;
        guard.store.append_audit(
            now,
            actor,
            "suppression.add",
            &format!(
                "suppressed key '{match_key}' until {}",
                expires_at.to_rfc3339()
            ),
        )?;
        Ok(sup)
    }

    // -------------------------------------------------------------------------
    // Alerts & Cases
    // -------------------------------------------------------------------------

    pub fn list_alerts(&self, status: Option<AlertStatus>) -> Result<Vec<Alert>> {
        self.lock()?.store.list_alerts(status)
    }

    pub fn get_alert(&self, id: i64) -> Result<(Alert, Vec<NormalizedEvent>, Vec<Note>)> {
        let guard = self.lock()?;
        let alert = guard.store.get_alert(id)?;
        let events = guard.store.get_events_by_ids(&alert.event_ids)?;
        let notes = guard.store.list_alert_notes(id)?;
        Ok((alert, events, notes))
    }

    pub fn acknowledge_alerts(&self, actor: &str, ids: &[i64]) -> Result<usize> {
        let now = self.now();
        let guard = self.lock()?;
        let n = guard
            .store
            .update_alert_status(ids, AlertStatus::Acknowledged, None)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.ack",
            &format!("acknowledged {n} alert(s)"),
        )?;
        Ok(n)
    }

    pub fn close_alerts(&self, actor: &str, ids: &[i64], reason: &str) -> Result<usize> {
        let now = self.now();
        let guard = self.lock()?;
        let n = guard
            .store
            .update_alert_status(ids, AlertStatus::Closed, Some(reason))?;
        guard.store.append_audit(
            now,
            actor,
            "alert.close",
            &format!("closed {n} alert(s): {reason}"),
        )?;
        Ok(n)
    }

    pub fn assign_alert(&self, actor: &str, id: i64, assignee: &str) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.assign_alert(id, assignee)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.assign",
            &format!("assigned alert #{id} to {assignee}"),
        )?;
        Ok(())
    }

    pub fn add_alert_note(&self, actor: &str, alert_id: i64, body: &str) -> Result<Note> {
        let now = self.now();
        let guard = self.lock()?;
        let note = guard.store.add_alert_note(alert_id, actor, body, now)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.note",
            &format!("added note to alert #{alert_id}"),
        )?;
        Ok(note)
    }

    pub fn create_case(
        &self,
        actor: &str,
        title: &str,
        severity: Severity,
        owner: Option<&str>,
        tags: &[String],
    ) -> Result<CaseRecord> {
        let now = self.now();
        let guard = self.lock()?;
        let case = guard
            .store
            .create_case(title, severity, owner, tags, false, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.create",
            &format!("created case #{} '{}'", case.id, case.title),
        )?;
        Ok(case)
    }

    pub fn link_alert_to_case(&self, actor: &str, case_id: i64, alert_id: i64) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.link_alert_to_case(case_id, alert_id, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.link_alert",
            &format!("linked alert #{alert_id} to case #{case_id}"),
        )?;
        Ok(())
    }

    pub fn add_case_note(&self, actor: &str, case_id: i64, body: &str) -> Result<Note> {
        let now = self.now();
        let guard = self.lock()?;
        let note = guard.store.add_case_note(case_id, actor, body, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.note",
            &format!("added note to case #{case_id}"),
        )?;
        Ok(note)
    }

    pub fn add_case_task(&self, actor: &str, case_id: i64, title: &str) -> Result<CaseTask> {
        let now = self.now();
        let guard = self.lock()?;
        let task = guard.store.add_case_task(case_id, title, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.task_add",
            &format!("added task '{}' to case #{case_id}", task.title),
        )?;
        Ok(task)
    }

    pub fn set_case_task_completed(
        &self,
        actor: &str,
        task_id: i64,
        completed: bool,
    ) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard
            .store
            .set_case_task_completed(task_id, completed, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.task_toggle",
            &format!("task #{task_id} completed={completed}"),
        )?;
        Ok(())
    }

    pub fn list_cases(&self) -> Result<Vec<CaseRecord>> {
        self.lock()?.store.list_cases()
    }

    pub fn get_case(&self, id: i64) -> Result<CaseRecord> {
        self.lock()?.store.get_case(id)
    }

    pub fn export_case(&self, id: i64, format: ExportFormat) -> Result<String> {
        let case = self.get_case(id)?;
        render_case_report(&case, format)
    }

    // -------------------------------------------------------------------------
    // Dashboards, Overview, Enrichment CSV Import
    // -------------------------------------------------------------------------

    pub fn overview(&self) -> Result<OverviewSnapshot> {
        let now = self.now();
        self.lock()?.store.overview_snapshot(now)
    }

    pub fn save_dashboard(
        &self,
        actor: &str,
        name: &str,
        description: &str,
        panels: &[DashboardPanel],
    ) -> Result<Dashboard> {
        let now = self.now();
        let guard = self.lock()?;
        let dash = guard.store.save_dashboard(name, description, panels, now)?;
        guard.store.append_audit(
            now,
            actor,
            "dashboard.save",
            &format!("saved dashboard '{name}'"),
        )?;
        Ok(dash)
    }

    pub fn list_dashboards(&self) -> Result<Vec<Dashboard>> {
        self.lock()?.store.list_dashboards()
    }

    pub fn get_dashboard(&self, name: &str) -> Result<Dashboard> {
        self.lock()?.store.get_dashboard_by_name(name)
    }

    pub fn export_dashboard(&self, name: &str) -> Result<String> {
        let d = self.get_dashboard(name)?;
        export_dashboard_json(&d)
    }

    pub fn import_assets_csv(&self, actor: &str, csv_text: &str) -> Result<usize> {
        let now = self.now();
        let guard = self.lock()?;
        let mut rdr = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(csv_text.as_bytes());
        let mut count = 0;
        for rec in rdr.records() {
            let row = rec.map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
            let Some(host) = row.get(0).filter(|s| !s.is_empty()) else {
                continue;
            };
            let asset = Asset {
                id: 0,
                host: host.to_string(),
                ip_or_cidr: row
                    .get(1)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
                owner: row.get(2).unwrap_or("").to_string(),
                role: row.get(3).unwrap_or("").to_string(),
                criticality: row
                    .get(4)
                    .and_then(Severity::parse)
                    .unwrap_or(Severity::Medium),
                tags: row
                    .get(5)
                    .map(|t| {
                        t.split(';')
                            .map(str::trim)
                            .filter(|x| !x.is_empty())
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            };
            guard.store.upsert_asset(&asset)?;
            count += 1;
        }
        guard.store.append_audit(
            now,
            actor,
            "assets.import_csv",
            &format!("imported {count} asset(s)"),
        )?;
        Ok(count)
    }

    // -------------------------------------------------------------------------
    // Retention, Storage, Backup, Restore, Config, Audit, Notifier, Demo
    // -------------------------------------------------------------------------

    pub fn set_retention_policy(
        &self,
        actor: &str,
        policy: &RetentionPolicy,
    ) -> Result<RetentionPolicy> {
        let now = self.now();
        let guard = self.lock()?;
        let saved = guard.store.upsert_retention_policy(policy)?;
        guard.store.append_audit(
            now,
            actor,
            "retention.set",
            &format!("updated retention policy for '{}'", saved.source_group),
        )?;
        Ok(saved)
    }

    pub fn list_retention_policies(&self) -> Result<Vec<RetentionPolicy>> {
        self.lock()?.store.list_retention_policies()
    }

    pub fn run_retention(&self, actor: &str, dry_run: bool) -> Result<RetentionReport> {
        let now = self.now();
        let mut guard = self.lock()?;
        let report = guard.store.run_retention(now, dry_run)?;
        if !dry_run {
            guard.store.append_audit(
                now,
                actor,
                "retention.run",
                &format!("deleted {} expired event(s)", report.deleted_count),
            )?;
        }
        Ok(report)
    }

    pub fn storage_breakdown(&self) -> Result<StorageBreakdown> {
        self.lock()?.store.storage_breakdown()
    }

    pub fn storage_vacuum(&self, actor: &str) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.vacuum()?;
        guard
            .store
            .append_audit(now, actor, "storage.vacuum", "executed SQLite VACUUM")?;
        Ok(())
    }

    pub fn storage_integrity_check(&self) -> Result<String> {
        self.lock()?.store.integrity_check()
    }

    pub fn create_backup(&self, actor: &str, dest: &Path) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.backup_to(dest)?;
        guard.store.append_audit(
            now,
            actor,
            "backup.create",
            &format!("backed up database to '{}'", dest.display()),
        )?;
        Ok(())
    }

    pub fn restore_backup(&self, actor: &str, src: &Path) -> Result<()> {
        let now = self.now();
        let mut guard = self.lock()?;
        guard.store.restore_from(src)?;
        guard.config = guard.store.load_config()?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "backup.restore",
            &format!("restored database from '{}'", src.display()),
        )?;
        Ok(())
    }

    pub fn verify_audit(&self) -> Result<u64> {
        let now = self.now();
        let guard = self.lock()?;
        match guard.store.verify_audit_chain() {
            Ok(rows) => Ok(rows),
            Err(err) => {
                let (title, summary) = sanitize_notification_text(
                    "audit_failed",
                    Severity::Critical,
                    &err.to_string(),
                    None,
                );
                let _ = guard.store.push_notification(
                    "audit_failed",
                    Severity::Critical,
                    &title,
                    &summary,
                    Some("audit"),
                    None,
                    "audit:broken",
                    now,
                );
                Err(err)
            }
        }
    }

    pub fn list_audit(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        self.lock()?.store.list_audit(limit)
    }

    pub fn list_notifications(&self, unread_only: bool) -> Result<Vec<NotificationItem>> {
        self.lock()?.store.list_notifications(unread_only)
    }

    pub fn mark_notification_read(&self, id: i64) -> Result<()> {
        self.lock()?.store.mark_notification_read(id)
    }

    pub fn notifier_status(&self) -> NotifierStatus {
        notifier_status_at(&user_autostart_path())
    }

    pub fn notifier_install(&self, actor: &str, binary_path: &Path) -> Result<NotifierStatus> {
        let now = self.now();
        let guard = self.lock()?;
        let st = install_notifier_at(&user_autostart_path(), binary_path, guard.store.path())?;
        guard.store.append_audit(
            now,
            actor,
            "notifier.install",
            &format!(
                "installed user notifier at '{}'",
                st.autostart_path.display()
            ),
        )?;
        Ok(st)
    }

    pub fn notifier_uninstall(&self, actor: &str) -> Result<NotifierStatus> {
        let now = self.now();
        let guard = self.lock()?;
        let st = uninstall_notifier_at(&user_autostart_path())?;
        guard
            .store
            .append_audit(now, actor, "notifier.uninstall", "removed user notifier")?;
        Ok(st)
    }

    pub fn get_config(&self) -> Result<AppConfig> {
        Ok(self.lock()?.config.clone())
    }

    pub fn update_config(&self, actor: &str, next: AppConfig) -> Result<AppConfig> {
        next.validate()?;
        let now = self.now();
        let mut guard = self.lock()?;
        guard.store.save_config(&next, now)?;
        let (tx, rx) = bounded_intake_queue(next.queue_capacity, next.drop_policy);
        guard.intake_tx = tx;
        guard.intake_rx = rx;
        guard.config = next.clone();
        guard
            .store
            .append_audit(now, actor, "config.update", "updated application settings")?;
        Ok(next)
    }

    pub fn export_settings_bundle(&self) -> Result<SettingsBundle> {
        let guard = self.lock()?;
        Ok(SettingsBundle {
            config: guard.config.clone(),
            redaction_patterns: guard.redaction_patterns.clone(),
            retention_policies: guard.store.list_retention_policies()?,
            category_colors: guard.store.list_category_colors()?,
        })
    }

    pub fn import_settings_bundle(&self, actor: &str, bundle: SettingsBundle) -> Result<()> {
        bundle.config.validate()?;
        let new_redactor = Redactor::with_patterns(&bundle.redaction_patterns)?;
        let now = self.now();
        let mut guard = self.lock()?;
        guard.store.save_config(&bundle.config, now)?;
        for pol in &bundle.retention_policies {
            guard.store.upsert_retention_policy(pol)?;
        }
        for (ns, key, light, dark) in &bundle.category_colors {
            guard.store.set_category_color(ns, key, light, dark, now)?;
        }
        guard.config = bundle.config;
        guard.redaction_patterns = bundle.redaction_patterns;
        guard.redactor = new_redactor;
        guard
            .store
            .append_audit(now, actor, "config.import", "imported settings bundle")?;
        Ok(())
    }

    pub fn list_category_colors(&self) -> Result<Vec<(String, String, String, String)>> {
        self.lock()?.store.list_category_colors()
    }

    pub fn set_category_color(
        &self,
        actor: &str,
        namespace: &str,
        entity_key: &str,
        light_hex: &str,
        dark_hex: &str,
    ) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard
            .store
            .set_category_color(namespace, entity_key, light_hex, dark_hex, now)?;
        guard.store.append_audit(
            now,
            actor,
            "color.set",
            &format!("updated colour for {namespace}:{entity_key}"),
        )?;
        Ok(())
    }

    /// Populates synthetic demo sources, events, alerts, saved queries, dashboards, and an active investigation case.
    pub fn load_demo_data(&self, actor: &str) -> Result<IngestSummary> {
        let now = self.now();
        let batches = demo::generate_demo_batches(now, 0x504E_4958_2026);
        let mut total = IngestSummary::default();

        for b in batches {
            let src_id = {
                let guard = self.lock()?;
                if let Some(existing) = guard.store.get_source_by_name(b.name)? {
                    existing.id
                } else {
                    guard
                        .store
                        .create_source(
                            b.name,
                            SourceKind::FileBatch,
                            b.location,
                            None,
                            b.parser,
                            "UTC",
                            50_000,
                            true,
                            &["demo".to_string()],
                            "default",
                            true,
                            now,
                        )?
                        .id
                }
            };
            let sub =
                self.ingest_lines_internal(src_id, b.parser, "UTC", &b.lines, Some(now), true)?;
            total.lines_read += sub.lines_read;
            total.inserted_events += sub.inserted_events;
            total.duplicate_events += sub.duplicate_events;
            total.malformed_events += sub.malformed_events;
            total.alerts_raised += sub.alerts_raised;
        }

        {
            let guard = self.lock()?;
            let q1 = guard.store.save_query(
                "Demo: SSH Authentication Failures",
                "Failed SSH login attempts across demo hosts",
                "action:ssh_login AND outcome:failure",
                &["demo".to_string(), "ssh".to_string()],
                now,
            )?;
            let q2 = guard.store.save_query(
                "Demo: High & Critical Events",
                "All high and critical severity events",
                "severity:high OR severity:critical",
                &["demo".to_string(), "triage".to_string()],
                now,
            )?;

            let _ = guard.store.save_dashboard(
                "SOC Triage [DEMO]",
                "Synthetic operational view over authentication and perimeter events",
                &[
                    DashboardPanel {
                        id: 0,
                        dashboard_id: 0,
                        title: "SSH Failures".to_string(),
                        panel_kind: "chart".to_string(),
                        saved_query_id: Some(q1.id),
                        query_override: None,
                        position: 0,
                        width_cols: 6,
                    },
                    DashboardPanel {
                        id: 0,
                        dashboard_id: 0,
                        title: "High/Critical Events".to_string(),
                        panel_kind: "table".to_string(),
                        saved_query_id: Some(q2.id),
                        query_override: None,
                        position: 1,
                        width_cols: 6,
                    },
                ],
                now,
            )?;

            let alerts = guard.store.list_alerts(None)?;
            if !alerts.is_empty() && guard.store.list_cases()?.iter().all(|c| !c.is_demo) {
                let case = guard.store.create_case(
                    "SSH Brute Force & Lateral Movement [DEMO]",
                    Severity::Critical,
                    Some("local-analyst"),
                    &["demo".to_string(), "incident".to_string()],
                    true,
                    now,
                )?;
                for alert in alerts.iter().filter(|a| a.is_demo).take(3) {
                    guard.store.link_alert_to_case(case.id, alert.id, now)?;
                }
                guard.store.add_case_note(
                    case.id,
                    "local-analyst",
                    "Observed brute force from 198.51.100.214 followed by multi-host SSH movement under account 'deploy'.",
                    now,
                )?;
                guard.store.add_case_task(
                    case.id,
                    "Rotate credentials and SSH authorized_keys for deploy",
                    now,
                )?;
                guard.store.add_case_task(
                    case.id,
                    "Block 198.51.100.214 at perimeter firewall",
                    now,
                )?;
            }

            guard.store.append_audit(
                now,
                actor,
                "demo.load",
                &format!(
                    "loaded synthetic demo dataset ({} events, {} alerts)",
                    total.inserted_events, total.alerts_raised
                ),
            )?;
        }

        Ok(total)
    }

    pub fn clear_demo_data(&self, actor: &str) -> Result<u64> {
        let now = self.now();
        let mut guard = self.lock()?;
        let removed = guard.store.clear_demo_data()?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "demo.clear",
            &format!("cleared {removed} synthetic demo records"),
        )?;
        Ok(removed)
    }

    pub fn contains_plaintext_anywhere(&self, needle: &str) -> Result<bool> {
        self.lock()?.store.contains_plaintext_anywhere(needle)
    }

    pub fn export_events_view(&self, events: &[NormalizedEvent], csv_mode: bool) -> Result<String> {
        export_events(events, csv_mode)
    }

    pub fn export_alerts_view(&self, alerts: &[Alert]) -> Result<String> {
        export_alerts_csv(alerts)
    }

    pub fn doctor(&self) -> Result<DoctorReport> {
        let guard = self.lock()?;
        let integrity_status = guard.store.integrity_check()?;
        let (audit_verified_rows, audit_healthy) = match guard.store.verify_audit_chain() {
            Ok(n) => (n, true),
            Err(_) => (0, false),
        };
        let enabled_sources = guard
            .store
            .list_sources()?
            .into_iter()
            .filter(|s| s.enabled)
            .count();
        let enabled_rules = guard
            .store
            .list_rules()?
            .into_iter()
            .filter(|r| r.enabled)
            .count();
        let network_listeners_active = guard.config.tcp_syslog_enabled
            || guard.config.udp_syslog_enabled
            || guard.config.http_jsonl_enabled;

        Ok(DoctorReport {
            version: env!("CARGO_PKG_VERSION").to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            database_path: guard.store.path().to_path_buf(),
            integrity_status,
            audit_verified_rows,
            audit_healthy,
            enabled_sources,
            enabled_rules,
            network_listeners_active,
        })
    }
}

pub use logforge_store::{
    FacetCount as ServiceFacetCount, HistogramBucket as ServiceHistogramBucket,
    OverviewSnapshot as ServiceOverview, SearchResponse as ServiceSearchResponse,
    StorageBreakdown as ServiceStorageBreakdown,
};

fn build_parse_context(
    state: &ServiceState,
    tz: Tz,
    file_mtime: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<ParseContext> {
    let mappings = state.store.list_field_mappings(None)?;
    let assets = state.store.list_assets()?;
    let watchlists = state.store.list_watchlists()?;
    let default_cidrs = vec![
        ("10.0.0.0/8".to_string(), vec!["internal".to_string()]),
        ("172.16.0.0/12".to_string(), vec!["internal".to_string()]),
        ("192.168.0.0/16".to_string(), vec!["internal".to_string()]),
    ];
    Ok(ParseContext {
        source_tz: tz,
        file_mtime,
        reference_now: now,
        raw_line_limit: state.config.raw_line_limit_bytes,
        mappings,
        redactor: state.redactor.clone(),
        enricher: LocalEnricher::new(assets, default_cidrs, watchlists),
    })
}

fn reload_engine(state: &mut ServiceState) -> Result<()> {
    let rules = state.store.list_rules()?;
    let states = state.store.load_all_rule_states()?;
    state.engine.load_rules(&rules, &states)
}

fn handle_fired_detection(
    state: &mut ServiceState,
    hit: &FiredDetection,
    is_demo: bool,
    now: DateTime<Utc>,
) -> Result<bool> {
    if state
        .store
        .is_suppressed(hit.rule_id, &hit.group_key, hit.fired_at)?
    {
        return Ok(false);
    }
    let (alert, is_new) = state.store.raise_or_merge_alert(
        hit.rule_id,
        &hit.rule_name,
        &hit.group_key,
        hit.severity,
        hit.suppression_seconds,
        &hit.event_ids,
        &hit.reason,
        is_demo,
        hit.fired_at,
    )?;

    if is_new
        && !is_within_quiet_hours(
            now,
            state.config.quiet_hours_start,
            state.config.quiet_hours_end,
        )
    {
        let (title, summary) = sanitize_notification_text(
            "alert_fired",
            alert.severity,
            &format!("{} ({})", alert.rule_name, alert.group_key),
            Some(alert.id),
        );
        let _ = state.store.push_notification(
            "alert_fired",
            alert.severity,
            &title,
            &summary,
            Some("alert"),
            Some(alert.id),
            &format!("alert:{}:{}", alert.rule_id, alert.group_key),
            now,
        )?;
    }
    Ok(is_new)
}
