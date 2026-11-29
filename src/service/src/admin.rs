use super::*;

impl LogforgeService {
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

