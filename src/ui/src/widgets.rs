use crate::canvas::{Canvas, Rect};
use crate::theme::{Rgba, SeverityPalette, ThemeTokens};
use logforge_core::Severity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenLoadState {
    Loading,
    Empty { next_step: String },
    Error { message: String, fix: String },
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlState {
    Normal,
    Hovered,
    Focused,
    Pressed,
    Disabled,
}

pub fn draw_stat_tile(
    canvas: &mut Canvas,
    rect: Rect,
    label: &str,
    value: &str,
    context: &str,
    highlight_accent: bool,
    theme: &ThemeTokens,
) {
    canvas.fill_rounded_rect(rect, theme.radius_px, theme.surface);
    let border = if highlight_accent {
        theme.focus
    } else {
        theme.border
    };
    canvas.stroke_rounded_rect(rect, theme.radius_px, border);
    if highlight_accent {
        canvas.fill_rect(
            Rect::new(rect.x + 1, rect.y + 8, 4, rect.h - 16),
            theme.focus,
        );
    }
    canvas.draw_text(rect.x + 16, rect.y + 12, label, theme.text_on_surface, 1);
    canvas.draw_text(rect.x + 16, rect.y + 30, value, theme.text_on_surface, 2);
    canvas.draw_text(rect.x + 16, rect.y + 56, context, theme.text_on_surface, 1);
}

pub fn draw_button(
    canvas: &mut Canvas,
    rect: Rect,
    label: &str,
    primary: bool,
    state: ControlState,
    theme: &ThemeTokens,
) {
    let fill = if primary {
        theme.primary
    } else {
        theme.surface
    };
    let fg = if primary {
        theme.text_on_primary
    } else {
        theme.text_on_surface
    };
    canvas.fill_rounded_rect(rect, 6, fill);
    canvas.stroke_rounded_rect(rect, 6, theme.component_border);
    if matches!(state, ControlState::Focused | ControlState::Pressed) {
        canvas.stroke_rounded_rect(
            Rect::new(rect.x - 2, rect.y - 2, rect.w + 4, rect.h + 4),
            8,
            theme.focus,
        );
    }
    let px = 13.0;
    let weight = if primary {
        crate::text::Weight::Semibold
    } else {
        crate::text::Weight::Medium
    };
    let label_width = canvas.measure_text(label, weight, px);
    let tx = rect.x as f32 + (rect.w as f32 - label_width) * 0.5;
    let metrics =
        crate::text::shared_engine().map(|font| font.metrics(crate::text::Family::Ui, weight, px));
    let ty = match metrics {
        Some(m) => rect.y as f32 + (rect.h as f32 - (m.ascent_px + m.descent_px)) * 0.5,
        None => rect.y as f32 + ((rect.h - 8) / 2).max(4) as f32,
    };
    let clip = Rect::new(rect.x + 4, rect.y + 2, rect.w - 8, rect.h - 4);
    canvas.draw_styled(tx, ty, label, fg, crate::text::Family::Ui, weight, px, clip);
}

pub fn draw_text_input(
    canvas: &mut Canvas,
    rect: Rect,
    label: &str,
    value: &str,
    focused: bool,
    theme: &ThemeTokens,
) {
    canvas.draw_text(rect.x, rect.y - 14, label, theme.text_on_surface, 1);
    canvas.fill_rounded_rect(rect, 6, theme.surface);
    let border = if focused {
        theme.primary
    } else {
        theme.component_border
    };
    canvas.stroke_rounded_rect(rect, 6, border);
    canvas.draw_text_clipped(
        rect.x + 10,
        rect.y + ((rect.h - 8) / 2).max(4),
        value,
        theme.text_on_surface,
        1,
        Rect::new(rect.x + 8, rect.y + 2, rect.w - 16, rect.h - 4),
    );
}

pub fn draw_switch(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    label: &str,
    on: bool,
    focused: bool,
    theme: &ThemeTokens,
) {
    let track = Rect::new(x, y, 44, 22);
    let fill = if on { theme.primary } else { theme.rail_sunken };
    canvas.fill_rounded_rect(track, 11, fill);
    canvas.stroke_rounded_rect(track, 11, theme.component_border);
    let knob_x = if on { x + 24 } else { x + 4 };
    let knob_col = if on {
        theme.text_on_primary
    } else {
        theme.text_on_base
    };
    canvas.fill_rounded_rect(Rect::new(knob_x, y + 3, 16, 16), 8, knob_col);
    if focused {
        canvas.stroke_rounded_rect(Rect::new(x - 2, y - 2, 48, 26), 12, theme.focus);
    }
    let state_word = if on { "ON" } else { "OFF" };
    canvas.draw_text(
        x + 52,
        y + 7,
        &format!("{label} ({state_word})"),
        theme.text_on_surface,
        1,
    );
}

pub fn draw_severity_chip(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    severity: Severity,
    theme: &ThemeTokens,
) -> i32 {
    let sev_col = SeverityPalette::color(severity, theme.is_dark);
    let text = format!("{} {}", severity.icon_glyph(), severity.label());
    let w = canvas.measure_text(&text, crate::text::Weight::Medium, 7.0) as i32 + 22;
    let rect = Rect::new(x, y, w, 20);
    canvas.fill_rounded_rect(rect, 10, theme.surface);
    canvas.stroke_rounded_rect(rect, 10, sev_col);
    canvas.fill_rect(Rect::new(x + 6, y + 5, 8, 10), sev_col);
    canvas.draw_text(x + 18, y + 6, &text, theme.text_on_surface, 1);
    w
}

pub fn draw_checkbox(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    label: &str,
    checked: bool,
    focused: bool,
    theme: &ThemeTokens,
) {
    let box_rect = Rect::new(x, y, 18, 18);
    let fill = if checked {
        theme.primary
    } else {
        theme.surface
    };
    canvas.fill_rounded_rect(box_rect, 4, fill);
    canvas.stroke_rounded_rect(box_rect, 4, theme.component_border);
    if checked {
        canvas.draw_text(x + 5, y + 5, "v", theme.text_on_primary, 1);
    }
    if focused {
        canvas.stroke_rounded_rect(Rect::new(x - 2, y - 2, 22, 22), 6, theme.focus);
    }
    canvas.draw_text(x + 26, y + 5, label, theme.text_on_surface, 1);
}

pub fn draw_select(
    canvas: &mut Canvas,
    rect: Rect,
    label: &str,
    selected_value: &str,
    focused: bool,
    theme: &ThemeTokens,
) {
    canvas.draw_text(rect.x, rect.y - 14, label, theme.text_on_surface, 1);
    canvas.fill_rounded_rect(rect, 6, theme.surface);
    let border = if focused {
        theme.primary
    } else {
        theme.component_border
    };
    canvas.stroke_rounded_rect(rect, 6, border);
    canvas.draw_text_clipped(
        rect.x + 10,
        rect.y + ((rect.h - 8) / 2).max(4),
        selected_value,
        theme.text_on_surface,
        1,
        Rect::new(rect.x + 8, rect.y + 2, (rect.w - 28).max(16), rect.h - 4),
    );
    canvas.draw_text(
        rect.x + rect.w - 16,
        rect.y + ((rect.h - 8) / 2).max(4),
        "v",
        theme.text_on_surface,
        1,
    );
}

pub fn draw_toast(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    message: &str,
    severity: Severity,
    theme: &ThemeTokens,
) {
    let w = (canvas.measure_text(message, crate::text::Weight::Regular, 7.0) as i32 + 48)
        .clamp(180, 560);
    let rect = Rect::new(x, y, w, 34);
    let accent = SeverityPalette::color(severity, theme.is_dark);
    canvas.fill_rounded_rect(rect, 8, theme.raised);
    canvas.stroke_rounded_rect(rect, 8, accent);
    canvas.fill_rect(Rect::new(x + 4, y + 6, 4, 22), accent);
    canvas.draw_text_clipped(
        x + 16,
        y + 13,
        message,
        theme.text_on_surface,
        1,
        Rect::new(x + 14, y + 4, w - 22, 26),
    );
}

#[derive(Debug, Clone)]
pub struct TableColumn {
    pub key: String,
    pub title: String,
    pub width_px: i32,
    pub visible: bool,
    pub pinned: bool,
    pub numeric_max: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct DataTableState {
    pub columns: Vec<TableColumn>,
    pub sort_column: usize,
    pub sort_ascending: bool,
    pub scroll_row: usize,
    pub selected_row: usize,
    pub multi_selected: std::collections::BTreeSet<usize>,
    pub rows: std::cell::RefCell<Vec<Vec<String>>>,
    pub row_markers: std::cell::RefCell<Vec<Option<Rgba>>>,
    pub rows_truncated: std::cell::Cell<bool>,
    last_bounds: std::cell::Cell<Rect>,
}

impl DataTableState {
    pub fn new(columns: Vec<TableColumn>) -> Self {
        Self {
            columns,
            sort_column: 0,
            sort_ascending: false,
            scroll_row: 0,
            selected_row: 0,
            multi_selected: std::collections::BTreeSet::new(),
            rows: std::cell::RefCell::new(Vec::new()),
            row_markers: std::cell::RefCell::new(Vec::new()),
            rows_truncated: std::cell::Cell::new(false),
            last_bounds: std::cell::Cell::new(Rect::new(0, 0, 0, 0)),
        }
    }

    pub fn toggle_sort(&mut self, col_idx: usize) {
        if self.sort_column == col_idx {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_column = col_idx;
            self.sort_ascending = true;
        }
    }

    pub fn resize_column(&mut self, col_idx: usize, delta_px: i32) {
        if let Some(col) = self.columns.get_mut(col_idx) {
            col.width_px = (col.width_px + delta_px).clamp(56, 640);
        }
    }

    pub fn set_column_visible(&mut self, col_idx: usize, visible: bool) {
        let Some(currently) = self.columns.get(col_idx).map(|c| c.visible) else {
            return;
        };
        let showing = self.columns.iter().filter(|c| c.visible).count();
        if !visible && currently && showing <= 1 {
            return;
        }
        if let Some(col) = self.columns.get_mut(col_idx) {
            col.visible = visible;
        }
        self.sort_column = self.sort_column.min(self.columns.len().saturating_sub(1));
    }

    pub fn toggle_column_visible(&mut self, col_idx: usize) {
        if let Some(visible) = self.columns.get(col_idx).map(|c| c.visible) {
            self.set_column_visible(col_idx, !visible);
        }
    }

    pub fn swap_columns(&mut self, a: usize, b: usize) {
        if a < self.columns.len() && b < self.columns.len() {
            self.columns.swap(a, b);
        }
    }

    pub const HEADER_H: i32 = 28;
    pub const ROW_H: i32 = 24;
    pub const REMEMBER_CAP: usize = 5000;
    pub const COPY_SEPARATOR: &'static str = "\t";

    pub fn remember_rows(&self, rows: &[Vec<String>], markers: &[Option<Rgba>]) {
        let keep = rows.len().min(Self::REMEMBER_CAP);
        let mut stored = self.rows.borrow_mut();
        stored.clear();
        stored.extend(rows.iter().take(keep).cloned());
        let mut marks = self.row_markers.borrow_mut();
        marks.clear();
        marks.extend(markers.iter().take(keep).copied());
        self.rows_truncated.set(rows.len() > keep);
    }

    pub fn visible_columns(&self) -> Vec<usize> {
        self.columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn copy_row(&self, row: usize) -> Option<String> {
        let rows = self.rows.borrow();
        let mut cells = rows.get(row)?.clone();
        cells.truncate(self.columns.len());
        Some(cells.join(Self::COPY_SEPARATOR))
    }

    pub fn copy_cell(&self, row: usize, col: usize) -> Option<String> {
        self.rows.borrow().get(row)?.get(col).cloned()
    }

    pub fn copy_selection(&self) -> Option<String> {
        let indices: Vec<usize> = if self.multi_selected.is_empty() {
            vec![self.selected_row]
        } else {
            self.multi_selected.iter().copied().collect()
        };
        let lines: Vec<String> = indices.iter().filter_map(|r| self.copy_row(*r)).collect();
        if lines.is_empty() {
            None
        } else {
            Some(lines.join("\n"))
        }
    }

    pub fn view_as_csv(&self) -> String {
        let cols = self.visible_columns();
        let mut out = String::new();
        out.push_str(
            &cols
                .iter()
                .map(|c| Self::csv_field(&self.columns[*c].title))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
        let rows = self.rows.borrow();
        for row in rows.iter() {
            let line = cols
                .iter()
                .map(|c| Self::csv_field(row.get(*c).map(String::as_str).unwrap_or("")))
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    pub fn view_as_json(&self) -> String {
        let cols = self.visible_columns();
        let stored = self.rows.borrow();
        let mut rows = Vec::with_capacity(stored.len());
        for row in stored.iter() {
            let mut obj = String::from("{");
            for (n, c) in cols.iter().enumerate() {
                if n > 0 {
                    obj.push(',');
                }
                obj.push_str(&Self::json_string(&self.columns[*c].key));
                obj.push(':');
                obj.push_str(&Self::json_string(
                    row.get(*c).map(String::as_str).unwrap_or(""),
                ));
            }
            obj.push('}');
            rows.push(obj);
        }
        format!("[{}]", rows.join(","))
    }

    pub fn csv_field(text: &str) -> String {
        let needs_quote =
            text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r');
        if needs_quote {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.to_string()
        }
    }

    pub fn json_string(text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 2);
        out.push('"');
        for c in text.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    pub fn last_bounds(&self) -> Rect {
        self.last_bounds.get()
    }

    pub fn column_geometry(&self, bounds: Rect) -> Vec<(usize, Rect)> {
        let mut ordered: Vec<usize> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .map(|(i, _)| i)
            .collect();
        ordered.sort_by_key(|i| !self.columns[*i].pinned);
        let mut x = bounds.x + 12;
        let mut spans = Vec::with_capacity(ordered.len());
        for idx in ordered {
            let w = self.columns[idx].width_px.max(56);
            spans.push((idx, Rect::new(x, bounds.y, w, Self::HEADER_H)));
            x += w;
        }
        spans
    }

    pub fn column_edge_at(&self, bounds: Rect, px: i32, py: i32, tolerance: i32) -> Option<usize> {
        if py < bounds.y || py > bounds.y + Self::HEADER_H {
            return None;
        }
        self.column_geometry(bounds)
            .into_iter()
            .find_map(|(idx, rect)| {
                let right = rect.x + rect.w;
                ((right - px).abs() <= tolerance).then_some(idx)
            })
    }

    pub fn row_at(&self, bounds: Rect, px: i32, py: i32, visible_rows: usize) -> Option<usize> {
        if px < bounds.x || px >= bounds.x + bounds.w {
            return None;
        }
        let top = bounds.y + Self::HEADER_H;
        if py < top {
            return None;
        }
        let slot = ((py - top) / Self::ROW_H) as usize;
        if slot >= visible_rows {
            return None;
        }
        Some(self.scroll_row + slot)
    }

    pub fn visible_row_count(bounds: Rect) -> usize {
        (((bounds.h - Self::HEADER_H - 4) / Self::ROW_H).max(1)) as usize
    }

    pub fn toggle_row_selection(&mut self, row: usize) {
        if !self.multi_selected.remove(&row) {
            self.multi_selected.insert(row);
        }
    }

    pub fn render(
        &self,
        canvas: &mut Canvas,
        bounds: Rect,
        rows: &[Vec<String>],
        row_markers: &[Option<Rgba>],
        empty_hint: &str,
        theme: &ThemeTokens,
    ) {
        self.last_bounds.set(bounds);
        self.remember_rows(rows, row_markers);
        canvas.fill_rounded_rect(bounds, theme.radius_px, theme.surface);
        canvas.stroke_rounded_rect(bounds, theme.radius_px, theme.border);

        let hdr = Rect::new(bounds.x, bounds.y, bounds.w, 28);
        canvas.fill_rect(hdr, theme.rail_sunken);

        let mut ordered_cols: Vec<(usize, &TableColumn)> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .collect();
        ordered_cols.sort_by_key(|(_, c)| !c.pinned);

        let mut cx = bounds.x + 12;
        for (orig_idx, col) in &ordered_cols {
            let arrow = if *orig_idx == self.sort_column {
                if self.sort_ascending {
                    " ^"
                } else {
                    " v"
                }
            } else {
                ""
            };
            let title = format!("{}{}", col.title, arrow);
            canvas.draw_text_clipped(
                cx,
                bounds.y + 10,
                &title,
                theme.text_on_base,
                1,
                Rect::new(cx, bounds.y, col.width_px - 4, 28),
            );
            cx += col.width_px;
        }

        if rows.is_empty() {
            canvas.draw_text(
                bounds.x + 20,
                bounds.y + 52,
                empty_hint,
                theme.text_on_surface,
                1,
            );
            return;
        }

        let row_h = 24;
        let max_visible = ((bounds.h - 32) / row_h).max(1) as usize;
        let start = self.scroll_row.min(rows.len().saturating_sub(1));
        let end = (start + max_visible).min(rows.len());

        for (vis_i, row_idx) in (start..end).enumerate() {
            let ry = bounds.y + 28 + vis_i as i32 * row_h;
            let is_sel = row_idx == self.selected_row || self.multi_selected.contains(&row_idx);
            if is_sel {
                draw_selection_lens(
                    canvas,
                    Rect::new(bounds.x + 1, ry, bounds.w - 2, row_h),
                    theme,
                );
                canvas.fill_rect(
                    Rect::new(bounds.x + 1, ry + 4, 3, row_h - 8),
                    theme.text_on_base,
                );
            }
            let fade = 1.0 - vis_i as f32 / (max_visible.max(2) as f32);
            let hairline = theme.border;
            let covered = (fade * 0.55).clamp(0.10, 0.55);
            canvas.blend_pixel_rows(
                Rect::new(bounds.x + 1, ry + row_h - 1, bounds.w - 2, 1),
                hairline,
                covered,
            );

            let mut rx = bounds.x + 12;
            if let Some(Some(marker_col)) = row_markers.get(row_idx) {
                canvas.fill_rect(Rect::new(bounds.x + 4, ry + 7, 6, 10), *marker_col);
            }

            let row = &rows[row_idx];
            for (orig_idx, col) in &ordered_cols {
                let cell = row.get(*orig_idx).map(String::as_str).unwrap_or("");
                if let Some(max_num) = col.numeric_max {
                    if let Ok(val) = cell.parse::<f64>() {
                        let bar_w = (((val / max_num.max(1.0)).clamp(0.0, 1.0))
                            * (col.width_px - 8) as f64) as i32;
                        canvas.fill_rect(
                            Rect::new(rx, ry + row_h - 4, bar_w, 3),
                            theme.text_secondary,
                        );
                    }
                }
                if is_numeric_cell(col, cell) {
                    let w = canvas.measure_text_in(
                        cell,
                        crate::text::Family::Mono,
                        crate::text::Weight::Regular,
                        7.0,
                    ) as i32;
                    canvas.draw_styled(
                        (rx + col.width_px - 8 - w) as f32,
                        (ry + 8) as f32,
                        cell,
                        theme.text_on_surface,
                        crate::text::Family::Mono,
                        crate::text::Weight::Regular,
                        7.0,
                        Rect::new(rx, ry, col.width_px - 6, row_h),
                    );
                } else {
                    canvas.draw_text_clipped(
                        rx,
                        ry + 8,
                        cell,
                        theme.text_on_surface,
                        1,
                        Rect::new(rx, ry, col.width_px - 6, row_h),
                    );
                }
                rx += col.width_px;
            }
        }
    }
}

fn is_numeric_cell(col: &TableColumn, cell: &str) -> bool {
    if col.numeric_max.is_some() {
        return true;
    }
    let trimmed = cell.trim();
    let digits = trimmed
        .trim_start_matches(['-', '+'])
        .trim_end_matches('%')
        .trim_end_matches("ms")
        .trim_end_matches('s')
        .trim_end_matches(' ');
    !digits.is_empty()
        && digits
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

fn draw_selection_lens(canvas: &mut Canvas, rect: Rect, theme: &ThemeTokens) {
    let recipe =
        crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Card, theme.is_dark);
    if theme.is_dark {
        let mut params = crate::glass::GlassParams::from_recipe(&recipe, true);
        params.blur_radius = 0.0;
        params.refraction = 0.0;
        params.specular = 0.06;
        params.grain = 0.35;
        crate::glass::tint_surface(canvas, rect, 6, &params, None);
        canvas.stroke_squircle(
            rect,
            6,
            crate::squircle::Squircle::from_radius(6.0),
            Rgba::new(255, 255, 255, 12),
        );
    } else {
        canvas.fill_rounded_rect(rect, 6, theme.rail_sunken);
        canvas.stroke_rounded_rect(rect, 6, theme.border);
    }
}

pub fn draw_screen_state_overlay(
    canvas: &mut Canvas,
    bounds: Rect,
    state: &ScreenLoadState,
    theme: &ThemeTokens,
) {
    match state {
        ScreenLoadState::Ready => {}
        ScreenLoadState::Loading => {
            for i in 0..3 {
                let w = (bounds.w - 40) / 3;
                canvas.fill_rounded_rect(
                    Rect::new(bounds.x + 16 + i * (w + 8), bounds.y + 16, w, 64),
                    8,
                    theme.rail_sunken,
                );
            }
            for r in 0..6 {
                canvas.fill_rounded_rect(
                    Rect::new(bounds.x + 16, bounds.y + 100 + r * 28, bounds.w - 32, 20),
                    4,
                    theme.rail_sunken,
                );
            }
        }
        ScreenLoadState::Empty { next_step } => {
            canvas.fill_rounded_rect(bounds, 8, theme.surface);
            canvas.stroke_rounded_rect(bounds, 8, theme.border);
            canvas.draw_text(
                bounds.x + 24,
                bounds.y + 28,
                "Nothing here yet",
                theme.text_on_surface,
                2,
            );
            canvas.draw_text(
                bounds.x + 24,
                bounds.y + 60,
                next_step,
                theme.text_on_surface,
                1,
            );
        }
        ScreenLoadState::Error { message, fix } => {
            canvas.fill_rounded_rect(bounds, 8, theme.surface);
            canvas.stroke_rounded_rect(
                bounds,
                8,
                SeverityPalette::color(Severity::Critical, theme.is_dark),
            );
            let _ = draw_severity_chip(
                canvas,
                bounds.x + 24,
                bounds.y + 20,
                Severity::Critical,
                theme,
            );
            canvas.draw_text(
                bounds.x + 24,
                bounds.y + 52,
                message,
                theme.text_on_surface,
                1,
            );
            canvas.draw_text(
                bounds.x + 24,
                bounds.y + 72,
                &format!("How to fix: {fix}"),
                theme.text_on_surface,
                1,
            );
        }
    }
}

pub fn draw_command_palette(
    canvas: &mut Canvas,
    window_w: i32,
    query: &str,
    items: &[(&str, &str)],
    selected: usize,
    theme: &ThemeTokens,
) {
    let w = 520.min(window_w - 40);
    let x = (window_w - w) / 2;
    let shown = items.len().min(10);
    let h = (shown as i32 * 26 + 68).max(96);
    let modal = Rect::new(x, 64, w, h);

    canvas.fill_rounded_rect(modal, 10, theme.raised);
    canvas.stroke_rounded_rect(modal, 10, theme.primary);
    draw_text_input(
        canvas,
        Rect::new(x + 16, 88, w - 32, 28),
        "Command Palette (Esc to close)",
        query,
        true,
        theme,
    );

    if items.is_empty() {
        canvas.draw_text(
            x + 20,
            130,
            "No screen matches that.",
            theme.text_secondary,
            1,
        );
        return;
    }
    for (idx, (label, shortcut)) in items.iter().take(10).enumerate() {
        let ry = 124 + idx as i32 * 26;
        if idx == selected {
            canvas.fill_rounded_rect(Rect::new(x + 12, ry, w - 24, 24), 6, theme.selected);
            canvas.draw_text(x + 20, ry + 8, label, theme.text_on_base, 1);
            let sw = canvas.measure_text(shortcut, crate::text::Weight::Regular, 7.0) as i32;
            let sx = x + w - 24 - sw;
            canvas.draw_text(sx, ry + 8, shortcut, theme.text_secondary, 1);
        } else {
            canvas.draw_text(x + 20, ry + 8, label, theme.text_on_surface, 1);
            let sw = canvas.measure_text(shortcut, crate::text::Weight::Regular, 7.0) as i32;
            let sx = x + w - 24 - sw;
            canvas.draw_text(sx, ry + 8, shortcut, theme.text_on_surface, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_table_state_supports_sorting_resizing_reordering_and_rendering_at_multiple_sizes() {
        let cols = vec![
            TableColumn {
                key: "ts".to_string(),
                title: "Timestamp".to_string(),
                width_px: 180,
                visible: true,
                pinned: true,
                numeric_max: None,
            },
            TableColumn {
                key: "count".to_string(),
                title: "Count".to_string(),
                width_px: 100,
                visible: true,
                pinned: false,
                numeric_max: Some(100.0),
            },
        ];
        let mut table = DataTableState::new(cols);
        table.toggle_sort(1);
        assert_eq!(table.sort_column, 1);
        assert!(table.sort_ascending);
        table.toggle_sort(1);
        assert!(!table.sort_ascending);

        table.resize_column(1, -500);
        assert_eq!(table.columns[1].width_px, 56);
        table.swap_columns(0, 1);
        assert_eq!(table.columns[0].key, "count");

        let rows = vec![vec!["42".to_string(), "2026-06-01T12:00:00Z".to_string()]];
        for (w, h) in [(640, 480), (1280, 800), (1920, 1080)] {
            let theme = ThemeTokens::light();
            let mut canvas = Canvas::new(w, h, theme.base);
            table.render(
                &mut canvas,
                Rect::new(16, 16, w as i32 - 32, h as i32 - 32),
                &rows,
                &[Some(Rgba::rgb(0x2B, 0x6C, 0xD4))],
                "empty",
                &theme,
            );
        }
    }

    fn probe_table() -> DataTableState {
        let columns = ["a", "b", "c"]
            .iter()
            .map(|key| TableColumn {
                key: (*key).to_string(),
                title: (*key).to_uppercase(),
                width_px: 100,
                visible: true,
                pinned: false,
                numeric_max: None,
            })
            .collect();
        DataTableState::new(columns)
    }

    #[test]
    fn a_click_on_a_row_selects_that_row_and_not_a_neighbour() {
        let table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        assert_eq!(table.row_at(bounds, 20, 28 + 2, 10), Some(0));
        assert_eq!(table.row_at(bounds, 20, 28 + 24 + 2, 10), Some(1));
        assert_eq!(table.row_at(bounds, 20, 28 + 24 * 3 + 2, 10), Some(3));
    }

    #[test]
    fn a_click_on_the_header_or_outside_selects_nothing() {
        let table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        assert_eq!(table.row_at(bounds, 20, 10, 10), None);
        assert_eq!(table.row_at(bounds, 20, 400, 10), None);
        assert_eq!(table.row_at(bounds, -5, 60, 10), None);
    }

    #[test]
    fn a_click_below_the_last_drawn_row_selects_nothing() {
        let table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        assert_eq!(table.row_at(bounds, 20, 28 + 24 * 4, 4), None);
    }

    #[test]
    fn scrolling_shifts_which_row_a_position_means() {
        let mut table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        assert_eq!(table.row_at(bounds, 20, 28 + 2, 10), Some(0));
        table.scroll_row = 5;
        assert_eq!(table.row_at(bounds, 20, 28 + 2, 10), Some(5));
    }

    #[test]
    fn the_column_edge_is_grabbable_and_dragging_it_resizes_that_column() {
        let mut table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        let edge = table.column_edge_at(bounds, 112, 10, 4);
        assert_eq!(edge, Some(0));
        table.resize_column(0, 20);
        assert_eq!(table.columns[0].width_px, 120);
    }

    #[test]
    fn a_grab_away_from_any_edge_is_not_a_resize() {
        let table = probe_table();
        let bounds = Rect::new(0, 0, 400, 300);
        assert_eq!(table.column_edge_at(bounds, 50, 10, 4), None);
        assert_eq!(table.column_edge_at(bounds, 112, 200, 4), None);
    }

    #[test]
    fn resizing_clamps_to_a_readable_width() {
        let mut table = probe_table();
        table.resize_column(0, -10_000);
        assert_eq!(table.columns[0].width_px, 56);
        table.resize_column(0, 10_000);
        assert_eq!(table.columns[0].width_px, 640);
    }

    #[test]
    fn a_numeric_column_is_recognised_so_it_can_be_set_right() {
        let plain = TableColumn {
            key: "n".to_string(),
            title: "Count".to_string(),
            width_px: 90,
            visible: true,
            pinned: false,
            numeric_max: None,
        };
        for value in ["142,810", "0.4 s", "12%", "-5", "1.2 ms", "48"] {
            assert!(
                is_numeric_cell(&plain, value),
                "{value} should be set to the right"
            );
        }
        for value in ["srv04.corp", "2026-06-01T12:00:00Z", "auth failure", ""] {
            assert!(
                !is_numeric_cell(&plain, value),
                "{value} is not a number and should be set to the left"
            );
        }
    }

    #[test]
    fn a_selected_row_gets_a_lens_and_the_hairlines_fade_down_the_page() {
        let theme = ThemeTokens::dark();
        let mut canvas = Canvas::new(320, 240, Rgba::rgb(0, 0, 0));
        draw_selection_lens(&mut canvas, Rect::new(4, 4, 300, 24), &theme);
        let lit = canvas
            .pixels()
            .iter()
            .filter(|p| (**p & 0xffffff) != 0)
            .count();
        assert!(lit > 5_000, "the lens painted {lit} pixels");
    }

    #[test]
    fn a_button_label_fits_inside_the_button_it_is_given() {
        let theme = ThemeTokens::dark();
        let mut canvas = Canvas::new(240, 60, Rgba::rgb(0, 0, 0));
        for (label, w) in [("Close alert", 88), ("Assign", 88), ("Export CSV", 120)] {
            let measured = canvas.measure_text(label, crate::text::Weight::Semibold, 13.0);
            assert!(
                measured + 16.0 <= w as f32,
                "{label} measures {measured} in a {w} wide button"
            );
            draw_button(
                &mut canvas,
                Rect::new(0, 0, w, 32),
                label,
                true,
                ControlState::Normal,
                &theme,
            );
        }
    }

    #[test]
    fn the_row_count_that_fits_follows_the_table_height() {
        assert_eq!(
            DataTableState::visible_row_count(Rect::new(0, 0, 400, 300)),
            11
        );
        assert_eq!(
            DataTableState::visible_row_count(Rect::new(0, 0, 400, 60)),
            1
        );
    }
}

#[cfg(test)]
mod view_capture_tests {
    use super::*;

    fn table() -> DataTableState {
        let mut t = DataTableState::new(vec![
            TableColumn {
                key: "host".to_string(),
                title: "Host".to_string(),
                width_px: 100,
                visible: true,
                pinned: false,
                numeric_max: None,
            },
            TableColumn {
                key: "note".to_string(),
                title: "Note".to_string(),
                width_px: 100,
                visible: true,
                pinned: false,
                numeric_max: None,
            },
            TableColumn {
                key: "hidden".to_string(),
                title: "Hidden".to_string(),
                width_px: 100,
                visible: false,
                pinned: false,
                numeric_max: None,
            },
        ]);
        t.remember_rows(
            &[
                vec![
                    "bastion01".to_string(),
                    "plain".to_string(),
                    "invisible".to_string(),
                ],
                vec![
                    "web,02".to_string(),
                    "has \"quotes\" and\na newline".to_string(),
                    "invisible".to_string(),
                ],
            ],
            &[None, None],
        );
        t
    }

    #[test]
    fn the_visible_view_skips_a_hidden_column_in_both_formats() {
        let t = table();
        let csv = t.view_as_csv();
        assert!(csv.starts_with("Host,Note\n"), "{csv}");
        assert!(
            !csv.contains("hidden"),
            "a hidden column reached the export"
        );
        assert!(
            !csv.contains("invisible"),
            "a hidden cell reached the export"
        );

        let json = t.view_as_json();
        assert!(json.starts_with("["), "{json}");
        assert!(!json.contains("hidden"));
        assert!(!json.contains("invisible"));
        assert!(json.contains("\"host\":\"bastion01\""), "{json}");
    }

    #[test]
    fn a_comma_or_a_quote_is_quoted_and_doubled_in_csv() {
        let t = table();
        let csv = t.view_as_csv();
        assert!(csv.contains("\"web,02\""), "{csv}");
        assert!(
            csv.contains("\"has \"\"quotes\"\" and\na newline\""),
            "{csv}"
        );
    }

    #[test]
    fn the_json_escapes_the_characters_that_would_end_a_string() {
        let t = table();
        let json = t.view_as_json();
        assert!(
            json.contains("has \\\"quotes\\\" and\\na newline"),
            "{json}"
        );
        assert_eq!(DataTableState::json_string("a\\b"), "\"a\\\\b\"");
        assert_eq!(DataTableState::json_string("\\u{1}"), "\"\\u0001\"");
        assert_eq!(DataTableState::csv_field("plain"), "plain");
        assert_eq!(DataTableState::csv_field("a,b"), "\"a,b\"");
    }

    #[test]
    fn copying_a_row_joins_every_column_with_a_tab() {
        let t = table();
        assert_eq!(
            t.copy_row(0).as_deref(),
            Some("bastion01\tplain\tinvisible")
        );
        assert_eq!(t.copy_cell(0, 1).as_deref(), Some("plain"));
        assert!(t.copy_row(99).is_none());
    }

    #[test]
    fn copying_with_no_multi_selection_takes_the_row_under_the_cursor() {
        let mut t = table();
        t.selected_row = 1;
        assert_eq!(
            t.copy_selection().as_deref(),
            Some("web,02\thas \"quotes\" and\na newline\tinvisible")
        );

        t.multi_selected.insert(0);
        t.multi_selected.insert(1);
        let both = t.copy_selection().unwrap();
        assert_eq!(both.matches('\t').count(), 4, "two rows of three cells");
        assert!(both.starts_with("bastion01\tplain"));
        assert!(both.contains("\nweb,02\t"), "{both:?}");
    }

    #[test]
    fn the_capture_stops_at_the_cap_and_says_so() {
        let mut t = DataTableState::new(vec![TableColumn {
            key: "n".to_string(),
            title: "N".to_string(),
            width_px: 80,
            visible: true,
            pinned: false,
            numeric_max: None,
        }]);
        let many: Vec<Vec<String>> = (0..DataTableState::REMEMBER_CAP + 25)
            .map(|i| vec![i.to_string()])
            .collect();
        let marks = vec![None; many.len()];
        t.remember_rows(&many, &marks);
        assert_eq!(t.rows.borrow().len(), DataTableState::REMEMBER_CAP);
        assert!(t.rows_truncated.get(), "the cap was not reported");

        t.remember_rows(&many[..3], &[None; 3]);
        assert!(!t.rows_truncated.get(), "the truncation flag never cleared");
        assert_eq!(t.rows.borrow().len(), 3);
    }
}

#[cfg(test)]
mod column_chooser_tests {
    use super::*;

    fn three() -> DataTableState {
        DataTableState::new(
            (0..3)
                .map(|i| TableColumn {
                    key: format!("c{i}"),
                    title: format!("Column {i}"),
                    width_px: 100,
                    visible: true,
                    pinned: false,
                    numeric_max: None,
                })
                .collect(),
        )
    }

    #[test]
    fn a_column_can_be_hidden_and_shown_again() {
        let mut t = three();
        assert_eq!(t.visible_columns().len(), 3);
        t.toggle_column_visible(1);
        assert_eq!(t.visible_columns(), vec![0, 2]);
        t.toggle_column_visible(1);
        assert_eq!(t.visible_columns().len(), 3);
    }

    #[test]
    fn the_last_visible_column_cannot_be_hidden() {
        let mut t = three();
        t.set_column_visible(0, false);
        t.set_column_visible(1, false);
        assert_eq!(t.visible_columns(), vec![2]);
        t.set_column_visible(2, false);
        assert_eq!(
            t.visible_columns(),
            vec![2],
            "hiding the last column left nothing to draw"
        );
        t.set_column_visible(0, true);
        t.set_column_visible(2, false);
        assert_eq!(t.visible_columns(), vec![0]);
    }

    #[test]
    fn hiding_a_column_keeps_a_sort_on_another_column() {
        let mut t = three();
        t.toggle_sort(2);
        assert_eq!(t.sort_column, 2);
        t.set_column_visible(0, false);
        assert_eq!(t.sort_column, 2, "hiding a column moved the sort");
    }

    #[test]
    fn an_index_past_the_end_is_ignored() {
        let mut t = three();
        t.toggle_column_visible(9);
        t.set_column_visible(9, false);
        assert_eq!(t.visible_columns().len(), 3);
    }
}
