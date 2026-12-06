use super::*;

impl GuiApp {
    pub(crate) fn render_detections(&self, canvas: &mut Canvas, area: Rect) {
        let rules = match self.service.list_rules() {
            Ok(r) => r,
            Err(e) => {
                draw_screen_state_overlay(
                    canvas,
                    area,
                    &ScreenLoadState::Error {
                        message: e.to_string(),
                        fix: e.fix_hint().to_string(),
                    },
                    &self.theme,
                );
                return;
            }
        };
        let coverage = self.service.attack_coverage().unwrap_or_default();
        canvas.draw_text(
            area.x + 4,
            area.y,
            &format!(
                "Enabled Rules: {} | ATT&CK Techniques Covered: {} | [Dry-Run Tester] [Export/Import Pack]",
                rules.iter().filter(|r| r.enabled).count(),
                coverage.len()
            ),
            self.theme.text_on_base,
            1,
        );
        let left_w = (area.w * 2 / 3).max(260);
        let rows: Vec<Vec<String>> = rules
            .iter()
            .map(|r| {
                vec![
                    r.name.clone(),
                    r.severity.label().to_string(),
                    r.logic.kind_name().to_string(),
                    r.attack_techniques.join(" "),
                    if r.enabled { "enabled" } else { "disabled" }.to_string(),
                ]
            })
            .collect();
        let markers: Vec<Option<Rgba>> = rules
            .iter()
            .map(|r| Some(SeverityPalette::color(r.severity, self.theme.is_dark)))
            .collect();
        self.table.render(
            canvas,
            Rect::new(area.x, area.y + 20, left_w, area.h - 20),
            &rows,
            &markers,
            "No detection rules configured.",
            &self.theme,
        );

        let right = Rect::new(
            area.x + left_w + 12,
            area.y + 20,
            (area.w - left_w - 12).max(120),
            area.h - 20,
        );
        let row_labels: Vec<String> = coverage.iter().take(6).map(|(t, _)| t.clone()).collect();
        let col_labels = vec!["Rules".to_string(), "Active".to_string()];
        let cells: Vec<Vec<u64>> = coverage
            .iter()
            .take(6)
            .map(|(_, names)| vec![names.len() as u64, names.len() as u64])
            .collect();
        render_heatmap_chart(
            canvas,
            right,
            "ATT&CK Coverage",
            "Technique rule density",
            &row_labels,
            &col_labels,
            &cells,
            &self.theme,
        );
    }

    pub(crate) fn render_alerts(&self, canvas: &mut Canvas, area: Rect) {
        let alerts = match self.service.list_alerts(None) {
            Ok(a) => a,
            Err(e) => {
                draw_screen_state_overlay(
                    canvas,
                    area,
                    &ScreenLoadState::Error {
                        message: e.to_string(),
                        fix: e.fix_hint().to_string(),
                    },
                    &self.theme,
                );
                return;
            }
        };
        let left_w = (area.w * 3 / 5).max(260);
        let rows: Vec<Vec<String>> = alerts
            .iter()
            .map(|a| {
                vec![
                    format!("#{}{}", a.id, if a.is_demo { " [DEMO]" } else { "" }),
                    a.severity.label().to_string(),
                    a.status.as_str().to_string(),
                    a.group_key.clone(),
                    format!("{} (x{})", a.rule_name, a.hit_count),
                ]
            })
            .collect();
        let markers: Vec<Option<Rgba>> = alerts
            .iter()
            .map(|a| Some(SeverityPalette::color(a.severity, self.theme.is_dark)))
            .collect();
        self.table.render(
            canvas,
            Rect::new(area.x, area.y, left_w, area.h),
            &rows,
            &markers,
            "Alert queue is clear.",
            &self.theme,
        );

        let right = Rect::new(
            area.x + left_w + 12,
            area.y,
            (area.w - left_w - 12).max(140),
            area.h,
        );
        canvas.fill_rounded_rect(right, 8, self.theme.surface);
        canvas.stroke_rounded_rect(right, 8, self.theme.border);
        canvas.draw_text(
            right.x + 12,
            right.y + 12,
            "Alert Triage & Events",
            self.theme.text_on_surface,
            1,
        );
        if let Some(sel) = alerts.get(self.table.selected_row) {
            let _ = draw_severity_chip(
                canvas,
                right.x + 12,
                right.y + 32,
                sel.severity,
                &self.theme,
            );
            if let Ok((full, evs, notes)) = self.service.get_alert(sel.id) {
                let info = [
                    format!("Rule: {} (#{})", full.rule_name, full.rule_id),
                    format!(
                        "Status: {} | Hits: {}",
                        full.status.as_str(),
                        full.hit_count
                    ),
                    format!(
                        "Assignee: {}",
                        full.assignee.as_deref().unwrap_or("unassigned")
                    ),
                    format!("First: {}", full.first_seen_at.format("%Y-%m-%d %H:%M:%S")),
                    format!("Last:  {}", full.last_seen_at.format("%Y-%m-%d %H:%M:%S")),
                    format!("Matched Events: {} | Notes: {}", evs.len(), notes.len()),
                    format!("Summary: {}", full.summary),
                ];
                for (i, line) in info.iter().enumerate() {
                    canvas.draw_text_clipped(
                        right.x + 12,
                        right.y + 60 + i as i32 * 18,
                        line,
                        self.theme.text_on_surface,
                        1,
                        Rect::new(right.x + 8, right.y + 56, right.w - 16, right.h - 64),
                    );
                }
            }
        }
    }

    pub(crate) fn render_cases(&self, canvas: &mut Canvas, area: Rect) {
        let cases = self.service.list_cases().unwrap_or_default();
        let left_w = (area.w / 2).max(240);
        let rows: Vec<Vec<String>> = cases
            .iter()
            .map(|c| {
                vec![
                    format!("#{}", c.id),
                    c.severity.label().to_string(),
                    c.status.as_str().to_string(),
                    c.owner.clone().unwrap_or_else(|| "-".to_string()),
                    c.title.clone(),
                ]
            })
            .collect();
        let markers: Vec<Option<Rgba>> = cases
            .iter()
            .map(|c| Some(SeverityPalette::color(c.severity, self.theme.is_dark)))
            .collect();
        self.table.render(
            canvas,
            Rect::new(area.x, area.y, left_w, area.h),
            &rows,
            &markers,
            "No investigation cases open.",
            &self.theme,
        );

        let right = Rect::new(area.x + left_w + 12, area.y, area.w - left_w - 12, area.h);
        canvas.fill_rounded_rect(right, 8, self.theme.surface);
        canvas.stroke_rounded_rect(right, 8, self.theme.border);
        if let Some(case) = cases.get(self.table.selected_row) {
            let md = render_case_timeline_preview(case);
            for (idx, line) in md.lines().take(24).enumerate() {
                canvas.draw_text_clipped(
                    right.x + 12,
                    right.y + 12 + idx as i32 * 16,
                    line,
                    self.theme.text_on_surface,
                    1,
                    Rect::new(right.x + 8, right.y + 8, right.w - 16, right.h - 16),
                );
            }
        }
    }

    pub(crate) fn render_dashboards(&self, canvas: &mut Canvas, area: Rect) {
        let dashboards = self.service.list_dashboards().unwrap_or_default();
        let rows: Vec<Vec<String>> = dashboards
            .iter()
            .map(|d| {
                vec![
                    d.name.clone(),
                    format!("{} panels", d.panels.len()),
                    d.updated_at.to_rfc3339(),
                    d.description.clone(),
                    "Switch / Export JSON".to_string(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![None; rows.len()],
            "No custom dashboards yet. Load demo data or save a layout.",
            &self.theme,
        );
    }

    pub(crate) fn render_retention(&self, canvas: &mut Canvas, area: Rect) {
        let policies = self.service.list_retention_policies().unwrap_or_default();
        let breakdown = self.service.storage_breakdown().ok();
        if let Some(b) = breakdown {
            canvas.draw_text(
                area.x + 4,
                area.y,
                &format!(
                    "Database: {} bytes | Freelist: {} bytes | Events: {} | Alerts: {} | Audit rows: {}",
                    b.database_bytes, b.freelist_bytes, b.events_count, b.alerts_count, b.audit_count
                ),
                self.theme.text_on_base,
                1,
            );
        }
        let rows: Vec<Vec<String>> = policies
            .iter()
            .map(|p| {
                vec![
                    p.source_group.clone(),
                    format!("{:?} days", p.max_age_days),
                    format!("{:?} events", p.max_events),
                    format!("{:?} bytes", p.max_bytes),
                    if p.enabled { "enabled" } else { "disabled" }.to_string(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            Rect::new(area.x, area.y + 20, area.w, area.h - 20),
            &rows,
            &vec![None; rows.len()],
            "No retention policies.",
            &self.theme,
        );
    }

    pub(crate) fn render_notifications(&self, canvas: &mut Canvas, area: Rect) {
        let label = "Send a banner";
        let w = canvas.measure_text(label, logforge_ui::text::Weight::Regular, 7.0) as i32 + 28;
        let rect = Rect::new(area.x + 4, area.y, w, 26);
        draw_button(
            canvas,
            rect,
            label,
            false,
            ControlState::Normal,
            &self.theme,
        );
        self.settings_actions
            .borrow_mut()
            .push((SettingsAction::PreviewBanner, rect));
        let unread = self
            .service
            .list_notifications(false)
            .unwrap_or_default()
            .iter()
            .filter(|n| !n.read)
            .count();
        canvas.draw_text(
            rect.x + rect.w + 16,
            area.y + 8,
            &format!("{unread} unread"),
            self.theme.text_on_surface,
            1,
        );
        let area = Rect::new(area.x, area.y + 34, area.w, area.h - 34);
        let items = self.service.list_notifications(false).unwrap_or_default();
        let rows: Vec<Vec<String>> = items
            .iter()
            .map(|n| {
                vec![
                    n.created_at.format("%H:%M:%S").to_string(),
                    format!("{} {}", n.severity.icon_glyph(), n.severity.label()),
                    n.event_kind.clone(),
                    if n.read { "read" } else { "UNREAD" }.to_string(),
                    n.summary.clone(),
                ]
            })
            .collect();
        let markers: Vec<Option<Rgba>> = items
            .iter()
            .map(|n| Some(SeverityPalette::color(n.severity, self.theme.is_dark)))
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &markers,
            "No notifications recorded.",
            &self.theme,
        );
    }

    pub(crate) fn render_audit(&self, canvas: &mut Canvas, area: Rect) {
        let status = match self.service.verify_audit() {
            Ok(count) => format!("Audit Hash Chain VERIFIED ({count} contiguous SHA-256 rows)"),
            Err(err) => format!("AUDIT BROKEN: {err}"),
        };
        canvas.draw_text(area.x + 4, area.y, &status, self.theme.text_on_base, 1);
        let entries = self.service.list_audit(200).unwrap_or_default();
        let rows: Vec<Vec<String>> = entries
            .iter()
            .map(|a| {
                vec![
                    format!("#{}", a.id),
                    a.created_at.format("%H:%M:%S").to_string(),
                    a.actor.clone(),
                    a.action.clone(),
                    format!("{} [{}]", a.summary, &a.row_hash[..12]),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            Rect::new(area.x, area.y + 20, area.w, area.h - 20),
            &rows,
            &vec![Some(CategoricalPalette::color_at(0, self.theme.is_dark)); rows.len()],
            "Audit log empty.",
            &self.theme,
        );
    }

    pub(crate) fn render_settings(&self, canvas: &mut Canvas, area: Rect) {
        canvas.fill_rounded_rect(area, 8, self.theme.surface);
        canvas.stroke_rounded_rect(area, 8, self.theme.border);
        let filter = Rect::new(area.x + 12, area.y + 24, 180, 24);
        self.register_focus_region("settings_filter", filter);
        draw_text_input(
            canvas,
            filter,
            "Filter Settings",
            &self.settings_search,
            self.edit_target == Some(EditTarget::SettingsFilter),
            &self.theme,
        );
        let sections = SETTINGS_SECTIONS;
        let mut visible = 0;
        for (i, sec) in sections.iter().enumerate() {
            if !self.settings_search.is_empty()
                && !sec
                    .to_ascii_lowercase()
                    .contains(&self.settings_search.to_ascii_lowercase())
            {
                continue;
            }
            let y = area.y + 62 + visible * 24;
            visible += 1;
            let row = Rect::new(area.x + 12, y - 4, 180, 22);
            if i == self.settings_section {
                canvas.fill_rounded_rect(row, 6, self.theme.primary);
                canvas.draw_text(area.x + 20, y, sec, self.theme.text_on_primary, 1);
            } else {
                canvas.draw_text(area.x + 20, y, sec, self.theme.text_on_surface, 1);
            }
            self.settings_actions
                .borrow_mut()
                .push((SettingsAction::Section((*sec).to_string()), row));
        }

        let px = area.x + 216;
        if self.settings_section == 0 {
            self.render_appearance(canvas, Rect::new(px, area.y + 8, area.w - 228, area.h - 16));
        } else {
            let lines = [
                format!(
                    "Theme: {} (default: light, env: LOGFORGE_THEME)",
                    self.config.theme.as_str()
                ),
                format!(
                    "Text Scale: {}% (valid: 100..=200%)",
                    self.config.text_scale_percent
                ),
                format!(
                    "Queue Capacity: {} (policy: {})",
                    self.config.queue_capacity,
                    self.config.drop_policy.as_str()
                ),
                format!("Default Timezone: {}", self.config.default_timezone),
                format!(
                    "TCP Syslog Loopback ({}) -> enabled={}",
                    self.config.tcp_syslog_bind, self.config.tcp_syslog_enabled
                ),
                format!(
                    "UDP Syslog Loopback ({}) -> enabled={}",
                    self.config.udp_syslog_bind, self.config.udp_syslog_enabled
                ),
                format!(
                    "HTTP JSONL Loopback ({}) -> enabled={}",
                    self.config.http_jsonl_bind, self.config.http_jsonl_enabled
                ),
                format!("Database File: {}", self.config.database_path.display()),
            ];
            for (i, l) in lines.iter().enumerate() {
                canvas.draw_text(
                    px,
                    area.y + 20 + i as i32 * 24,
                    l,
                    self.theme.text_on_surface,
                    1,
                );
            }
            draw_switch(
                canvas,
                px,
                area.y + 230,
                "Reduced Motion",
                self.config.reduced_motion,
                false,
                &self.theme,
            );
        }
    }

    pub(crate) fn render_about(&self, canvas: &mut Canvas, area: Rect) {
        canvas.fill_rounded_rect(area, 8, self.theme.surface);
        canvas.stroke_rounded_rect(area, 8, self.theme.border);

        let tabs = [
            "Overview",
            "Usage Guide",
            "Shortcuts",
            "Diagnostics",
            "Licenses",
        ];
        for (idx, t) in tabs.iter().enumerate() {
            let bx = area.x + 16 + idx as i32 * 136;
            draw_button(
                canvas,
                Rect::new(bx, area.y + 14, 128, 28),
                t,
                idx == self.about_tab,
                ControlState::Normal,
                &self.theme,
            );
        }

        let body_y = area.y + 58;
        match self.about_tab {
            0 => {
                if let Some((lw, lh, rgba)) = &self.brand_logo {
                    canvas.blit_rgba(area.x + 20, body_y, (*lw).min(180), (*lh).min(80), rgba);
                }
                canvas.draw_text(
                    area.x + 20,
                    body_y + 92,
                    "LogForge-SIEM by Sonix Devs (MIT License)",
                    self.theme.text_on_surface,
                    2,
                );
                canvas.draw_text(
                    area.x + 20,
                    body_y + 124,
                    "Local-first SIEM in one SQLite file. Zero accounts, zero outbound telemetry.",
                    self.theme.text_on_surface,
                    1,
                );
                draw_button(
                    canvas,
                    Rect::new(area.x + 20, body_y + 156, 160, 32),
                    "Source Code",
                    false,
                    ControlState::Normal,
                    &self.theme,
                );
                draw_button(
                    canvas,
                    Rect::new(area.x + 196, body_y + 156, 300, 32),
                    "Found a bug? Please report it on GitHub",
                    false,
                    ControlState::Normal,
                    &self.theme,
                );
            }
            1 => {
                let guide = Rect::new(area.x + 20, body_y + 12, 320, 24);
                self.register_focus_region("about_search", guide);
                draw_text_input(
                    canvas,
                    guide,
                    "Search Offline Usage Guide",
                    &self.about_search,
                    self.edit_target == Some(EditTarget::AboutSearch),
                    &self.theme,
                );
                let needle = self.about_search.to_ascii_lowercase();
                for (i, line) in OFFLINE_USAGE_DOC
                    .lines()
                    .filter(|l| needle.is_empty() || l.to_ascii_lowercase().contains(&needle))
                    .take(20)
                    .enumerate()
                {
                    canvas.draw_text_clipped(
                        area.x + 20,
                        body_y + 46 + i as i32 * 16,
                        line,
                        self.theme.text_on_surface,
                        1,
                        Rect::new(area.x + 16, body_y + 42, area.w - 32, area.h - 110),
                    );
                }
            }
            2 => {
                for (i, item) in NAV_ITEMS.iter().enumerate() {
                    canvas.draw_text(
                        area.x + 20,
                        body_y + i as i32 * 18,
                        &format!("{:<12} -> {}", item.shortcut, item.label),
                        self.theme.text_on_surface,
                        1,
                    );
                }
            }
            3 => {
                if let Ok(doc) = self.service.doctor() {
                    let diag = [
                        format!("Version: {}", doc.version),
                        format!("OS / Arch: {} / {}", doc.os, doc.arch),
                        format!("SQLite Integrity: {}", doc.integrity_status),
                        format!(
                            "Audit Verified Rows: {} (healthy={})",
                            doc.audit_verified_rows, doc.audit_healthy
                        ),
                        format!(
                            "Enabled Sources: {} | Enabled Rules: {}",
                            doc.enabled_sources, doc.enabled_rules
                        ),
                    ];
                    for (i, d) in diag.iter().enumerate() {
                        canvas.draw_text(
                            area.x + 20,
                            body_y + i as i32 * 20,
                            d,
                            self.theme.text_on_surface,
                            1,
                        );
                    }
                }
            }
            _ => {
                canvas.draw_text(
                    area.x + 20,
                    body_y,
                    "LogForge-SIEM: MIT License. See THIRD_PARTY_NOTICES.md for all crate notices.",
                    self.theme.text_on_surface,
                    1,
                );
            }
        }
    }
}

fn render_case_timeline_preview(case: &CaseRecord) -> String {
    render_case_report(case, ExportFormat::Markdown).unwrap_or_default()
}

impl GuiApp {
    pub(crate) fn render_appearance(&self, canvas: &mut Canvas, area: Rect) {
        let mut y = area.y + 8;

        canvas.draw_text(area.x, y, "Theme", self.theme.text_on_surface, 1);
        y += 20;
        let choices = [
            (ThemeChoice::Light, "Light"),
            (ThemeChoice::Dark, "Dark"),
            (ThemeChoice::HighContrast, "High contrast"),
            (ThemeChoice::FollowSystem, "System"),
        ];
        let mut bx = area.x;
        for (choice, label) in choices {
            let w = canvas.measure_text(label, logforge_ui::text::Weight::Regular, 7.0) as i32 + 28;
            let rect = Rect::new(bx, y, w, 26);
            draw_button(
                canvas,
                rect,
                label,
                self.config.theme == choice,
                ControlState::Normal,
                &self.theme,
            );
            self.settings_actions
                .borrow_mut()
                .push((SettingsAction::Theme(choice), rect));
            bx += w + 8;
        }
        y += 42;

        canvas.draw_text(area.x, y, "Icon colours", self.theme.text_on_surface, 1);
        y += 20;
        let modes = [
            (IconColorMode::Monochrome, "Monochrome"),
            (IconColorMode::Colourful, "Colourful"),
        ];
        let mut bx = area.x;
        for (mode, label) in modes {
            let w = canvas.measure_text(label, logforge_ui::text::Weight::Regular, 7.0) as i32 + 28;
            let rect = Rect::new(bx, y, w, 26);
            draw_button(
                canvas,
                rect,
                label,
                self.config.icons.mode == mode,
                ControlState::Normal,
                &self.theme,
            );
            self.settings_actions
                .borrow_mut()
                .push((SettingsAction::IconMode(mode), rect));
            bx += w + 8;
        }
        let note = if self.config.icons.mode == IconColorMode::Monochrome {
            "Icons follow the text colour."
        } else {
            "Each category has its own colour; too-dark picks are lifted to 3:1."
        };
        canvas.draw_text(bx + 6, y + 8, note, self.theme.text_secondary, 1);
        y += 46;

        if self.config.icons.mode == IconColorMode::Colourful {
            let table = if self.theme.is_dark {
                &IconColorDefaults::DARK
            } else {
                &IconColorDefaults::LIGHT
            };
            let categories: Vec<String> = table.iter().map(|(id, _)| (*id).to_string()).collect();
            for category in categories {
                let colour = icon_color(&category, &self.theme, &self.config.icons);
                let swatch = Rect::new(area.x, y, 18, 18);
                canvas.fill_rounded_rect(swatch, 4, colour);
                canvas.stroke_rounded_rect(swatch, 4, self.theme.component_border);
                let custom = self.config.icons.overrides.contains_key(&category);
                let label = if custom {
                    format!("{category} (custom)")
                } else {
                    category.clone()
                };
                canvas.draw_text_clipped(
                    area.x + 28,
                    y + 5,
                    &label,
                    self.theme.text_on_surface,
                    1,
                    Rect::new(area.x + 26, y - 2, 156, 20),
                );
                canvas.draw_text(
                    area.x + 190,
                    y + 5,
                    &colour.to_hex(),
                    self.theme.text_secondary,
                    1,
                );
                let pick = Rect::new(area.x + 268, y - 3, 96, 24);
                draw_button(
                    canvas,
                    pick,
                    "Next colour",
                    false,
                    ControlState::Normal,
                    &self.theme,
                );
                self.settings_actions
                    .borrow_mut()
                    .push((SettingsAction::IconColour(category), pick));
                y += 26;
            }
            let reset = Rect::new(area.x, y + 6, 112, 28);
            draw_button(
                canvas,
                reset,
                "Reset all",
                false,
                ControlState::Normal,
                &self.theme,
            );
            self.settings_actions
                .borrow_mut()
                .push((SettingsAction::IconReset, reset));
        }
    }
}
