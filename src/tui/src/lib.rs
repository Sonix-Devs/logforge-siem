//! Full-screen keyboard-first Terminal UI (`src/tui`).
//!
//! Uses `crossterm` solely for raw terminal input/output and cell positioning; every layout,
//! collapsible navigation rail, table, bar chart, command palette, ANSI/16-colour/`NO_COLOR`/monochrome
//! theme mapper, and screen state is built directly in LogForge-SIEM over `logforge-service`.

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event as TermEvent, KeyCode, KeyModifiers},
    execute, queue,
    style::{
        Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
    },
    terminal::{
        disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use logforge_core::*;
use logforge_report::ExportFormat;
use logforge_service::LogforgeService;
use logforge_ui::{ThemeTokens, NAV_ITEMS};
use std::io::{stdout, Write};
use std::time::Duration;

/// Capability list supported by the Terminal UI (verified in the capability matrix test).
pub const TUI_CAPABILITIES: &[&str] = &[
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
];

/// Terminal colour rendering mode (`NO_COLOR`, monochrome, 16-colour ANSI, or RGB truecolour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalColorMode {
    TrueColor,
    Ansi16,
    Monochrome,
}

impl TerminalColorMode {
    pub fn from_env(force_mono: bool) -> Self {
        if force_mono || std::env::var_os("NO_COLOR").is_some() {
            return Self::Monochrome;
        }
        if std::env::var("COLORTERM")
            .map(|v| v.contains("truecolor") || v.contains("24bit"))
            .unwrap_or(false)
        {
            Self::TrueColor
        } else {
            Self::Ansi16
        }
    }
}

/// Cell in our custom terminal screen buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermCell {
    pub ch: char,
    pub bold: bool,
    pub reverse: bool,
}

impl Default for TermCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            bold: false,
            reverse: false,
        }
    }
}

/// Headless-testable full-screen Terminal UI state machine.
pub struct TuiApp {
    pub service: LogforgeService,
    pub rail_expanded: bool,
    pub selected_nav: usize,
    pub selected_row: usize,
    pub search_query: String,
    pub editing_query: bool,
    pub palette_open: bool,
    pub palette_filter: String,
    pub color_mode: TerminalColorMode,
    pub status_line: String,
    pub should_quit: bool,
}

impl TuiApp {
    pub fn new(service: LogforgeService, force_mono: bool) -> Result<Self> {
        let cfg = service.get_config()?;
        let selected_nav = NAV_ITEMS
            .iter()
            .position(|n| n.id == cfg.last_screen)
            .unwrap_or(0);
        Ok(Self {
            service,
            rail_expanded: cfg.rail_expanded,
            selected_nav,
            selected_row: 0,
            search_query: "*".to_string(),
            editing_query: false,
            palette_open: false,
            palette_filter: String::new(),
            color_mode: TerminalColorMode::from_env(force_mono),
            status_line: "Ctrl+K Palette | [ Toggle Rail | / Search | a Ack Alert | q Quit"
                .to_string(),
            should_quit: false,
        })
    }

    pub fn active_screen(&self) -> &'static str {
        NAV_ITEMS[self.selected_nav].id
    }

    pub fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('k' | 'K')) {
            self.palette_open = !self.palette_open;
            self.palette_filter.clear();
            return;
        }
        if self.editing_query {
            match code {
                KeyCode::Esc | KeyCode::Enter => self.editing_query = false,
                KeyCode::Backspace => {
                    self.search_query.pop();
                }
                KeyCode::Char(c) => self.search_query.push(c),
                _ => {}
            }
            return;
        }
        if self.palette_open {
            match code {
                KeyCode::Esc => self.palette_open = false,
                KeyCode::Enter => {
                    if let Some((idx, _)) = NAV_ITEMS.iter().enumerate().find(|(_, item)| {
                        self.palette_filter.is_empty()
                            || item
                                .label
                                .to_ascii_lowercase()
                                .contains(&self.palette_filter.to_ascii_lowercase())
                    }) {
                        self.selected_nav = idx;
                        self.selected_row = 0;
                    }
                    self.palette_open = false;
                }
                KeyCode::Backspace => {
                    self.palette_filter.pop();
                }
                KeyCode::Char(c) => self.palette_filter.push(c),
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('[') => self.rail_expanded = !self.rail_expanded,
            KeyCode::Char('/') => {
                self.selected_nav = 1;
                self.editing_query = true;
            }
            KeyCode::Tab | KeyCode::Char('J') => {
                self.selected_nav = (self.selected_nav + 1) % NAV_ITEMS.len();
                self.selected_row = 0;
            }
            KeyCode::BackTab | KeyCode::Char('K') => {
                self.selected_nav = (self.selected_nav + NAV_ITEMS.len() - 1) % NAV_ITEMS.len();
                self.selected_row = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected_row = self.selected_row.saturating_add(1);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected_row = self.selected_row.saturating_sub(1);
            }
            KeyCode::Char('a') if self.active_screen() == "alerts" => {
                if let Ok(alerts) = self.service.list_alerts(None) {
                    if let Some(a) = alerts.get(self.selected_row) {
                        let _ = self.service.acknowledge_alerts("tui", &[a.id]);
                        self.status_line = format!("Acknowledged alert #{}", a.id);
                    }
                }
            }
            KeyCode::Char('d') if self.active_screen() == "overview" => {
                if let Ok(sum) = self.service.load_demo_data("tui") {
                    self.status_line = format!(
                        "Loaded demo data: {} events, {} alerts",
                        sum.inserted_events, sum.alerts_raised
                    );
                }
            }
            _ => {}
        }
    }

    /// Renders the full-screen TUI frame into plain lines (suitable both for headless snapshot assertions and terminal output).
    pub fn render_lines(&self, cols: u16, rows: u16) -> Vec<String> {
        let width = cols.max(60) as usize;
        let height = rows.max(20) as usize;
        let rail_w = if self.rail_expanded { 24 } else { 8 };
        let body_w = width.saturating_sub(rail_w + 1);

        let ov = self.service.overview().ok();
        let open_alerts = ov.as_ref().map(|o| o.open_alerts).unwrap_or(0);
        let unread_notifs = ov.as_ref().map(|o| o.unread_notifications).unwrap_or(0);

        let mut right_lines = self.build_screen_lines(body_w);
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

    fn build_screen_lines(&self, _width: usize) -> Vec<String> {
        let mut out = Vec::new();
        match self.active_screen() {
            "overview" => match self.service.overview() {
                Ok(ov) if ov.total_events == 0 => {
                    out.push("Nothing ingested yet. Press 'd' to load synthetic demo data or run `logforge demo load`.".to_string());
                }
                Ok(ov) => {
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
                    for h in ov.top_hosts {
                        let bar = "#".repeat((h.count as usize).min(24));
                        out.push(format!("  {:<18} {:>6} {}", h.value, h.count, bar));
                    }
                }
                Err(e) => out.push(format!("Error: {e} ({})", e.fix_hint())),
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
                for q in self.service.list_saved_queries().unwrap_or_default() {
                    out.push(format!(
                        "{:<30} runs={:<4} query={}",
                        q.name, q.run_count, q.query_text
                    ));
                }
            }
            "sources" => {
                for s in self.service.list_sources().unwrap_or_default() {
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
                out.push(format!("ATT&CK Techniques Covered: {}", cov.len()));
                for r in self.service.list_rules().unwrap_or_default() {
                    out.push(format!(
                        "#{:<3} {} {:<34} [{}] enabled={}",
                        r.id,
                        r.severity.icon_glyph(),
                        r.name,
                        r.logic.kind_name(),
                        r.enabled
                    ));
                }
            }
            "alerts" => {
                for (i, a) in self
                    .service
                    .list_alerts(None)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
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
            "cases" => {
                for c in self.service.list_cases().unwrap_or_default() {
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
            "dashboards" => {
                for d in self.service.list_dashboards().unwrap_or_default() {
                    out.push(format!(
                        "{:<28} ({} panels) - {}",
                        d.name,
                        d.panels.len(),
                        d.description
                    ));
                }
            }
            "retention" => {
                if let Ok(b) = self.service.storage_breakdown() {
                    out.push(format!(
                        "Database: {} bytes | Events: {} | Malformed: {}",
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
                for n in self.service.list_notifications(false).unwrap_or_default() {
                    out.push(format!(
                        "{} {} [read={}] {}",
                        n.created_at.format("%H:%M:%S"),
                        n.severity.icon_glyph(),
                        n.read,
                        n.summary
                    ));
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

/// Runs the interactive full-screen Terminal UI loop.
pub fn run_tui(service: LogforgeService, monochrome: bool) -> Result<()> {
    let mut app = TuiApp::new(service, monochrome)?;
    let cfg = app.service.get_config()?;
    let theme = ThemeTokens::from_choice(cfg.theme);

    enable_raw_mode().map_err(|e| LogforgeError::io("tty", &e))?;
    let mut out = stdout();
    let _ = execute!(out, EnterAlternateScreen, Hide);

    let loop_res = (|| -> Result<()> {
        while !app.should_quit {
            let (cols, rows) = crossterm::terminal::size().unwrap_or((100, 30));
            let lines = app.render_lines(cols, rows);

            queue!(out, MoveTo(0, 0), Clear(ClearType::All))
                .map_err(|e| LogforgeError::io("tty", &e))?;
            apply_theme_colors(&mut out, app.color_mode, &theme);

            for (idx, line) in lines.iter().enumerate() {
                queue!(out, MoveTo(0, idx as u16)).map_err(|e| LogforgeError::io("tty", &e))?;
                if idx == 0 {
                    let _ = queue!(out, SetAttribute(Attribute::Bold));
                }
                queue!(out, Print(line)).map_err(|e| LogforgeError::io("tty", &e))?;
                if idx == 0 {
                    let _ = queue!(out, SetAttribute(Attribute::NormalIntensity));
                }
            }
            out.flush().map_err(|e| LogforgeError::io("tty", &e))?;

            if event::poll(Duration::from_millis(120)).map_err(|e| LogforgeError::io("tty", &e))? {
                if let TermEvent::Key(key) =
                    event::read().map_err(|e| LogforgeError::io("tty", &e))?
                {
                    app.handle_key(key.code, key.modifiers);
                }
            }
        }
        Ok(())
    })();

    let _ = execute!(out, ResetColor, Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
    loop_res
}

fn apply_theme_colors(out: &mut impl Write, mode: TerminalColorMode, theme: &ThemeTokens) {
    match mode {
        TerminalColorMode::Monochrome => {
            let _ = queue!(out, ResetColor);
        }
        TerminalColorMode::Ansi16 => {
            let (fg, bg) = if theme.is_dark {
                (Color::White, Color::Black)
            } else {
                (Color::Black, Color::White)
            };
            let _ = queue!(out, SetForegroundColor(fg), SetBackgroundColor(bg));
        }
        TerminalColorMode::TrueColor => {
            let fg = Color::Rgb {
                r: theme.text_on_base.r,
                g: theme.text_on_base.g,
                b: theme.text_on_base.b,
            };
            let bg = Color::Rgb {
                r: theme.base.r,
                g: theme.base.g,
                b: theme.base.b,
            };
            let _ = queue!(out, SetForegroundColor(fg), SetBackgroundColor(bg));
        }
    }
}

fn pad_or_trunc(s: &str, width: usize) -> String {
    let mut out: String = s.chars().take(width).collect();
    let count = out.chars().count();
    if count < width {
        out.push_str(&" ".repeat(width - count));
    }
    out
}
