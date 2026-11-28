//! Signature collapsible navigation rail (`src/ui/src/nav_rail.rs`).
//!
//! Implements every detail of Section 6.3:
//! - Expanded width `248 px`, collapsed width `64 px`, animated smoothly between states
//! - Staggered label entry (`25 ms` stagger per item, sliding in horizontally + fading in) and staggered exit
//! - Vertical sliding white raised tile (`#FFFFFF` in light, `#18223A` in dark) that glides between items and never jumps
//! - Exact 14-item ordering across Workspace, Detection, Operations, and System sections
//! - Open-alert and unread-notification counter badges visible in both expanded and collapsed modes
//! - Automatic collapse on narrow windows and instant transitions when `reduced_motion` is active

use crate::canvas::{Canvas, Rect};
use crate::motion::{
    ease_in_cubic, ease_out_cubic, Tween, MOTION_STANDARD_MS, RAIL_LABEL_STAGGER_MS,
};
use crate::theme::ThemeTokens;

pub const RAIL_EXPANDED_WIDTH: f32 = 248.0;
pub const RAIL_COLLAPSED_WIDTH: f32 = 64.0;
pub const NARROW_WINDOW_THRESHOLD: u32 = 960;

/// Logical rail section grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Workspace,
    Detection,
    Operations,
    System,
}

impl NavSection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Workspace => "Workspace",
            Self::Detection => "Detection",
            Self::Operations => "Operations",
            Self::System => "System",
        }
    }
}

/// Static definition of one navigation destination in exact Section 6.3 order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavItem {
    pub id: &'static str,
    pub label: &'static str,
    pub short_code: &'static str,
    pub shortcut: &'static str,
    pub section: NavSection,
}

/// Canonical 14 screens in Section 6.3 order.
pub const NAV_ITEMS: [NavItem; 14] = [
    NavItem {
        id: "overview",
        label: "Overview",
        short_code: "OV",
        shortcut: "Alt+1",
        section: NavSection::Workspace,
    },
    NavItem {
        id: "search",
        label: "Search",
        short_code: "SR",
        shortcut: "Alt+2",
        section: NavSection::Workspace,
    },
    NavItem {
        id: "saved_queries",
        label: "Saved Queries",
        short_code: "SQ",
        shortcut: "Alt+3",
        section: NavSection::Workspace,
    },
    NavItem {
        id: "sources",
        label: "Sources",
        short_code: "SC",
        shortcut: "Alt+4",
        section: NavSection::Workspace,
    },
    NavItem {
        id: "schema",
        label: "Schema",
        short_code: "SM",
        shortcut: "Alt+5",
        section: NavSection::Workspace,
    },
    NavItem {
        id: "detections",
        label: "Detections",
        short_code: "DT",
        shortcut: "Alt+6",
        section: NavSection::Detection,
    },
    NavItem {
        id: "alerts",
        label: "Alerts",
        short_code: "AL",
        shortcut: "Alt+7",
        section: NavSection::Detection,
    },
    NavItem {
        id: "cases",
        label: "Cases",
        short_code: "CS",
        shortcut: "Alt+8",
        section: NavSection::Detection,
    },
    NavItem {
        id: "dashboards",
        label: "Dashboards",
        short_code: "DB",
        shortcut: "Alt+9",
        section: NavSection::Operations,
    },
    NavItem {
        id: "retention",
        label: "Retention",
        short_code: "RT",
        shortcut: "Alt+0",
        section: NavSection::Operations,
    },
    NavItem {
        id: "notifications",
        label: "Notifications",
        short_code: "NF",
        shortcut: "Alt+N",
        section: NavSection::Operations,
    },
    NavItem {
        id: "audit",
        label: "Audit",
        short_code: "AU",
        shortcut: "Alt+A",
        section: NavSection::Operations,
    },
    NavItem {
        id: "settings",
        label: "Settings",
        short_code: "ST",
        shortcut: "Ctrl+,",
        section: NavSection::System,
    },
    NavItem {
        id: "about",
        label: "About",
        short_code: "AB",
        shortcut: "F1",
        section: NavSection::System,
    },
];

/// Stateful animated controller for the signature collapsible navigation rail.
#[derive(Debug, Clone)]
pub struct NavRailState {
    pub expanded: bool,
    pub selected_index: usize,
    pub focused_index: Option<usize>,
    pub hovered_index: Option<usize>,
    pub open_alerts_badge: u64,
    pub unread_notifications_badge: u64,
    width_tween: Tween,
    tile_y_tween: Tween,
    page_transition_ms: f32,
    stagger_elapsed_ms: f32,
}

impl NavRailState {
    pub fn new(expanded: bool, initial_screen: &str, window_width: u32) -> Self {
        let start_expanded = if window_width < NARROW_WINDOW_THRESHOLD {
            false
        } else {
            expanded
        };
        let selected_index = NAV_ITEMS
            .iter()
            .position(|item| item.id == initial_screen)
            .unwrap_or(0);
        let target_w = if start_expanded {
            RAIL_EXPANDED_WIDTH
        } else {
            RAIL_COLLAPSED_WIDTH
        };
        let initial_y = Self::item_slot_y(selected_index, start_expanded);
        Self {
            expanded: start_expanded,
            selected_index,
            focused_index: None,
            hovered_index: None,
            open_alerts_badge: 0,
            unread_notifications_badge: 0,
            width_tween: Tween::new(target_w, target_w, MOTION_STANDARD_MS, true),
            tile_y_tween: Tween::new(initial_y, initial_y, MOTION_STANDARD_MS, true),
            page_transition_ms: MOTION_STANDARD_MS,
            stagger_elapsed_ms: 1000.0,
        }
    }

    pub fn current_item(&self) -> NavItem {
        NAV_ITEMS[self.selected_index]
    }

    /// Toggles between expanded (248 px) and collapsed (64 px), restarting the staggered label sequence.
    pub fn toggle(&mut self, reduced_motion: bool) {
        self.expanded = !self.expanded;
        let next_w = if self.expanded {
            RAIL_EXPANDED_WIDTH
        } else {
            RAIL_COLLAPSED_WIDTH
        };
        self.width_tween
            .retarget(next_w, reduced_motion, self.expanded);
        let next_y = Self::item_slot_y(self.selected_index, self.expanded);
        self.tile_y_tween.retarget(next_y, reduced_motion, true);
        self.stagger_elapsed_ms = if reduced_motion { 1000.0 } else { 0.0 };
    }

    /// Selects a page by index; slides the white tile smoothly from the old item's current position to the new item.
    pub fn select_index(&mut self, index: usize, reduced_motion: bool) {
        let bounded = index.min(NAV_ITEMS.len() - 1);
        if bounded == self.selected_index {
            return;
        }
        self.selected_index = bounded;
        let target_y = Self::item_slot_y(bounded, self.expanded);
        self.tile_y_tween.retarget(target_y, reduced_motion, true);
        self.page_transition_ms = if reduced_motion {
            MOTION_STANDARD_MS
        } else {
            0.0
        };
    }

    pub fn select_by_id(&mut self, screen_id: &str, reduced_motion: bool) {
        if let Some(idx) = NAV_ITEMS.iter().position(|i| i.id == screen_id) {
            self.select_index(idx, reduced_motion);
        }
    }

    /// Advances width, sliding tile, label stagger, and page content crossfade/slide animations.
    pub fn tick(&mut self, dt_ms: f32, reduced_motion: bool) {
        self.width_tween.tick(dt_ms, reduced_motion);
        self.tile_y_tween.tick(dt_ms, reduced_motion);
        if reduced_motion {
            self.stagger_elapsed_ms = 1000.0;
            self.page_transition_ms = MOTION_STANDARD_MS;
        } else {
            self.stagger_elapsed_ms += dt_ms.max(0.0);
            self.page_transition_ms =
                (self.page_transition_ms + dt_ms.max(0.0)).min(MOTION_STANDARD_MS);
        }
    }

    pub fn current_width_px(&self, reduced_motion: bool) -> i32 {
        self.width_tween.value(reduced_motion).round() as i32
    }

    pub fn current_tile_y(&self, reduced_motion: bool) -> f32 {
        self.tile_y_tween.value(reduced_motion)
    }

    /// Computes `(opacity 0..=1, x_slide_offset_px)` for item `idx` according to the 25 ms per-item stagger.
    pub fn label_stagger_state(&self, idx: usize, reduced_motion: bool) -> (f32, i32) {
        if reduced_motion {
            return if self.expanded { (1.0, 0) } else { (0.0, -8) };
        }
        let delay = idx as f32 * RAIL_LABEL_STAGGER_MS;
        let local = ((self.stagger_elapsed_ms - delay) / 140.0).clamp(0.0, 1.0);
        if self.expanded {
            let alpha = ease_out_cubic(local);
            let slide = ((-8.0) * (1.0 - alpha)).round() as i32;
            (alpha, slide)
        } else {
            let gone = ease_in_cubic(local);
            let alpha = 1.0 - gone;
            let slide = ((-8.0) * gone).round() as i32;
            (alpha, slide)
        }
    }

    /// Content card upward slide offset (`0..=8 px`) during page transitions.
    pub fn content_slide_offset_y(&self, reduced_motion: bool) -> i32 {
        if reduced_motion || self.page_transition_ms >= MOTION_STANDARD_MS {
            return 0;
        }
        let p = ease_out_cubic((self.page_transition_ms / MOTION_STANDARD_MS).clamp(0.0, 1.0));
        ((1.0 - p) * 8.0).round() as i32
    }

    pub fn item_slot_y(index: usize, expanded: bool) -> f32 {
        let mut y = 88.0_f32;
        let mut prev_section: Option<NavSection> = None;
        for (i, item) in NAV_ITEMS.iter().enumerate() {
            if prev_section != Some(item.section) {
                y += if expanded { 20.0 } else { 8.0 };
                prev_section = Some(item.section);
            }
            if i == index {
                return y;
            }
            y += 36.0;
        }
        y
    }

    pub fn badge_for(&self, id: &str) -> u64 {
        match id {
            "alerts" => self.open_alerts_badge,
            "notifications" => self.unread_notifications_badge,
            _ => 0,
        }
    }

    /// Renders the complete navigation rail onto `canvas` using custom primitives only.
    pub fn render(
        &self,
        canvas: &mut Canvas,
        height: i32,
        theme: &ThemeTokens,
        reduced_motion: bool,
    ) {
        let rail_w = self.current_width_px(reduced_motion);
        canvas.fill_rect(Rect::new(0, 0, rail_w, height), theme.rail_sunken);
        canvas.fill_rect(Rect::new(rail_w - 1, 0, 1, height), theme.border);

        // Product mark tile + title
        let mark_rect = Rect::new(12, 12, 36, 36);
        canvas.fill_rounded_rect(mark_rect, 8, theme.brand);
        canvas.draw_text(20, 26, "LF", theme.text_on_brand, 1);
        if rail_w > 120 {
            canvas.draw_text(58, 24, "LogForge-SIEM", theme.text_on_base, 1);
        }

        // Collapse / Expand row
        let toggle_rect = Rect::new(12, 54, rail_w - 24, 26);
        canvas.stroke_rounded_rect(toggle_rect, 6, theme.border);
        canvas.draw_text(20, 63, "[||]", theme.text_on_base, 1);
        if rail_w > 120 {
            let toggle_txt = if self.expanded { "Collapse" } else { "Expand" };
            canvas.draw_text(58, 63, toggle_txt, theme.text_on_base, 1);
        }

        // Sliding white raised tile for selected item
        let tile_y = self.current_tile_y(reduced_motion).round() as i32;
        let tile_rect = Rect::new(8, tile_y, rail_w - 16, 32);
        if !theme.is_dark {
            // Soft subtle shadow under the raised white tile
            canvas.fill_rounded_rect(
                Rect::new(tile_rect.x, tile_rect.y + 2, tile_rect.w, tile_rect.h),
                8,
                theme.border,
            );
        }
        canvas.fill_rounded_rect(tile_rect, 8, theme.raised);
        canvas.stroke_rounded_rect(tile_rect, 8, theme.component_border);

        let mut prev_section: Option<NavSection> = None;
        for (idx, item) in NAV_ITEMS.iter().enumerate() {
            let item_y = Self::item_slot_y(idx, self.expanded).round() as i32;
            if prev_section != Some(item.section) {
                if self.expanded && rail_w > 140 {
                    canvas.draw_text(16, item_y - 12, item.section.label(), theme.text_on_base, 1);
                } else {
                    canvas.fill_rect(Rect::new(14, item_y - 5, rail_w - 28, 1), theme.border);
                }
                prev_section = Some(item.section);
            }

            if self.focused_index == Some(idx) {
                canvas.stroke_rounded_rect(
                    Rect::new(6, item_y - 2, rail_w - 12, 36),
                    8,
                    theme.brand,
                );
            }

            let text_col = if idx == self.selected_index {
                theme.text_on_surface
            } else {
                theme.text_on_base
            };

            canvas.draw_text(18, item_y + 12, item.short_code, text_col, 1);

            let (alpha, slide_x) = self.label_stagger_state(idx, reduced_motion);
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

            let badge = self.badge_for(item.id);
            if badge > 0 {
                let badge_str = if badge > 99 {
                    "99+".to_string()
                } else {
                    badge.to_string()
                };
                let bw = (badge_str.len() as i32 * 8 + 8).max(20);
                let bx = rail_w - bw - 10;
                let badge_rect = Rect::new(bx, item_y + 7, bw, 18);
                canvas.fill_rounded_rect(badge_rect, 9, theme.highlight);
                canvas.draw_text(bx + 4, item_y + 12, &badge_str, theme.text_on_highlight, 1);
            }
        }

        // Collapsed-mode tooltip on hover or keyboard focus
        if !self.expanded {
            if let Some(tip_idx) = self.hovered_index.or(self.focused_index) {
                let item = NAV_ITEMS[tip_idx.min(NAV_ITEMS.len() - 1)];
                let tip_y = Self::item_slot_y(tip_idx, false).round() as i32;
                let tip_text = format!("{} ({})", item.label, item.shortcut);
                let tip_w = tip_text.len() as i32 * 8 + 16;
                let tip_rect = Rect::new(rail_w + 8, tip_y + 2, tip_w, 28);
                canvas.fill_rounded_rect(tip_rect, 6, theme.raised);
                canvas.stroke_rounded_rect(tip_rect, 6, theme.component_border);
                canvas.draw_text(rail_w + 16, tip_y + 12, &tip_text, theme.text_on_surface, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_rail_staggers_labels_slides_tile_and_honors_narrow_and_reduced_motion() {
        let mut rail = NavRailState::new(true, "overview", 1280);
        assert_eq!(rail.current_width_px(false), 248);

        // Selecting Alerts (index 6) smoothly animates the white tile rather than jumping
        let start_y = rail.current_tile_y(false);
        rail.select_by_id("alerts", false);
        let mid_t0 = rail.current_tile_y(false);
        assert!((mid_t0 - start_y).abs() < 1.0, "tile must not jump at t=0");
        rail.tick(90.0, false);
        let mid_y = rail.current_tile_y(false);
        assert!(mid_y > start_y && mid_y < NavRailState::item_slot_y(6, true));
        rail.tick(200.0, false);
        assert!((rail.current_tile_y(false) - NavRailState::item_slot_y(6, true)).abs() < 0.5);

        // Collapse then re-open: verify 25ms stagger order across items
        rail.toggle(false);
        rail.tick(240.0, false);
        assert_eq!(rail.current_width_px(false), 64);

        rail.toggle(false);
        rail.tick(40.0, false);
        let (alpha_first, _) = rail.label_stagger_state(0, false);
        let (alpha_later, _) = rail.label_stagger_state(6, false);
        assert!(
            alpha_first > alpha_later,
            "earlier rail labels must appear ahead of later items during 25ms stagger"
        );

        // Narrow window starts collapsed automatically
        let narrow = NavRailState::new(true, "overview", 800);
        assert!(!narrow.expanded);
        assert_eq!(narrow.current_width_px(false), 64);

        // Reduced motion switches width and tile instantaneously
        let mut rm = NavRailState::new(true, "overview", 1280);
        rm.toggle(true);
        assert_eq!(rm.current_width_px(true), 64);
    }
}
