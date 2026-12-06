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
use std::cell::RefCell;
use std::io::{stdout, Write};
use std::time::{Duration, Instant};

mod runner;
mod screens;

pub use crossterm::event::{KeyCode as InputKey, KeyModifiers as InputModifiers};
pub use runner::{render_frames_headless, run_tui};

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
    overview_cache: RefCell<Option<(Instant, logforge_service::ServiceOverview)>>,
}

const OVERVIEW_TTL: Duration = Duration::from_secs(1);

impl TuiApp {
    pub fn cached_overview(&self) -> Option<logforge_service::ServiceOverview> {
        let mut slot = self.overview_cache.borrow_mut();
        if let Some((at, snapshot)) = slot.as_ref() {
            if at.elapsed() < OVERVIEW_TTL {
                return Some(snapshot.clone());
            }
        }
        match self.service.overview() {
            Ok(snapshot) => {
                *slot = Some((Instant::now(), snapshot.clone()));
                Some(snapshot)
            }
            Err(_) => None,
        }
    }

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
            overview_cache: RefCell::new(None),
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
            KeyCode::Char('I') => {
                // Keep the TUI and the GUI on the same stored setting.
                if let Ok(mut cfg) = self.service.get_config() {
                    cfg.icons.mode = match cfg.icons.mode {
                        IconColorMode::Monochrome => IconColorMode::Colourful,
                        IconColorMode::Colourful => IconColorMode::Monochrome,
                    };
                    let label = cfg.icons.mode.as_str();
                    match self.service.update_config("tui", cfg) {
                        Ok(_) => self.status_line = format!("Icon colours: {label}"),
                        Err(e) => self.status_line = format!("Could not save icon mode: {e}"),
                    }
                }
            }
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
            KeyCode::Char('c') if self.active_screen() == "alerts" => {
                if let Ok(alerts) = self.service.list_alerts(None) {
                    if let Some(a) = alerts.get(self.selected_row) {
                        let _ = self.service.close_alerts("tui", &[a.id], "closed from tui");
                        self.status_line = format!("Closed alert #{}", a.id);
                    }
                }
            }
            KeyCode::Char('m') if self.active_screen() == "notifications" => {
                if let Ok(items) = self.service.list_notifications(false) {
                    if let Some(n) = items.get(self.selected_row) {
                        let _ = self.service.mark_notification_read(n.id);
                        self.status_line = format!("Marked notification #{} read", n.id);
                    }
                }
            }
            KeyCode::Char('r') if self.active_screen() == "saved_queries" => {
                if let Ok(queries) = self.service.list_saved_queries() {
                    if let Some(q) = queries.get(self.selected_row) {
                        self.search_query = q.query_text.clone();
                        self.selected_nav = 1;
                        self.selected_row = 0;
                        self.status_line = format!("Running saved query '{}'", q.name);
                    }
                }
            }
            KeyCode::Char('t') if self.active_screen() == "detections" => {
                if let Ok(rules) = self.service.list_rules() {
                    if let Some(r) = rules.get(self.selected_row) {
                        let next_enabled = !r.enabled;
                        let _ = self.service.set_rule_enabled("tui", r.id, next_enabled);
                        self.status_line = format!("Rule #{} enabled={}", r.id, next_enabled);
                    }
                }
            }
            KeyCode::Char('x') if self.active_screen() == "retention" => {
                if let Ok(rep) = self.service.run_retention("tui", true) {
                    self.status_line = format!(
                        "Retention dry-run: {} events ({} bytes)",
                        rep.event_ids.len(),
                        rep.estimated_bytes_freed
                    );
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
}
