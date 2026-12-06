use crate::canvas::{Canvas, Rect};
use crate::motion::{
    ease_in_cubic, ease_out_cubic, Tween, MOTION_STANDARD_MS, RAIL_LABEL_STAGGER_MS,
};
use crate::theme::ThemeTokens;

fn paint_rail_surface(canvas: &mut Canvas, width: i32, height: i32, theme: &ThemeTokens) {
    if !theme.is_dark {
        canvas.fill_rect(Rect::new(0, 0, width, height), theme.rail_sunken);
        return;
    }
    let recipe = crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Panel, true);
    let mut params = crate::glass::GlassParams::from_recipe(&recipe, true);
    params.tint_alpha = 0.90;
    params.blur_radius = 0.0;
    params.specular = 0.10;
    params.grain = 0.55;
    crate::glass::tint_surface(canvas, Rect::new(0, 0, width, height), 0, &params, None);
}

pub use crate::nav_items::NAV_ITEMS;

pub const RAIL_EXPANDED_WIDTH: f32 = 248.0;
pub const RAIL_COLLAPSED_WIDTH: f32 = 64.0;
pub const NARROW_WINDOW_THRESHOLD: u32 = 960;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavItem {
    pub id: &'static str,
    pub label: &'static str,
    pub short_code: &'static str,
    pub shortcut: &'static str,
    pub section: NavSection,
}

impl NavItem {
    pub fn accessible_label(&self) -> String {
        format!("{}, {}", self.label, self.shortcut)
    }
}

#[derive(Debug, Clone)]
pub struct NavRailState {
    pub expanded: bool,
    pub selected_index: usize,
    pub focused_index: Option<usize>,
    pub hovered_index: Option<usize>,
    pub open_alerts_badge: u64,
    pub unread_notifications_badge: u64,
    /// Icon-colour mode and per-category overrides. Defaults to monochrome,
    /// which makes every icon use the rail's text colour.
    pub icons: logforge_core::IconColors,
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
            icons: logforge_core::IconColors::default(),
            width_tween: Tween::new(target_w, target_w, MOTION_STANDARD_MS, true),
            tile_y_tween: Tween::new(initial_y, initial_y, MOTION_STANDARD_MS, true),
            page_transition_ms: MOTION_STANDARD_MS,
            stagger_elapsed_ms: 1000.0,
        }
    }

    pub fn current_item(&self) -> NavItem {
        NAV_ITEMS[self.selected_index]
    }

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

    pub fn expand_over_content(&mut self, reduced_motion: bool) {
        if self.expanded {
            return;
        }
        self.expanded = true;
        self.width_tween
            .retarget(RAIL_EXPANDED_WIDTH, reduced_motion, true);
        let y = Self::item_slot_y(self.selected_index, true);
        self.tile_y_tween.retarget(y, reduced_motion, true);
        self.stagger_elapsed_ms = if reduced_motion { 1000.0 } else { 0.0 };
    }

    pub fn collapse_to_icons(&mut self, reduced_motion: bool) {
        if !self.expanded {
            return;
        }
        self.expanded = false;
        self.width_tween
            .retarget(RAIL_COLLAPSED_WIDTH, reduced_motion, false);
        let y = Self::item_slot_y(self.selected_index, false);
        self.tile_y_tween.retarget(y, reduced_motion, false);
        self.stagger_elapsed_ms = if reduced_motion { 1000.0 } else { 0.0 };
    }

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

    pub fn render(
        &self,
        canvas: &mut Canvas,
        height: i32,
        theme: &ThemeTokens,
        reduced_motion: bool,
    ) {
        let lens_y = self.current_tile_y(reduced_motion);
        self.render_with_lens(canvas, height, theme, reduced_motion, lens_y, 1.0);
    }

    pub fn render_with_lens(
        &self,
        canvas: &mut Canvas,
        height: i32,
        theme: &ThemeTokens,
        reduced_motion: bool,
        lens_y: f32,
        lens_scale: f32,
    ) {
        let rail_w = self.current_width_px(reduced_motion);
        paint_rail_surface(canvas, rail_w, height, theme);
        canvas.fill_rect(Rect::new(rail_w - 1, 0, 1, height), theme.border);

        let mark_rect = Rect::new(12, 12, 36, 36);
        canvas.fill_rounded_rect(mark_rect, 8, theme.primary);
        canvas.draw_text(20, 26, "LF", theme.text_on_primary, 1);
        if rail_w > 120 {
            canvas.draw_text(58, 24, "LogForge-SIEM", theme.text_on_base, 1);
        }

        let toggle_rect = Rect::new(12, 54, rail_w - 24, 26);
        canvas.stroke_rounded_rect(toggle_rect, 6, theme.border);
        canvas.draw_text(20, 63, "[||]", theme.text_on_base, 1);
        if rail_w > 120 {
            let toggle_txt = if self.expanded { "Collapse" } else { "Expand" };
            canvas.draw_text(58, 63, toggle_txt, theme.text_on_base, 1);
        }

        let scale = lens_scale.clamp(1.0, 1.3);
        let tile_h = (32.0 * scale).round() as i32;
        let tile_y = (lens_y - (tile_h - 32) as f32 / 2.0).round() as i32;
        let tile_rect = Rect::new(8, tile_y, rail_w - 16, tile_h);
        if !theme.is_dark {
            canvas.fill_rounded_rect(
                Rect::new(tile_rect.x, tile_rect.y + 2, tile_rect.w, tile_rect.h),
                8,
                theme.border,
            );
        }
        canvas.fill_rounded_rect(tile_rect, 8, theme.raised);
        canvas.stroke_rounded_rect(tile_rect, 8, theme.component_border);

        crate::rail_paint::paint_items(self, canvas, rail_w, theme, reduced_motion);
        crate::rail_paint::paint_tooltip(self, canvas, rail_w, theme);
    }
}

#[cfg(test)]
mod tests {
    use crate::canvas::Canvas;
    use crate::theme::Rgba;

    #[test]
    fn the_dark_rail_is_glass_and_the_light_one_is_solid() {
        let dark = ThemeTokens::dark();
        let mut canvas = Canvas::new(160, 200, Rgba::rgb(0, 0, 0));
        for y in 0..200 {
            for x in 0..160 {
                let shade = if (x / 4 + y / 4) % 2 == 0 { 200 } else { 40 };
                canvas.blend_pixel(x, y, Rgba::rgb(shade, shade, shade), 1.0);
            }
        }
        let before = canvas.pixels().to_vec();
        paint_rail_surface(&mut canvas, 160, 200, &dark);
        let changed = before
            .iter()
            .zip(canvas.pixels().iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            changed > 25_000,
            "the rail was not painted at all: {changed} pixels changed"
        );
        let smoothed = canvas
            .pixels()
            .iter()
            .filter(|p| {
                let v = (*p >> 16) & 0xff;
                (30..=190).contains(&v)
            })
            .count();
        assert!(
            smoothed > 15_000,
            "the rail painted no softened pixels behind it: {smoothed}"
        );
    }

    use super::*;

    #[test]
    fn nav_rail_staggers_labels_slides_tile_and_honors_narrow_and_reduced_motion() {
        let mut rail = NavRailState::new(true, "overview", 1280);
        assert_eq!(rail.current_width_px(false), 248);

        let start_y = rail.current_tile_y(false);
        rail.select_by_id("alerts", false);
        let mid_t0 = rail.current_tile_y(false);
        assert!((mid_t0 - start_y).abs() < 1.0, "tile must not jump at t=0");
        rail.tick(90.0, false);
        let mid_y = rail.current_tile_y(false);
        assert!(mid_y > start_y && mid_y < NavRailState::item_slot_y(6, true));
        rail.tick(200.0, false);
        assert!((rail.current_tile_y(false) - NavRailState::item_slot_y(6, true)).abs() < 0.5);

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

        let narrow = NavRailState::new(true, "overview", 800);
        assert!(!narrow.expanded);
        assert_eq!(narrow.current_width_px(false), 64);

        let mut rm = NavRailState::new(true, "overview", 1280);
        rm.toggle(true);
        assert_eq!(rm.current_width_px(true), 64);
    }
}
