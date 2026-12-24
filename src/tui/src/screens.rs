use super::*;

impl TuiApp {
    pub fn render_lines(&self, cols: u16, rows: u16) -> Vec<String> {
        let width = cols.max(60) as usize;
        let height = rows.max(20) as usize;
        let rail_w = if self.rail_expanded { 24 } else { 8 };
        let body_w = width.saturating_sub(rail_w + 1);

        let ov = self.cached_overview();
        let open_alerts = ov.as_ref().map(|o| o.open_alerts).unwrap_or(0);
        let unread_notifs = ov.as_ref().map(|o| o.unread_notifications).unwrap_or(0);

        let mut right_lines = self.build_screen_lines(body_w, ov.as_ref());
        if self.palette_open {
            right_lines.insert(
                0,
                format!("=== COMMAND PALETTE: {}_ ===", self.palette_filter),
            );
        }

        let mut frame = Vec::with_capacity(height);
        let top_hdr = format!(
            "{:<rail_w$}| {:<bw$}",
            if self.rail_expanded {
                " LogForge-SIEM [Collapse]"
            } else {
                " LF [||]"
            },
            format!(
                "{}  (Alerts: {} | Bell: {})",
                NAV_ITEMS[self.selected_nav].label, open_alerts, unread_notifs
            ),
            rail_w = rail_w,
            bw = body_w.saturating_sub(1)
        );
        frame.push(pad_or_trunc(&top_hdr, width));
        frame.push("-".repeat(width));

        for row_idx in 0..height.saturating_sub(3) {
            let rail_cell = if let Some(item) = NAV_ITEMS.get(row_idx) {
                let marker = if row_idx == self.selected_nav {
                    ">"
                } else {
                    " "
                };
                let badge = match item.id {
                    "alerts" if open_alerts > 0 => format!(" ({open_alerts})"),
                    "notifications" if unread_notifs > 0 => format!(" ({unread_notifs})"),
                    _ => String::new(),
                };
                if self.rail_expanded {
                    format!("{marker}{} {}{badge}", item.short_code, item.label)
                } else {
                    format!("{marker}{}{badge}", item.short_code)
                }
            } else {
                String::new()
            };

            let body_cell = right_lines.get(row_idx).map(String::as_str).unwrap_or("");
            let combined = format!(
                "{:<rail_w$}| {}",
                pad_or_trunc(&rail_cell, rail_w),
                body_cell,
                rail_w = rail_w
            );
            frame.push(pad_or_trunc(&combined, width));
        }

        frame.push(pad_or_trunc(&format!(" {}", self.status_line), width));
        frame
    }

    fn build_screen_lines(
        &self,
        _width: usize,
        snapshot: Option<&logforge_service::ServiceOverview>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        match self.active_screen() {
            "overview" => match snapshot {
                Some(ov) if ov.total_events == 0 => {
                    out.push("Nothing ingested yet. Press 'd' to load synthetic demo data or run `logforge demo load`.".to_string());
                }
                Some(ov) => {
                    out.push(format!(
                        "Events (24h): {}   Total Events: {}   Open Alerts: {}   Active Cases: {}",
                        ov.events_last_24h, ov.total_events, ov.open_alerts, ov.open_cases
                    ));
                    out.push(format!(
                        "Malformed: {}   Queue Drops: {}   DB Size: {} bytes",
                        ov.malformed_total, ov.dropped_total, ov.database_bytes
                    ));
                    out.push(String::new());
                    out.push("Top Hosts:".to_string());
                    for h in &ov.top_hosts {
                        let bar = "#".repeat((h.count as usize).min(24));
                        out.push(format!("  {:<18} {:>6} {}", h.value, h.count, bar));
                    }
                }
                None => out.push("The store could not be read.".to_string()),
            },
            "search" => {
                out.push(format!("Query (/ to edit): {}", self.search_query));
                match self
                    .service
                    .search(&self.search_query, None, None, None, 40, 0)
                {
                    Ok(resp) => {
                        out.push(format!("Matches: {}", resp.total_matches));
                        for (idx, ev) in resp.events.iter().enumerate() {
                            let cur = if idx == self.selected_row { "*" } else { " " };
                            let demo = if ev.is_demo { "[DEMO] " } else { "" };
                            let red = if ev.redacted { "[REDACTED] " } else { "" };
                            out.push(format!(
                                "{cur} {} {} {:<12} {demo}{red}{}",
                                ev.event_ts.format("%H:%M:%S"),
                                ev.severity.icon_glyph(),
                                ev.host.as_deref().unwrap_or("-"),
                                ev.message
                            ));
                        }
                    }
                    Err(e) => out.push(format!("Syntax error: {e} | Fix: {}", e.fix_hint())),
                }
            }
            "saved_queries" => {
                let list = self.service.list_saved_queries().unwrap_or_default();
                if list.is_empty() {
                    out.push(
                        "No saved queries yet. Run `logforge query save <name> <query>`."
                            .to_string(),
                    );
                } else {
                    out.push("Saved Queries (press 'r' to run selected):".to_string());
                    for (idx, q) in list.iter().enumerate() {
                        let cur = if idx == self.selected_row { "*" } else { " " };
                        out.push(format!(
                            "{cur} {:<28} runs={:<4} query={}",
                            q.name, q.run_count, q.query_text
                        ));
                    }
                }
            }
            "sources" => {
                let list = self.service.list_sources().unwrap_or_default();
                if list.is_empty() {
                    out.push(
                        "No log sources configured. Run `logforge source add` or load demo data."
                            .to_string(),
                    );
                } else {
                    for s in list {
                        out.push(format!(
                            "#{:<3} {:<22} {:<12} {:<12} enabled={} err={} drop={}",
                            s.id,
                            s.name,
                            s.kind.as_str(),
                            s.parser.as_str(),
                            s.enabled,
                            s.error_count,
                            s.dropped_count
                        ));
                    }
                }
            }
            "schema" => {
                for p in ParserKind::ALL {
                    out.push(format!(
                        "Parser: {:<16} -> normalized 12-column schema",
                        p.as_str()
                    ));
                }
                for m in self.service.list_field_mappings(None).unwrap_or_default() {
                    out.push(format!(
                        "Mapping: {}:{} -> {}",
                        m.parser.as_str(),
                        m.raw_field,
                        m.target_field
                    ));
                }
            }
            "detections" => {
                let cov = self.service.attack_coverage().unwrap_or_default();
                out.push(format!(
                    "ATT&CK Techniques Covered: {} (press 't' to toggle rule)",
                    cov.len()
                ));
                for (idx, r) in self
                    .service
                    .list_rules()
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
                    let cur = if idx == self.selected_row { "*" } else { " " };
                    out.push(format!(
                        "{cur} #{:<3} {} {:<32} [{}] enabled={}",
                        r.id,
                        r.severity.icon_glyph(),
                        r.name,
                        r.logic.kind_name(),
                        r.enabled
                    ));
                }
            }
            "alerts" => {
                let list = self.service.list_alerts(None).unwrap_or_default();
                if list.is_empty() {
                    out.push("Alert queue is clear.".to_string());
                } else {
                    out.push("Alerts ('a' acknowledge, 'c' close):".to_string());
                    for (i, a) in list.iter().enumerate() {
                        let cur = if i == self.selected_row { "*" } else { " " };
                        out.push(format!(
                            "{cur} #{:<4} {} {:<14} {:<28} key={} (x{})",
                            a.id,
                            a.severity.icon_glyph(),
                            a.status.as_str(),
                            a.rule_name,
                            a.group_key,
                            a.hit_count
                        ));
                    }
                }
            }
            "cases" => {
                let list = self.service.list_cases().unwrap_or_default();
                if list.is_empty() {
                    out.push(
                        "No open cases. Run `logforge case create` or load demo data.".to_string(),
                    );
                } else {
                    for c in list {
                        out.push(format!(
                            "Case #{:<3} {} [{}] {} (timeline entries: {})",
                            c.id,
                            c.severity.icon_glyph(),
                            c.status.as_str(),
                            c.title,
                            c.timeline.len()
                        ));
                        if let Ok(md) = self.service.export_case(c.id, ExportFormat::Markdown) {
                            for line in md.lines().take(6) {
                                out.push(format!("    {line}"));
                            }
                        }
                    }
                }
            }
            "dashboards" => {
                let list = self.service.list_dashboards().unwrap_or_default();
                if list.is_empty() {
                    out.push(
                        "No custom dashboards saved. Load demo data or save a layout.".to_string(),
                    );
                } else {
                    for d in list {
                        out.push(format!(
                            "{:<28} ({} panels) - {}",
                            d.name,
                            d.panels.len(),
                            d.description
                        ));
                    }
                }
            }
            "retention" => {
                if let Ok(b) = self.service.storage_breakdown() {
                    out.push(format!(
                        "Database: {} bytes | Events: {} | Malformed: {} ('x' dry-run)",
                        b.database_bytes, b.events_count, b.malformed_count
                    ));
                }
                for p in self.service.list_retention_policies().unwrap_or_default() {
                    out.push(format!(
                        "Group={} max_age_days={:?} max_events={:?} enabled={}",
                        p.source_group, p.max_age_days, p.max_events, p.enabled
                    ));
                }
            }
            "notifications" => {
                let list = self.service.list_notifications(false).unwrap_or_default();
                if list.is_empty() {
                    out.push("No notifications recorded.".to_string());
                } else {
                    out.push("Notifications ('m' mark selected read):".to_string());
                    for (idx, n) in list.iter().enumerate() {
                        let cur = if idx == self.selected_row { "*" } else { " " };
                        out.push(format!(
                            "{cur} {} {} [read={}] {}",
                            n.created_at.format("%H:%M:%S"),
                            n.severity.icon_glyph(),
                            n.read,
                            n.summary
                        ));
                    }
                }
            }
            "audit" => {
                match self.service.verify_audit() {
                    Ok(rows) => out.push(format!("Chain status: OK ({rows} verified rows)")),
                    Err(e) => out.push(format!("Chain status: BROKEN ({e})")),
                }
                for entry in self.service.list_audit(25).unwrap_or_default() {
                    out.push(format!(
                        "#{:<4} {} {:<10} {:<18} {}",
                        entry.id,
                        entry.created_at.format("%H:%M:%S"),
                        entry.actor,
                        entry.action,
                        entry.summary
                    ));
                }
            }
            "settings" => {
                if let Ok(cfg) = self.service.get_config() {
                    out.push(format!(
                        "Theme: {} | ColorMode: {:?}",
                        cfg.theme.as_str(),
                        self.color_mode
                    ));
                    out.push(format!(
                        "Icon colours: {} ({} custom) | press I to switch",
                        cfg.icons.mode.as_str(),
                        cfg.icons.overrides.len()
                    ));
                    out.push(format!(
                        "Queue Capacity: {} | Policy: {}",
                        cfg.queue_capacity,
                        cfg.drop_policy.as_str()
                    ));
                    out.push(format!(
                        "Network Listeners (all off by default): TCP={} UDP={} HTTP={}",
                        cfg.tcp_syslog_enabled, cfg.udp_syslog_enabled, cfg.http_jsonl_enabled
                    ));
                }
            }
            "about" => {
                out.push("LogForge-SIEM by Sonix Devs (MIT License)".to_string());
                out.push("Local-first SIEM in one SQLite file.".to_string());
                if let Ok(doc) = self.service.doctor() {
                    out.push(format!(
                        "Version={} OS={} Arch={} Integrity={} AuditHealthy={}",
                        doc.version, doc.os, doc.arch, doc.integrity_status, doc.audit_healthy
                    ));
                }
            }
            _ => {}
        }
        out
    }
}

pub(crate) fn pad_or_trunc(s: &str, width: usize) -> String {
    let mut out: String = s.chars().take(width).collect();
    let count = out.chars().count();
    if count < width {
        out.push_str(&" ".repeat(width - count));
    }
    out
}
