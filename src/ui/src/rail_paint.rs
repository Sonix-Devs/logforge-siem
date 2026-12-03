use crate::canvas::{Canvas, Rect};
use crate::nav_rail::{NavRailState, NavSection, NAV_ITEMS};
use crate::theme::ThemeTokens;

pub(crate) fn paint_items(
    rail: &NavRailState,
    canvas: &mut Canvas,
    rail_w: i32,
    theme: &ThemeTokens,
    reduced_motion: bool,
) {
    let mut prev_section: Option<NavSection> = None;
    for (idx, item) in NAV_ITEMS.iter().enumerate() {
        let item_y = NavRailState::item_slot_y(idx, rail.expanded).round() as i32;
        if prev_section != Some(item.section) {
            if rail.expanded && rail_w > 140 {
                canvas.draw_text(16, item_y - 12, item.section.label(), theme.text_on_base, 1);
            } else {
                canvas.fill_rect(Rect::new(14, item_y - 5, rail_w - 28, 1), theme.border);
            }
            prev_section = Some(item.section);
        }

        if rail.focused_index == Some(idx) {
            canvas.stroke_rounded_rect(Rect::new(6, item_y - 2, rail_w - 12, 36), 8, theme.brand);
        }

        let text_col = if idx == rail.selected_index {
            theme.text_on_surface
        } else {
            theme.text_on_base
        };

        canvas.draw_text(18, item_y + 12, item.short_code, text_col, 1);

        let (alpha, slide_x) = rail.label_stagger_state(idx, reduced_motion);
        if alpha > 0.15 && rail_w > 110 {
            canvas.draw_text_clipped(
                52 + slide_x,
                item_y + 12,
                item.label,
                text_col,
                1,
                Rect::new(48, item_y, rail_w - 84, 32),
            );
        }

        let badge = rail.badge_for(item.id);
        if badge > 0 {
            let badge_str = if badge > 99 {
                "99+".to_string()
            } else {
                badge.to_string()
            };
            let bw = (canvas.measure_text(&badge_str, crate::text::Weight::Medium, 7.0) as i32 + 8)
                .max(20);
            let bx = rail_w - bw - 10;
            let badge_rect = Rect::new(bx, item_y + 7, bw, 18);
            canvas.fill_rounded_rect(badge_rect, 9, theme.highlight);
            canvas.draw_text(bx + 4, item_y + 12, &badge_str, theme.text_on_highlight, 1);
        }
    }
}

pub(crate) fn paint_tooltip(
    rail: &NavRailState,
    canvas: &mut Canvas,
    rail_w: i32,
    theme: &ThemeTokens,
) {
    if rail.expanded {
        return;
    }
    if let Some(tip_idx) = rail.hovered_index.or(rail.focused_index) {
        let item = NAV_ITEMS[tip_idx.min(NAV_ITEMS.len() - 1)];
        let tip_y = NavRailState::item_slot_y(tip_idx, false).round() as i32;
        let tip_text = format!("{} ({})", item.label, item.shortcut);
        let tip_w = canvas.measure_text(&tip_text, crate::text::Weight::Regular, 7.0) as i32 + 16;
        let tip_rect = Rect::new(rail_w + 8, tip_y + 2, tip_w, 28);
        canvas.fill_rounded_rect(tip_rect, 6, theme.raised);
        canvas.stroke_rounded_rect(tip_rect, 6, theme.component_border);
        canvas.draw_text(rail_w + 16, tip_y + 12, &tip_text, theme.text_on_surface, 1);
    }
}
