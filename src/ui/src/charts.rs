use crate::canvas::{Canvas, Rect};
use crate::theme::{CategoricalPalette, Rgba, ThemeTokens};

#[derive(Debug, Clone)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<Rgba>,
    pub highlighted: bool,
}

pub fn format_compact_number(v: f64) -> String {
    let abs = v.abs();
    if abs >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.1}K", v / 1_000.0)
    } else {
        format!("{:.0}", v)
    }
}

pub fn export_chart_csv(labels: &[String], series: &[ChartSeries]) -> String {
    let mut out = String::from("bucket");
    for s in series {
        out.push(',');
        out.push_str(&s.name.replace(',', "_"));
    }
    out.push('\n');
    for (idx, lbl) in labels.iter().enumerate() {
        out.push_str(&lbl.replace(',', "_"));
        for s in series {
            let v = s.values.get(idx).copied().unwrap_or(0.0);
            out.push_str(&format!(",{v}"));
        }
        out.push('\n');
    }
    out
}

fn draw_chart_frame(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    theme: &ThemeTokens,
) -> Rect {
    canvas.fill_rounded_rect(bounds, theme.radius_px, theme.surface);
    canvas.stroke_rounded_rect(bounds, theme.radius_px, theme.border);
    canvas.draw_text(
        bounds.x + 16,
        bounds.y + 14,
        title,
        theme.text_on_surface,
        1,
    );
    canvas.draw_text(
        bounds.x + 16,
        bounds.y + 28,
        subtitle,
        theme.text_on_surface,
        1,
    );
    let actions = "[Table] [CSV] [PNG]";
    let actions_w = canvas.measure_text(actions, crate::text::Weight::Regular, 7.0) as i32;
    let ax = (bounds.x + bounds.w - actions_w - 16).max(bounds.x + 120);
    canvas.draw_text(ax, bounds.y + 14, actions, theme.text_on_surface, 1);

    Rect::new(
        bounds.x + 48,
        bounds.y + 46,
        (bounds.w - 68).max(40),
        (bounds.h - 68).max(32),
    )
}

pub fn render_line_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    series: &[ChartSeries],
    threshold: Option<f64>,
    hover_index: Option<usize>,
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    let max_val = series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .chain(threshold)
        .fold(1.0_f64, f64::max);

    for step in 0..=4 {
        let gy = plot.y + plot.h - (plot.h * step / 4);
        canvas.fill_rect(Rect::new(plot.x, gy, plot.w, 1), theme.border);
        let label = format_compact_number(max_val * (step as f64 / 4.0));
        canvas.draw_text(bounds.x + 8, gy - 4, &label, theme.text_on_surface, 1);
    }

    if let Some(th) = threshold {
        let ty = plot.y + plot.h - ((th / max_val).clamp(0.0, 1.0) * plot.h as f64) as i32;
        canvas.fill_rect(Rect::new(plot.x, ty, plot.w, 1), theme.text_secondary);
    }

    for (s_idx, s) in series.iter().enumerate() {
        if s.values.is_empty() {
            continue;
        }
        let col = if s.highlighted {
            theme.text_secondary
        } else {
            s.color
                .unwrap_or_else(|| CategoricalPalette::color_at(s_idx, theme.is_dark))
        };
        let n = s.values.len().max(2) - 1;
        let mut prev: Option<(i32, i32)> = None;
        for (i, &v) in s.values.iter().enumerate() {
            let px = plot.x + ((i as f64 / n as f64) * plot.w as f64).round() as i32;
            let py =
                plot.y + plot.h - ((v / max_val).clamp(0.0, 1.0) * plot.h as f64).round() as i32;
            if let Some((ox, oy)) = prev {
                canvas.draw_line(ox, oy, px, py, col);
            }
            canvas.fill_rect(Rect::new(px - 1, py - 1, 3, 3), col);
            prev = Some((px, py));
        }
    }

    if let Some(h_idx) = hover_index {
        let max_len = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        if max_len > 0 && h_idx < max_len {
            let denom = max_len.max(2) - 1;
            let hx = plot.x + ((h_idx as f64 / denom as f64) * plot.w as f64).round() as i32;
            canvas.fill_rect(Rect::new(hx, plot.y, 1, plot.h), theme.text_secondary);

            let tip_h = (series.len() as i32 * 14 + 12).max(24);
            let tip_rect = Rect::new((hx + 8).min(plot.x + plot.w - 140), plot.y + 4, 136, tip_h);
            canvas.fill_rounded_rect(tip_rect, 6, theme.raised);
            canvas.stroke_rounded_rect(tip_rect, 6, theme.component_border);
            for (row_i, s) in series.iter().enumerate() {
                let exact = s.values.get(h_idx).copied().unwrap_or(0.0);
                let line = format!("{}: {:.0}", s.name, exact);
                canvas.draw_text(
                    tip_rect.x + 6,
                    tip_rect.y + 6 + row_i as i32 * 14,
                    &line,
                    theme.text_on_surface,
                    1,
                );
            }
        }
    }
}

pub fn render_bar_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    bars: &[(String, u64, Option<Rgba>)],
    selected_idx: Option<usize>,
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    canvas.fill_rect(Rect::new(plot.x, plot.y + plot.h, plot.w, 1), theme.border);
    if bars.is_empty() {
        canvas.draw_text(
            plot.x + 12,
            plot.y + plot.h / 2,
            "No events in selected range",
            theme.text_on_surface,
            1,
        );
        return;
    }

    let max_v = bars.iter().map(|(_, v, _)| *v).max().unwrap_or(1).max(1) as f64;
    let count = bars.len() as i32;
    let slot_w = (plot.w / count.max(1)).max(4);
    let bar_w = (slot_w - 4).max(2);

    let mut last_label_end = plot.x - 16;
    for (idx, (label, val, custom_col)) in bars.iter().enumerate() {
        let bx = plot.x + idx as i32 * slot_w + 2;
        let bh = ((*val as f64 / max_v) * plot.h as f64).round() as i32;
        let by = plot.y + plot.h - bh;
        // Selection never repaints a data bar in a UI colour: the bar keeps the
        // colour that carries meaning and a rule underneath marks it instead.
        let col = custom_col.unwrap_or_else(|| CategoricalPalette::color_at(idx, theme.is_dark));
        canvas.fill_rect(Rect::new(bx, by, bar_w, bh), col);
        if selected_idx == Some(idx) {
            canvas.fill_rect(
                Rect::new(bx, plot.y + plot.h + 2, bar_w, 2),
                theme.text_on_base,
            );
        }

        let label_px = canvas.measure_text(label, crate::text::Weight::Regular, 7.0) as i32;
        if bx >= last_label_end + 8 && bx + label_px <= plot.x + plot.w {
            canvas.draw_text(bx, plot.y + plot.h + 6, label, theme.text_on_surface, 1);
            last_label_end = bx + label_px;
        }
    }
}

pub fn render_ring_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    parts: &[(String, u64, Rgba)],
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    let total: u64 = parts.iter().map(|(_, v, _)| *v).sum();
    if total == 0 || parts.is_empty() {
        canvas.draw_text(
            plot.x + 8,
            plot.y + plot.h / 2,
            "No alerts open",
            theme.text_on_surface,
            1,
        );
        return;
    }

    let ring_y = plot.y + 12;
    let mut cursor_x = plot.x;
    for (_, val, col) in parts.iter().take(6) {
        let seg_w = (((*val as f64 / total as f64) * plot.w as f64).round() as i32).max(4);
        let clamped_w = seg_w.min((plot.x + plot.w) - cursor_x);
        if clamped_w > 0 {
            canvas.fill_rect(Rect::new(cursor_x, ring_y, clamped_w, 16), *col);
            cursor_x += clamped_w;
        }
    }

    for (idx, (name, val, col)) in parts.iter().take(6).enumerate() {
        let ly = ring_y + 28 + idx as i32 * 16;
        if ly + 12 > bounds.y + bounds.h {
            break;
        }
        canvas.fill_rect(Rect::new(plot.x, ly, 10, 10), *col);
        let row_txt = format!("{name}: {val}");
        canvas.draw_text(plot.x + 16, ly + 1, &row_txt, theme.text_on_surface, 1);
    }
}

pub fn render_sorted_horizontal_bar_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    items: &[(String, u64, Option<Rgba>)],
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    if items.is_empty() {
        canvas.draw_text(
            plot.x + 8,
            plot.y + plot.h / 2,
            "No items in range",
            theme.text_on_surface,
            1,
        );
        return;
    }

    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let max_v = sorted.iter().map(|(_, v, _)| *v).max().unwrap_or(1).max(1) as f64;
    let row_h = 20;
    let max_rows = ((plot.h / row_h).max(1) as usize).min(sorted.len());
    let label_w = (plot.w / 3).clamp(64, 140);
    let bar_max_w = (plot.w - label_w - 48).max(24);

    for (idx, (label, val, col)) in sorted.iter().take(max_rows).enumerate() {
        let ry = plot.y + idx as i32 * row_h;
        canvas.draw_text_clipped(
            bounds.x + 12,
            ry + 4,
            label,
            theme.text_on_surface,
            1,
            Rect::new(bounds.x + 12, ry, label_w, row_h),
        );
        let bx = bounds.x + 16 + label_w;
        let bw = (((*val as f64 / max_v) * bar_max_w as f64).round() as i32).max(2);
        let fill = col.unwrap_or_else(|| CategoricalPalette::color_at(idx, theme.is_dark));
        canvas.fill_rect(Rect::new(bx, ry + 3, bw, 12), fill);
        let val_txt = format_compact_number(*val as f64);
        canvas.draw_text(bx + bw + 6, ry + 4, &val_txt, theme.text_on_surface, 1);
    }
}

pub fn render_stacked_bar_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    buckets: &[String],
    stacks: &[(String, Vec<u64>, Rgba)],
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    canvas.fill_rect(Rect::new(plot.x, plot.y + plot.h, plot.w, 1), theme.border);
    if buckets.is_empty() || stacks.is_empty() {
        canvas.draw_text(
            plot.x + 8,
            plot.y + plot.h / 2,
            "No stacked series data",
            theme.text_on_surface,
            1,
        );
        return;
    }

    let totals: Vec<u64> = (0..buckets.len())
        .map(|b_idx| {
            stacks
                .iter()
                .map(|(_, vals, _)| vals.get(b_idx).copied().unwrap_or(0))
                .sum()
        })
        .collect();
    let max_tot = totals.iter().copied().max().unwrap_or(1).max(1) as f64;
    let slot_w = (plot.w / (buckets.len() as i32).max(1)).max(6);
    let bar_w = (slot_w - 4).max(2);

    for (b_idx, lbl) in buckets.iter().enumerate() {
        let bx = plot.x + b_idx as i32 * slot_w + 2;
        let mut cur_bottom = plot.y + plot.h;
        for (_, vals, col) in stacks {
            let v = vals.get(b_idx).copied().unwrap_or(0);
            if v == 0 {
                continue;
            }
            let seg_h = (((v as f64 / max_tot) * plot.h as f64).round() as i32).max(1);
            let sy = (cur_bottom - seg_h).max(plot.y);
            canvas.fill_rect(Rect::new(bx, sy, bar_w, cur_bottom - sy), *col);
            cur_bottom = sy;
        }
        let lbl_px = canvas.measure_text(lbl, crate::text::Weight::Regular, 7.0) as i32;
        if b_idx % 2 == 0 && bx + lbl_px <= plot.x + plot.w {
            canvas.draw_text(bx, plot.y + plot.h + 6, lbl, theme.text_on_surface, 1);
        }
    }
}

pub fn render_heatmap_chart(
    canvas: &mut Canvas,
    bounds: Rect,
    title: &str,
    subtitle: &str,
    row_labels: &[String],
    col_labels: &[String],
    cells: &[Vec<u64>],
    theme: &ThemeTokens,
) {
    let plot = draw_chart_frame(canvas, bounds, title, subtitle, theme);
    if row_labels.is_empty() || col_labels.is_empty() {
        canvas.draw_text(
            plot.x + 8,
            plot.y + plot.h / 2,
            "No activity matrix",
            theme.text_on_surface,
            1,
        );
        return;
    }

    let ramp = crate::theme::sequential_ramp(theme);
    let max_v = cells
        .iter()
        .flat_map(|r| r.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f64;

    let rows = row_labels.len() as i32;
    let cols = col_labels.len() as i32;
    let label_w = 44;
    let cells_x = plot.x + label_w;
    let cells_w = (plot.x + plot.w - cells_x).max(cols);
    let cell_w = (cells_w / cols.max(1)).max(6);
    let cell_h = ((plot.h - 14) / rows.max(1)).max(8);

    for (r_idx, r_lbl) in row_labels.iter().enumerate() {
        let cy = plot.y + r_idx as i32 * cell_h;
        canvas.draw_text_clipped(
            plot.x,
            cy + 2,
            r_lbl,
            theme.text_on_surface,
            1,
            Rect::new(plot.x, cy, label_w - 6, cell_h),
        );
        for c_idx in 0..col_labels.len() {
            let v = cells
                .get(r_idx)
                .and_then(|r| r.get(c_idx))
                .copied()
                .unwrap_or(0);
            let step = (((v as f64 / max_v) * 6.0).round() as usize).min(6);
            let cx = cells_x + c_idx as i32 * cell_w;
            canvas.fill_rect(
                Rect::new(cx, cy, (cell_w - 2).max(2), (cell_h - 2).max(2)),
                ramp[step],
            );
        }
    }
}
