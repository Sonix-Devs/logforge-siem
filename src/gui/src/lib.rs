use logforge_core::*;
use logforge_report::{render_case_report, ExportFormat};
use logforge_service::LogforgeService;
use logforge_ui::*;
use std::path::Path;

const OFFLINE_USAGE_DOC: &str = include_str!("../../../docs/USAGE.md");
const BRAND_LOGO_PNG: &[u8] = include_bytes!("../../../assets/brand/sonix-devs.png");

pub const SETTINGS_SECTIONS: &[&str] = &[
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

mod screens_intake;
mod screens_ops;
mod window;

pub use window::{decode_png_rgba, run_desktop_gui};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableExport {
    Csv,
    Json,
}

impl TableExport {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTarget {
    Search,
    SettingsFilter,
    AboutSearch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAction {
    Theme(ThemeChoice),
    IconMode(IconColorMode),
    IconColour(String),
    IconReset,
    Section(String),
    PreviewBanner,
    ToggleColumn(usize),
}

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
    pub about_search: String,
    pub settings_section: usize,
    pub settings_search: String,
    pub edit_target: Option<EditTarget>,
    pub column_chooser_open: bool,
    pub external_url_dialog: Option<(String, String)>,
    pub undo_stack: Vec<(String, String)>,
    pub status_banner: String,
    pub toast: Option<([String; 2], Severity, u32)>,
    pub resize_drag: Option<(usize, i32)>,
    pub last_pointer: (i32, i32),
    pub focus_regions: std::cell::RefCell<Vec<(&'static str, Rect)>>,
    pub settings_actions: std::cell::RefCell<Vec<(SettingsAction, Rect)>>,
    brand_logo: Option<(u32, u32, Vec<u8>)>,
}

impl GuiApp {
    pub fn new(service: LogforgeService, width: u32) -> Result<Self> {
        let config = service.get_config()?;
        let theme = ThemeTokens::from_choice(config.theme);
        let mut rail = NavRailState::new(config.rail_expanded, &config.last_screen, width);
        rail.icons = config.icons.clone();
        let table = DataTableState::new(default_columns());
        let brand_logo = decode_png_rgba(BRAND_LOGO_PNG);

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
            about_search: String::new(),
            settings_section: 0,
            settings_search: String::new(),
            edit_target: None,
            column_chooser_open: false,
            external_url_dialog: None,
            undo_stack: Vec::new(),
            status_banner: "Ready (offline SQLite WAL mode)".to_string(),
            toast: None,
            resize_drag: None,
            last_pointer: (0, 0),
            focus_regions: std::cell::RefCell::new(Vec::new()),
            settings_actions: std::cell::RefCell::new(Vec::new()),
            brand_logo,
        })
    }

    pub fn column_chooser_entries(&self) -> Vec<(usize, String, bool)> {
        self.table
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| (i, c.title.clone(), c.visible))
            .collect()
    }

    pub fn move_column(&mut self, col_idx: usize, delta: i32) -> bool {
        let len = self.table.columns.len();
        if col_idx >= len || len < 2 {
            return false;
        }
        let target = col_idx as i32 + delta;
        if target < 0 || target as usize >= len {
            return false;
        }
        let target = target as usize;
        let prev = format!("{col_idx}:{target}");
        self.table.swap_columns(col_idx, target);
        self.undo_stack.push(("columns".to_string(), prev));
        self.status_banner = format!(
            "Moved {} to position {}",
            self.table.columns[target].title,
            target + 1
        );
        true
    }

    pub fn toggle_column(&mut self, col_idx: usize) {
        self.table.toggle_column_visible(col_idx);
        let visible = self.table.columns.iter().filter(|c| c.visible).count();
        let hidden = self.table.columns.len() - visible;
        self.status_banner = if hidden == 0 {
            "Every column is shown".to_string()
        } else {
            format!("{visible} columns shown, {hidden} hidden")
        };
    }

    pub fn command_matches(&self) -> Vec<&'static str> {
        let needle = self.command_query.to_ascii_lowercase();
        NAV_ITEMS
            .iter()
            .filter(|item| {
                needle.is_empty()
                    || item.label.to_ascii_lowercase().contains(&needle)
                    || item.id.contains(&needle)
            })
            .map(|item| item.id)
            .collect()
    }

    pub fn active_screen(&self) -> &'static str {
        self.rail.current_item().id
    }

    pub fn register_focus_region(&self, name: &'static str, rect: Rect) {
        self.focus_regions.borrow_mut().push((name, rect));
    }

    pub fn begin_frame_regions(&self) {
        self.focus_regions.borrow_mut().clear();
        self.settings_actions.borrow_mut().clear();
    }

    pub fn focus_at(&self, x: i32, y: i32) -> Option<&'static str> {
        self.focus_regions
            .borrow()
            .iter()
            .rev()
            .find_map(|(name, rect)| rect.contains(x, y).then_some(*name))
    }

    pub fn press_at(&mut self, x: i32, y: i32) {
        let action = self
            .settings_actions
            .borrow()
            .iter()
            .rev()
            .find_map(|(action, rect)| rect.contains(x, y).then(|| action.clone()));
        if let Some(action) = action {
            self.apply_settings_action(action);
            return;
        }
        let target = match self.focus_at(x, y) {
            Some("search") => Some(EditTarget::Search),
            Some("settings_filter") => Some(EditTarget::SettingsFilter),
            Some("about_search") => Some(EditTarget::AboutSearch),
            _ => None,
        };
        if let Some(target) = target {
            self.begin_edit(target);
            return;
        }
        self.end_edit();
        let bounds = self.table.last_bounds();
        let row_count = DataTableState::visible_row_count(bounds);
        if let Some(column) = self
            .table
            .column_edge_at(bounds, x, y, self.theme.radius_px.max(4))
        {
            self.resize_drag = Some((column, x));
            return;
        }
        if let Some(column) = self
            .table
            .column_geometry(bounds)
            .into_iter()
            .find_map(|(idx, rect)| (rect.contains(x, y) && x < rect.x + rect.w - 6).then_some(idx))
        {
            let prev = format!("{}:{}", self.table.sort_column, self.table.sort_ascending);
            self.table.toggle_sort(column);
            self.undo_stack.push(("sort".to_string(), prev));
            let title = self
                .table
                .columns
                .get(column)
                .map(|c| c.title.clone())
                .unwrap_or_default();
            self.status_banner = format!(
                "Sorted by {title}, {}",
                if self.table.sort_ascending {
                    "ascending"
                } else {
                    "descending"
                }
            );
            return;
        }
        if let Some(row) = self.table.row_at(bounds, x, y, row_count) {
            self.table.selected_row = row;
            self.status_banner = format!("Selected row {}", row + 1);
        }
    }

    pub fn drag_to(&mut self, x: i32) {
        if let Some((column, last_x)) = self.resize_drag {
            let delta = x - last_x;
            if delta != 0 {
                self.table.resize_column(column, delta);
                self.resize_drag = Some((column, x));
            }
        }
    }

    pub fn release_at(&mut self) {
        self.resize_drag = None;
    }

    pub fn toggle_selection_at(&mut self, x: i32, y: i32) {
        let bounds = self.table.last_bounds();
        let row_count = DataTableState::visible_row_count(bounds);
        if let Some(row) = self.table.row_at(bounds, x, y, row_count) {
            self.table.toggle_row_selection(row);
            self.status_banner = format!("{} rows selected", self.table.multi_selected.len());
        }
    }

    pub fn scroll_rows_at(&mut self, x: i32, y: i32, direction: i32) {
        let bounds = self.table.last_bounds();
        if !bounds.contains(x, y) {
            return;
        }
        let step = direction.unsigned_abs() as usize;
        if direction > 0 {
            self.table.scroll_row = self.table.scroll_row.saturating_add(step);
        } else {
            self.table.scroll_row = self.table.scroll_row.saturating_sub(step);
        }
    }

    pub fn select_screen(&mut self, id: &str) {
        let prev = self.active_screen().to_string();
        if prev != id {
            self.undo_stack.push(("screen".to_string(), prev));
        }
        self.rail.select_by_id(id, self.config.reduced_motion);
        self.config.last_screen = id.to_string();
        let _ = self.service.update_config("gui", self.config.clone());
        self.table.selected_row = 0;
        self.table.scroll_row = 0;
    }

    pub fn apply_pivot_filter(&mut self, clause: String) {
        let prev = self.search_input.clone();
        self.undo_stack.push(("search".to_string(), prev));
        self.search_input =
            if self.search_input.trim() == "*" || self.search_input.trim().is_empty() {
                clause
            } else {
                format!("({}) AND {clause}", self.search_input)
            };
        self.status_banner = format!("Applied filter: {}", self.search_input);
    }

    pub fn copy_text(&self) -> Option<String> {
        if !self.search_editing {
            return None;
        }
        Some(self.search_input.clone())
    }

    pub fn copy_rows(&self) -> Option<String> {
        if self.edit_target.is_some() {
            return None;
        }
        self.table.copy_selection()
    }

    pub fn export_view(&mut self, format: TableExport) -> std::result::Result<String, String> {
        let text = match format {
            TableExport::Csv => self.table.view_as_csv(),
            TableExport::Json => self.table.view_as_json(),
        };
        if text.trim().is_empty() {
            return Err("There are no rows on this screen to export.".to_string());
        }
        let dir = std::env::temp_dir().join("logforge-exports");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let name = format!(
            "{}-{}.{}",
            self.active_screen(),
            chrono::Utc::now().format("%Y%m%d-%H%M%S"),
            format.extension()
        );
        let path = dir.join(name);
        std::fs::write(&path, &text).map_err(|e| format!("Could not write the export: {e}"))?;
        let shown = self.table.rows.borrow().len();
        self.status_banner = if self.table.rows_truncated.get() {
            format!("Exported the first {shown} rows to {}", path.display())
        } else {
            format!("Exported {shown} rows to {}", path.display())
        };
        Ok(path.display().to_string())
    }

    pub fn type_char(&mut self, ch: char) {
        if ch.is_control() {
            return;
        }
        let Some(target) = self.edit_target else {
            return;
        };
        let field = match target {
            EditTarget::Search => &mut self.search_input,
            EditTarget::SettingsFilter => &mut self.settings_search,
            EditTarget::AboutSearch => &mut self.about_search,
        };
        if field.chars().count() >= 4096 {
            self.status_banner = "This field is at the 4096 character limit".to_string();
            return;
        }
        field.push(ch);
    }

    pub fn begin_edit(&mut self, target: EditTarget) {
        self.edit_target = Some(target);
        self.search_editing = target == EditTarget::Search;
        if self.search_editing && self.active_screen() != "search" {
            self.select_screen("search");
        }
        self.status_banner = match target {
            EditTarget::Search => "Search focused".to_string(),
            EditTarget::SettingsFilter => "Settings filter focused".to_string(),
            EditTarget::AboutSearch => "Guide search focused".to_string(),
        };
    }

    pub fn end_edit(&mut self) {
        self.edit_target = None;
        self.search_editing = false;
    }

    pub fn backspace(&mut self) {
        let Some(target) = self.edit_target else {
            return;
        };
        let field = match target {
            EditTarget::Search => &mut self.search_input,
            EditTarget::SettingsFilter => &mut self.settings_search,
            EditTarget::AboutSearch => &mut self.about_search,
        };
        field.pop();
    }

    pub fn begin_search(&mut self) {
        if self.active_screen() != "search" {
            self.select_screen("search");
        }
        self.begin_edit(EditTarget::Search);
    }

    pub fn commit_search(&mut self) {
        if !self.search_editing {
            return;
        }
        self.end_edit();
        if self.search_input.trim().is_empty() {
            self.search_input = "*".to_string();
        }
        self.status_banner = format!("Searching for {}", self.search_input);
    }

    pub fn paste_text(&mut self, text: &str) {
        if !self.search_editing {
            return;
        }
        let cleaned: String = text
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .map(|c| if c == '\t' { ' ' } else { c })
            .take(4096)
            .collect();
        if cleaned.is_empty() {
            return;
        }
        self.search_input.push_str(&cleaned);
        self.status_banner = format!("Pasted {} characters", cleaned.chars().count());
    }

    pub fn cut_text(&mut self) -> Option<String> {
        let taken = self.copy_text()?;
        self.search_input.clear();
        self.status_banner = "Search cleared".to_string();
        Some(taken)
    }

    pub fn undo_last(&mut self) -> bool {
        let Some((kind, prev)) = self.undo_stack.pop() else {
            self.status_banner = "Nothing to undo".to_string();
            return false;
        };
        match kind.as_str() {
            "search" => {
                self.search_input = prev;
                self.status_banner = format!("Restored query: {}", self.search_input);
                true
            }
            "screen" => {
                self.rail.select_by_id(&prev, self.config.reduced_motion);
                self.status_banner = format!("Returned to {prev}");
                true
            }
            "columns" => {
                if let Some((a, b)) = prev.split_once(':') {
                    if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) {
                        self.table.swap_columns(a, b);
                        self.status_banner = "Column order restored".to_string();
                        return true;
                    }
                }
                false
            }
            "sort" => {
                let (col, dir) = prev.split_once(':').unwrap_or(("0", "true"));
                self.table.sort_column = col.parse().unwrap_or(0);
                self.table.sort_ascending = dir != "false";
                self.status_banner = "Sort order restored".to_string();
                true
            }
            _ => false,
        }
    }

    pub fn apply_settings_action(&mut self, action: SettingsAction) {
        match action {
            SettingsAction::PreviewBanner => {
                self.send_preview_banner();
                return;
            }
            SettingsAction::Theme(choice) => {
                self.config.theme = choice;
                self.sync_theme();
            }
            SettingsAction::IconMode(mode) => self.config.icons.mode = mode,
            SettingsAction::IconColour(category) => {
                let next = Self::next_icon_colour(&category, &self.theme, &self.config.icons);
                self.config.icons.set(&category, &next);
            }
            SettingsAction::IconReset => self.config.icons.overrides.clear(),
            SettingsAction::ToggleColumn(idx) => {
                self.toggle_column(idx);
                return;
            }
            SettingsAction::Section(name) => {
                if let Some(idx) = SETTINGS_SECTIONS.iter().position(|s| *s == name) {
                    self.settings_section = idx;
                }
            }
        }
        self.sync_theme();
        self.rail.icons = self.config.icons.clone();
        match self.service.update_config("gui", self.config.clone()) {
            Ok(saved) => {
                self.config = saved;
                self.status_banner = "Appearance saved".to_string();
            }
            Err(e) => self.status_banner = format!("Could not save appearance: {e}"),
        }
    }

    pub fn send_preview_banner(&mut self) {
        let newest = self.service.list_notifications(false).unwrap_or_default();
        let (text, severity, desktop) = match newest.into_iter().next() {
            Some(item) => {
                let (title, summary) = logforge_notify::sanitize_notification_text(
                    &item.event_kind,
                    item.severity,
                    &item.title,
                    Some(item.id),
                );
                let desktop = logforge_notify::dispatch_desktop_banner(&item);
                ([title, summary], item.severity, desktop)
            }
            None => (
                [
                    "LogForge-SIEM".to_string(),
                    "No notifications have been recorded yet.".to_string(),
                ],
                Severity::Informational,
                false,
            ),
        };
        self.status_banner = if desktop {
            "Desktop banner sent".to_string()
        } else {
            "No desktop notifier here, so it is shown in the window".to_string()
        };
        self.toast = Some((text, severity, 240));
    }

    fn next_icon_colour(category: &str, theme: &ThemeTokens, icons: &IconColors) -> String {
        let catalogue = if theme.is_dark {
            &IconColorDefaults::DARK
        } else {
            &IconColorDefaults::LIGHT
        };
        let current = icon_color(category, theme, icons).to_hex();
        let at = catalogue
            .iter()
            .position(|(_, hex)| hex.eq_ignore_ascii_case(&current))
            .unwrap_or(0);
        catalogue[(at + 1) % catalogue.len()].1.to_string()
    }

    pub fn sync_theme(&mut self) {
        self.theme = ThemeTokens::from_choice(self.config.theme);
    }

    pub fn sync_appearance(&mut self) {
        self.theme = ThemeTokens::from_choice(self.config.theme);
        self.rail.icons = self.config.icons.clone();
    }

    pub fn toggle_rail(&mut self) {
        self.rail.toggle(self.config.reduced_motion);
        self.config.rail_expanded = self.rail.expanded;
        let _ = self.service.update_config("gui", self.config.clone());
    }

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

    pub fn request_github_link(&mut self, is_bug_report: bool) {
        if is_bug_report {
            let preview = match self.service.doctor() {
                Ok(doc) => format!(
                    "Version={} OS={} Arch={} ListenersOff={}",
                    doc.version, doc.os, doc.arch, !doc.network_listeners_active
                ),
                Err(_) => "Diagnostics unavailable".to_string(),
            };
            self.external_url_dialog = Some((
                "https://github.com/Sonix-Devs/logforge-siem/issues/new/choose".to_string(),
                format!("Sanitized preview included: {preview}"),
            ));
        } else {
            self.external_url_dialog = Some((
                "https://github.com/Sonix-Devs/logforge-siem".to_string(),
                "Opens repository page in default browser only if confirmed.".to_string(),
            ));
        }
    }

    pub fn render_frame(&mut self, canvas: &mut Canvas, dt_ms: f32) {
        self.rail.tick(dt_ms, self.config.reduced_motion);
        if let Some((_, _, frames)) = &mut self.toast {
            let step = if dt_ms.is_finite() && dt_ms > 0.0 {
                dt_ms.min(1000.0) as u32
            } else {
                0
            };
            *frames = frames.saturating_sub(step);
        }
        if matches!(&self.toast, Some((_, _, 0))) {
            self.toast = None;
        }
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
            let entries: Vec<(&str, &str)> = self
                .command_matches()
                .into_iter()
                .filter_map(|id| NAV_ITEMS.iter().find(|n| n.id == id))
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

        if self.column_chooser_open {
            let entries = self.column_chooser_entries();
            let h = entries.len() as i32 * 26 + 52;
            let panel = Rect::new(win_w - 300, 60, 268, h);
            canvas.fill_rounded_rect(panel, 8, self.theme.raised);
            canvas.stroke_rounded_rect(panel, 8, self.theme.border);
            canvas.draw_text(
                panel.x + 14,
                panel.y + 14,
                "Columns",
                self.theme.text_on_surface,
                1,
            );
            for (n, (idx, title, visible)) in entries.iter().enumerate() {
                let row = Rect::new(panel.x + 10, panel.y + 36 + n as i32 * 26, 248, 24);
                draw_checkbox(canvas, row.x, row.y, title, *visible, false, &self.theme);
                self.settings_actions
                    .borrow_mut()
                    .push((SettingsAction::ToggleColumn(*idx), row));
            }
        }

        if let Some(([title, summary], severity, _frames)) = &self.toast {
            draw_toast(
                canvas,
                win_w - 596,
                win_h - 60,
                &format!("{title}: {summary}"),
                *severity,
                &self.theme,
            );
        }

        if let Some((url, preview)) = &self.external_url_dialog {
            let dlg = Rect::new((win_w - 560) / 2, (win_h - 180) / 2, 560, 180);
            canvas.fill_rounded_rect(dlg, 10, self.theme.raised);
            canvas.stroke_rounded_rect(dlg, 10, self.theme.primary);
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
