//! Desktop GUI application (`src/gui`) built strictly over `logforge-ui` and `logforge-service`.
//!
//! Uses `winit` + `softbuffer` solely for native window creation, keyboard/mouse/file-drop events,
//! and blitting our custom `Canvas` pixel buffer. Every visible control, table, chart, dialog,
//! command palette, and the collapsible navigation rail is rendered by `logforge-ui`.

use logforge_core::*;
use logforge_report::{render_case_report, ExportFormat};
use logforge_service::LogforgeService;
use logforge_ui::*;
use std::path::Path;

const OFFLINE_USAGE_DOC: &str = include_str!("../../../docs/USAGE.md");

/// Capability list supported by the Desktop GUI (verified in the cross-frontend capability matrix test).
pub const GUI_CAPABILITIES: &[&str] = &[
    "overview",
    "search",
    "saved_queries",
    "sources",
    "schema",
    "detections",
    "alerts",
    "cases",
    "dashboards",
    "retention",
    "notifications",
    "audit",
    "settings",
    "about",
    "command_palette",
    "drag_drop_ingest",
];

/// Stateful Desktop GUI controller decoupled from the OS event loop so every screen and action is testable headlessly.
pub struct GuiApp {
    pub service: LogforgeService,
    pub config: AppConfig,
    pub theme: ThemeTokens,
    pub rail: NavRailState,
    pub search_input: String,
    pub search_editing: bool,
    pub command_palette_open: bool,
    pub command_query: String,
    pub command_selected: usize,
    pub table: DataTableState,
    pub about_tab: usize,
    pub settings_section: usize,
    pub pending_external_url: Option<(String, String)>,
    pub status_banner: String,
    brand_logo: Option<(u32, u32, Vec<u8>)>,
}

impl GuiApp {
    pub fn new(service: LogforgeService, width: u32) -> Result<Self> {
        let config = service.get_config()?;
        let theme = ThemeTokens::from_choice(config.theme);
        let rail = NavRailState::new(config.rail_expanded, &config.last_screen, width);
        let table = DataTableState::new(default_columns());
        let brand_logo = try_load_png_rgba(Path::new("assets/brand/sonix-devs.png"));

        Ok(Self {
            service,
            config,
            theme,
            rail,
            search_input: "*".to_string(),
            search_editing: false,
            command_palette_open: false,
            command_query: String::new(),
            command_selected: 0,
            table,
            about_tab: 0,
            settings_section: 0,
            pending_external_url: None,
            status_banner: "Ready (offline SQLite WAL mode)".to_string(),
            brand_logo,
        })
    }

    pub fn active_screen(&self) -> &'static str {
        self.rail.current_item().id
    }

    pub fn select_screen(&mut self, id: &str) {
        self.rail.select_by_id(id, self.config.reduced_motion);
        self.config.last_screen = id.to_string();
        let _ = self.service.update_config("gui", self.config.clone());
        self.table.selected_row = 0;
        self.table.scroll_row = 0;
    }

    pub fn toggle_rail(&mut self) {
        self.rail.toggle(self.config.reduced_motion);
        self.config.rail_expanded = self.rail.expanded;
        let _ = self.service.update_config("gui", self.config.clone());
    }

    /// Handles drag-and-drop of a file onto the desktop window by ingesting it immediately through `service`.
    pub fn handle_dropped_file(&mut self, path: &Path) {
        match self
            .service
            .ingest_file("gui-drop", path, None, None, false)
        {
            Ok(sum) => {
                self.status_banner = format!(
                    "Ingested {}: {} inserted, {} duplicates, {} alerts",
                    path.display(),
                    sum.inserted_events,
                    sum.duplicate_events,
                    sum.alerts_raised
                );
            }
            Err(e) => {
                self.status_banner = format!("Ingest error: {e} ({})", e.fix_hint());
            }
        }
    }

    /// Requests user confirmation showing the exact destination URL and diagnostic payload before opening any external link.
    pub fn request_github_link(&mut self, is_bug_report: bool) {
        if is_bug_report {
            let preview = match self.service.doctor() {
                Ok(doc) => format!(
                    "Version={} OS={} Arch={} ListenersOff={}",
                    doc.version, doc.os, doc.arch, !doc.network_listeners_active
                ),
                Err(_) => "Diagnostics unavailable".to_string(),
            };
            self.pending_external_url = Some((
                "https://github.com/Sonix-Devs/logforge-siem/issues/new/choose".to_string(),
                format!("Sanitized preview included: {preview}"),
            ));
        } else {
            self.pending_external_url = Some((
                "https://github.com/Sonix-Devs/logforge-siem".to_string(),
                "Opens repository page in default browser only if confirmed.".to_string(),
            ));
        }
    }

    /// Renders the active screen, navigation rail, command bar, details panel, and modals onto `canvas`.
    pub fn render_frame(&mut self, canvas: &mut Canvas, dt_ms: f32) {
        self.rail.tick(dt_ms, self.config.reduced_motion);
        if let Ok(ov) = self.service.overview() {
            self.rail.open_alerts_badge = ov.open_alerts;
            self.rail.unread_notifications_badge = ov.unread_notifications;
        }

        canvas.clear(self.theme.base);
        let win_w = canvas.width() as i32;
        let win_h = canvas.height() as i32;

        self.rail
            .render(canvas, win_h, &self.theme, self.config.reduced_motion);

        let rail_w = self.rail.current_width_px(self.config.reduced_motion);
        let slide_y = self.rail.content_slide_offset_y(self.config.reduced_motion);

        // Top command bar
        let cmd_bar = Rect::new(rail_w + 16, 12, (win_w - rail_w - 32).max(200), 44);
        canvas.fill_rounded_rect(cmd_bar, 8, self.theme.surface);
        canvas.stroke_rounded_rect(cmd_bar, 8, self.theme.border);

        let item = self.rail.current_item();
        canvas.draw_text(
            cmd_bar.x + 16,
            cmd_bar.y + 10,
            item.label,
            self.theme.text_on_surface,
            2,
        );
        let bell = format!(
            "[Ctrl+K Palette]  [Bell: {}]  {}",
            self.rail.unread_notifications_badge, self.status_banner
        );
        canvas.draw_text_clipped(
            cmd_bar.x + 260,
            cmd_bar.y + 18,
            &bell,
            self.theme.text_on_surface,
            1,
            Rect::new(cmd_bar.x + 256, cmd_bar.y + 4, cmd_bar.w - 268, 36),
        );

        let content_rect = Rect::new(
            rail_w + 16,
            68 + slide_y,
            (win_w - rail_w - 32).max(200),
            (win_h - 84).max(160),
        );

        match item.id {
            "overview" => self.render_overview(canvas, content_rect),
            "search" => self.render_search(canvas, content_rect),
            "saved_queries" => self.render_saved_queries(canvas, content_rect),
            "sources" => self.render_sources(canvas, content_rect),
            "schema" => self.render_schema(canvas, content_rect),
            "detections" => self.render_detections(canvas, content_rect),
            "alerts" => self.render_alerts(canvas, content_rect),
            "cases" => self.render_cases(canvas, content_rect),
            "dashboards" => self.render_dashboards(canvas, content_rect),
            "retention" => self.render_retention(canvas, content_rect),
            "notifications" => self.render_notifications(canvas, content_rect),
            "audit" => self.render_audit(canvas, content_rect),
            "settings" => self.render_settings(canvas, content_rect),
            "about" => self.render_about(canvas, content_rect),
            _ => self.render_overview(canvas, content_rect),
        }

        if self.command_palette_open {
            let entries: Vec<(&str, &str)> = NAV_ITEMS
                .iter()
                .filter(|n| {
                    self.command_query.is_empty()
                        || n.label
                            .to_ascii_lowercase()
                            .contains(&self.command_query.to_ascii_lowercase())
                })
                .map(|n| (n.label, n.shortcut))
                .collect();
            draw_command_palette(
                canvas,
                win_w,
                &self.command_query,
                &entries,
                self.command_selected,
                &self.theme,
            );
        }

        if let Some((url, preview)) = &self.pending_external_url {
            let dlg = Rect::new((win_w - 560) / 2, (win_h - 180) / 2, 560, 180);
            canvas.fill_rounded_rect(dlg, 10, self.theme.raised);
            canvas.stroke_rounded_rect(dlg, 10, self.theme.brand);
            canvas.draw_text(
                dlg.x + 20,
                dlg.y + 20,
                "Confirm External URL",
                self.theme.text_on_surface,
                2,
            );
            canvas.draw_text(dlg.x + 20, dlg.y + 56, url, self.theme.text_on_surface, 1);
            canvas.draw_text(
                dlg.x + 20,
                dlg.y + 80,
                preview,
                self.theme.text_on_surface,
                1,
            );
            draw_button(
                canvas,
                Rect::new(dlg.x + 20, dlg.y + 124, 140, 32),
                "Cancel (Esc)",
                false,
                ControlState::Focused,
                &self.theme,
            );
        }
    }

    fn render_overview(&self, canvas: &mut Canvas, area: Rect) {
        let Ok(ov) = self.service.overview() else {
            draw_screen_state_overlay(
                canvas,
                area,
                &ScreenLoadState::Error {
                    message: "Unable to read overview snapshot".to_string(),
                    fix: "Run `logforge storage check`.".to_string(),
                },
                &self.theme,
            );
            return;
        };

        if ov.total_events == 0 {
            draw_screen_state_overlay(
                canvas,
                area,
                &ScreenLoadState::Empty {
                    next_step:
                        "Run `logforge demo load` or drag a log file onto this window to start."
                            .to_string(),
                },
                &self.theme,
            );
            return;
        }

        let tile_w = ((area.w - 36) / 4).max(140);
        draw_stat_tile(
            canvas,
            Rect::new(area.x, area.y, tile_w, 76),
            "Events (Last 24h)",
            &ov.events_last_24h.to_string(),
            &format!("Total stored: {}", ov.total_events),
            false,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + tile_w + 12, area.y, tile_w, 76),
            "Open Alerts",
            &ov.open_alerts.to_string(),
            "Click Alerts (Alt+7) to triage",
            ov.open_alerts > 0,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + (tile_w + 12) * 2, area.y, tile_w, 76),
            "Active Cases",
            &ov.open_cases.to_string(),
            &format!(
                "Malformed: {} | Drops: {}",
                ov.malformed_total, ov.dropped_total
            ),
            false,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + (tile_w + 12) * 3, area.y, tile_w, 76),
            "SQLite Storage",
            &format!("{} KB", ov.database_bytes / 1024),
            &format!("Quiet sources: {}", ov.quiet_sources.len()),
            false,
            &self.theme,
        );

        let chart_w = ((area.w - 16) * 2 / 3).max(240);
        let vals: Vec<f64> = ov.events_over_time.iter().map(|b| b.count as f64).collect();
        let series = vec![ChartSeries {
            name: "Events".to_string(),
            values: if vals.is_empty() { vec![0.0] } else { vals },
            color: None,
            highlighted: false,
        }];
        render_line_chart(
            canvas,
            Rect::new(area.x, area.y + 92, chart_w, 220),
            "Events Over Time",
            "Last 24 hours (5m buckets, UTC)",
            &series,
            None,
            None,
            &self.theme,
        );

        let ring_parts: Vec<(String, u64, Rgba)> = ov
            .alerts_by_severity
            .iter()
            .map(|f| {
                let sev = Severity::parse(&f.value).unwrap_or(Severity::Medium);
                (
                    sev.label().to_string(),
                    f.count,
                    SeverityPalette::color(sev, self.theme.is_dark),
                )
            })
            .collect();
        render_ring_chart(
            canvas,
            Rect::new(
                area.x + chart_w + 16,
                area.y + 92,
                area.w - chart_w - 16,
                220,
            ),
            "Open Alerts by Severity",
            "Active queue",
            &ring_parts,
            &self.theme,
        );

        let bars: Vec<(String, u64, Option<Rgba>)> = ov
            .top_hosts
            .iter()
            .enumerate()
            .map(|(i, f)| {
                (
                    f.value.clone(),
                    f.count,
                    Some(CategoricalPalette::color_at(i, self.theme.is_dark)),
                )
            })
            .collect();
        render_bar_chart(
            canvas,
            Rect::new(area.x, area.y + 328, area.w, (area.h - 328).max(160)),
            "Top Hosts",
            "Event volume by host",
            &bars,
            None,
            &self.theme,
        );
    }

    fn render_search(&self, canvas: &mut Canvas, area: Rect) {
        draw_text_input(
            canvas,
            Rect::new(area.x, area.y + 14, area.w - 180, 30),
            "Search Query (field:value, AND/OR/NOT, CIDR, FTS5)",
            &self.search_input,
            self.search_editing,
            &self.theme,
        );
        let suggestions = logforge_query::suggest_completions(&self.search_input);
        if !suggestions.is_empty() {
            let hint = format!(
                "Suggestions: {}",
                suggestions
                    .into_iter()
                    .take(5)
                    .collect::<Vec<_>>()
                    .join("  ")
            );
            canvas.draw_text(area.x + 360, area.y, &hint, self.theme.text_on_base, 1);
        }

        match self
            .service
            .search(&self.search_input, None, None, None, 200, 0)
        {
            Err(e) => {
                draw_screen_state_overlay(
                    canvas,
                    Rect::new(area.x, area.y + 54, area.w, area.h - 54),
                    &ScreenLoadState::Error {
                        message: e.to_string(),
                        fix: e.fix_hint().to_string(),
                    },
                    &self.theme,
                );
            }
            Ok(resp) => {
                let bars: Vec<(String, u64, Option<Rgba>)> = resp
                    .histogram
                    .iter()
                    .take(36)
                    .map(|b| (String::new(), b.count, Some(self.theme.brand)))
                    .collect();
                render_bar_chart(
                    canvas,
                    Rect::new(area.x, area.y + 52, area.w, 128),
                    &format!("Matches Over Time ({} total)", resp.total_matches),
                    "Brush / filter time window (UTC)",
                    &bars,
                    None,
                    &self.theme,
                );

                let table_w = (area.w * 2 / 3).max(260);
                let rows: Vec<Vec<String>> = resp
                    .events
                    .iter()
                    .map(|ev| {
                        let demo_tag = if ev.is_demo { "[DEMO] " } else { "" };
                        let red_tag = if ev.redacted { "[REDACTED] " } else { "" };
                        vec![
                            ev.event_ts.format("%H:%M:%S").to_string(),
                            ev.severity.label().to_string(),
                            ev.host.clone().unwrap_or_else(|| "-".to_string()),
                            ev.user.clone().unwrap_or_else(|| "-".to_string()),
                            format!("{demo_tag}{red_tag}{}", ev.message),
                        ]
                    })
                    .collect();
                let markers: Vec<Option<Rgba>> = resp
                    .events
                    .iter()
                    .map(|ev| Some(SeverityPalette::color(ev.severity, self.theme.is_dark)))
                    .collect();

                self.table.render(
                    canvas,
                    Rect::new(area.x, area.y + 190, table_w, area.h - 190),
                    &rows,
                    &markers,
                    "No matching events. Try `*` or `logforge demo load`.",
                    &self.theme,
                );

                // Right-hand event detail & pivot panel
                let detail = Rect::new(
                    area.x + table_w + 12,
                    area.y + 190,
                    area.w - table_w - 12,
                    area.h - 190,
                );
                canvas.fill_rounded_rect(detail, 8, self.theme.surface);
                canvas.stroke_rounded_rect(detail, 8, self.theme.border);
                canvas.draw_text(
                    detail.x + 12,
                    detail.y + 12,
                    "Event Detail & Pivots",
                    self.theme.text_on_surface,
                    1,
                );
                if let Some(sel) = resp.events.get(self.table.selected_row) {
                    let _ = draw_severity_chip(
                        canvas,
                        detail.x + 12,
                        detail.y + 32,
                        sel.severity,
                        &self.theme,
                    );
                    let lines = [
                        format!("ID: #{} (dups: {})", sel.id, sel.duplicate_count),
                        format!("UTC: {}", sel.event_ts.to_rfc3339()),
                        format!("Host: {}", sel.host.as_deref().unwrap_or("-")),
                        format!("User: {}", sel.user.as_deref().unwrap_or("-")),
                        format!("Src IP: {}", sel.src_ip.as_deref().unwrap_or("-")),
                        format!("Redacted: {} {:?}", sel.redacted, sel.redacted_fields),
                        format!("Demo: {}", sel.is_demo),
                        "Pivots: [Same Host] [Same User] [Same IP]".to_string(),
                        format!("Raw: {}", sel.raw_line),
                    ];
                    for (i, l) in lines.iter().enumerate() {
                        canvas.draw_text_clipped(
                            detail.x + 12,
                            detail.y + 62 + i as i32 * 18,
                            l,
                            self.theme.text_on_surface,
                            1,
                            Rect::new(detail.x + 8, detail.y + 58, detail.w - 16, detail.h - 66),
                        );
                    }
                }
            }
        }
    }

    fn render_saved_queries(&self, canvas: &mut Canvas, area: Rect) {
        let queries = self.service.list_saved_queries().unwrap_or_default();
        let rows: Vec<Vec<String>> = queries
            .iter()
            .map(|q| {
                vec![
                    q.name.clone(),
                    q.run_count.to_string(),
                    q.tags.join(","),
                    q.query_text.clone(),
                    q.description.clone(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![None; rows.len()],
            "No saved queries yet. Save one with `logforge query save`.",
            &self.theme,
        );
    }

    fn render_sources(&self, canvas: &mut Canvas, area: Rect) {
        let sources = self.service.list_sources().unwrap_or_default();
        let rows: Vec<Vec<String>> = sources
            .iter()
            .map(|s| {
                vec![
                    format!("{}{}", s.name, if s.is_demo { " [DEMO]" } else { "" }),
                    s.kind.as_str().to_string(),
                    s.parser.as_str().to_string(),
                    format!(
                        "lps={:.1} err={} drop={}",
                        s.lines_per_sec, s.error_count, s.dropped_count
                    ),
                    s.location.clone(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![Some(self.theme.brand); rows.len()],
            "No sources configured. Add a file or directory source.",
            &self.theme,
        );
    }

    fn render_schema(&self, canvas: &mut Canvas, area: Rect) {
        let mappings = self.service.list_field_mappings(None).unwrap_or_default();
        let mut rows: Vec<Vec<String>> = ParserKind::ALL
            .iter()
            .map(|p| {
                vec![
                    p.as_str().to_string(),
                    "built-in".to_string(),
                    "host,user,src_ip,dst_ip,action,outcome,severity".to_string(),
                    "active".to_string(),
                    "Preview & field mapper ready".to_string(),
                ]
            })
            .collect();
        for m in mappings {
            rows.push(vec![
                m.parser.as_str().to_string(),
                "custom-map".to_string(),
                m.raw_field,
                m.target_field,
                "mapped".to_string(),
            ]);
        }
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![None; rows.len()],
            "No parsers",
            &self.theme,
        );
    }

    fn render_detections(&self, canvas: &mut Canvas, area: Rect) {
        let rules = self.service.list_rules().unwrap_or_default();
        let coverage = self.service.attack_coverage().unwrap_or_default();
        canvas.draw_text(
            area.x + 4,
            area.y,
            &format!(
                "Enabled Rules: {} | ATT&CK Techniques Covered: {}",
                rules.iter().filter(|r| r.enabled).count(),
                coverage.len()
            ),
            self.theme.text_on_base,
            1,
        );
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
            Rect::new(area.x, area.y + 20, area.w, area.h - 20),
            &rows,
            &markers,
            "No detection rules configured.",
            &self.theme,
        );
    }

    fn render_alerts(&self, canvas: &mut Canvas, area: Rect) {
        let alerts = self.service.list_alerts(None).unwrap_or_default();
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
            area,
            &rows,
            &markers,
            "Alert queue is clear.",
            &self.theme,
        );
    }

    fn render_cases(&self, canvas: &mut Canvas, area: Rect) {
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

    fn render_dashboards(&self, canvas: &mut Canvas, area: Rect) {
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

    fn render_retention(&self, canvas: &mut Canvas, area: Rect) {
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

    fn render_notifications(&self, canvas: &mut Canvas, area: Rect) {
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

    fn render_audit(&self, canvas: &mut Canvas, area: Rect) {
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
            &vec![Some(self.theme.brand); rows.len()],
            "Audit log empty.",
            &self.theme,
        );
    }

    fn render_settings(&self, canvas: &mut Canvas, area: Rect) {
        canvas.fill_rounded_rect(area, 8, self.theme.surface);
        canvas.stroke_rounded_rect(area, 8, self.theme.border);
        let sections = [
            "Appearance",
            "Launch",
            "Data",
            "Notifications",
            "Network (All Off)",
            "Ingestion",
            "Redaction",
            "Detection",
            "Retention",
            "Category Colours",
            "Advanced",
        ];
        for (i, sec) in sections.iter().enumerate() {
            let y = area.y + 16 + i as i32 * 26;
            if i == self.settings_section {
                canvas.fill_rounded_rect(
                    Rect::new(area.x + 12, y - 4, 180, 22),
                    6,
                    self.theme.brand,
                );
                canvas.draw_text(area.x + 20, y, sec, self.theme.text_on_brand, 1);
            } else {
                canvas.draw_text(area.x + 20, y, sec, self.theme.text_on_surface, 1);
            }
        }

        let px = area.x + 216;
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

    fn render_about(&self, canvas: &mut Canvas, area: Rect) {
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
                for (i, line) in OFFLINE_USAGE_DOC.lines().take(24).enumerate() {
                    canvas.draw_text_clipped(
                        area.x + 20,
                        body_y + i as i32 * 16,
                        line,
                        self.theme.text_on_surface,
                        1,
                        Rect::new(area.x + 16, body_y, area.w - 32, area.h - 72),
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

fn default_columns() -> Vec<TableColumn> {
    vec![
        TableColumn {
            key: "c0".to_string(),
            title: "Time / ID".to_string(),
            width_px: 120,
            visible: true,
            pinned: true,
            numeric_max: None,
        },
        TableColumn {
            key: "c1".to_string(),
            title: "Severity / Kind".to_string(),
            width_px: 128,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
        TableColumn {
            key: "c2".to_string(),
            title: "Host / Status".to_string(),
            width_px: 132,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
        TableColumn {
            key: "c3".to_string(),
            title: "User / Key".to_string(),
            width_px: 132,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
        TableColumn {
            key: "c4".to_string(),
            title: "Summary / Message".to_string(),
            width_px: 420,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
    ]
}

fn render_case_timeline_preview(case: &CaseRecord) -> String {
    render_case_report(case, ExportFormat::Markdown).unwrap_or_default()
}

/// Loads a PNG file (such as `assets/brand/sonix-devs.png` or optional icon files) at runtime,
/// tolerating missing files without failing builds or tests (Section 11).
pub fn try_load_png_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in bytes.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

/// Launches the native desktop window using `winit` and `softbuffer`.
#[cfg(feature = "desktop-window")]
pub fn run_desktop_gui(service: LogforgeService) -> Result<()> {
    use std::num::NonZeroU32;
    use std::rc::Rc;
    use std::time::Instant;
    use winit::application::ApplicationHandler;
    use winit::dpi::LogicalSize;
    use winit::event::{ElementState, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::keyboard::{Key, NamedKey};
    use winit::window::{Window, WindowId};

    struct DesktopRunner {
        app: GuiApp,
        canvas: Canvas,
        window: Option<Rc<Window>>,
        surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
        last_frame: Instant,
    }

    impl ApplicationHandler for DesktopRunner {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let attrs = Window::default_attributes()
                .with_title("LogForge-SIEM")
                .with_inner_size(LogicalSize::new(1280.0, 800.0));
            if let Ok(win) = event_loop.create_window(attrs) {
                let rc_win = Rc::new(win);
                if let Ok(ctx) = softbuffer::Context::new(Rc::clone(&rc_win)) {
                    if let Ok(surf) = softbuffer::Surface::new(&ctx, Rc::clone(&rc_win)) {
                        self.surface = Some(surf);
                    }
                }
                self.window = Some(rc_win);
            }
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            _id: WindowId,
            event: WindowEvent,
        ) {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Resized(size) => {
                    let w = size.width.max(320);
                    let h = size.height.max(240);
                    self.canvas.resize(w, h, self.app.theme.base);
                    if let Some(surf) = &mut self.surface {
                        if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
                            let _ = surf.resize(nw, nh);
                        }
                    }
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::DroppedFile(path) => {
                    self.app.handle_dropped_file(&path);
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::KeyboardInput { event: key_ev, .. }
                    if key_ev.state == ElementState::Pressed =>
                {
                    match &key_ev.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.app.command_palette_open = false;
                            self.app.pending_external_url = None;
                        }
                        Key::Named(NamedKey::F1) => self.app.select_screen("about"),
                        Key::Named(NamedKey::ArrowDown) => {
                            if self.app.command_palette_open {
                                self.app.command_selected =
                                    (self.app.command_selected + 1).min(NAV_ITEMS.len() - 1);
                            } else {
                                self.app.table.selected_row =
                                    self.app.table.selected_row.saturating_add(1);
                            }
                        }
                        Key::Named(NamedKey::ArrowUp) => {
                            if self.app.command_palette_open {
                                self.app.command_selected =
                                    self.app.command_selected.saturating_sub(1);
                            } else {
                                self.app.table.selected_row =
                                    self.app.table.selected_row.saturating_sub(1);
                            }
                        }
                        Key::Named(NamedKey::Enter) if self.app.command_palette_open => {
                            let idx = self.app.command_selected.min(NAV_ITEMS.len() - 1);
                            self.app.select_screen(NAV_ITEMS[idx].id);
                            self.app.command_palette_open = false;
                        }
                        Key::Character(ch) => {
                            if ch.as_str() == "[" {
                                self.app.toggle_rail();
                            } else if ch.eq_ignore_ascii_case("k") && !self.app.search_editing {
                                self.app.command_palette_open = !self.app.command_palette_open;
                            }
                        }
                        _ => {}
                    }
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let dt_ms = (now - self.last_frame).as_secs_f32() * 1000.0;
                    self.last_frame = now;
                    self.app.render_frame(&mut self.canvas, dt_ms);

                    if let Some(surf) = &mut self.surface {
                        if let Ok(mut buffer) = surf.buffer_mut() {
                            let src = self.canvas.pixels();
                            let len = buffer.len().min(src.len());
                            buffer[..len].copy_from_slice(&src[..len]);
                            let _ = buffer.present();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let event_loop = EventLoop::new().map_err(|e| {
        LogforgeError::storage(
            format!("unable to initialize desktop display server: {e}"),
            "Use `logforge tui` or `logforge <command>` on headless machines without X11/Wayland.",
        )
    })?;
    let app = GuiApp::new(service, 1280)?;
    let canvas = Canvas::new(1280, 800, app.theme.base);
    let mut runner = DesktopRunner {
        app,
        canvas,
        window: None,
        surface: None,
        last_frame: Instant::now(),
    };
    event_loop.run_app(&mut runner).map_err(|e| {
        LogforgeError::storage(
            format!("desktop event loop exited with error: {e}"),
            "Use `logforge tui` in terminal sessions.",
        )
    })
}

#[cfg(not(feature = "desktop-window"))]
pub fn run_desktop_gui(_service: LogforgeService) -> Result<()> {
    Err(LogforgeError::validation(
        "gui",
        "binary was built without the desktop-window feature",
        "Rebuild with default features or run `logforge tui`.",
    ))
}
