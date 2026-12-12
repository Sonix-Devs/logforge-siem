use crate::nav_rail::{NavRailState, NAV_ITEMS};
use crate::spring::{SpringConfig, SpringState};

pub const HOVER_INTENT_MS: f32 = 100.0;
pub const HOVER_CLOSE_MS: f32 = 250.0;
pub const LENS_STRETCH_PER_UNIT_PER_MS: f32 = 0.0006;
pub const LENS_MAX_STRETCH: f32 = 1.18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailKey {
    ArrowUp,
    ArrowDown,
    Home,
    End,
    Enter,
    Escape,
    Alt(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RailInput {
    hover_ms: f32,
    leave_ms: f32,
    hover_target: Option<usize>,
    pub focused_index: Option<usize>,
    lens_y: SpringState,
    pinned: bool,
}

impl Default for RailInput {
    fn default() -> Self {
        Self {
            hover_ms: 0.0,
            leave_ms: 0.0,
            hover_target: None,
            focused_index: None,
            lens_y: SpringState::at(0.0),
            pinned: true,
        }
    }
}

impl RailInput {
    pub fn with_lens(y: f32) -> Self {
        Self {
            lens_y: SpringState::at(y),
            ..Self::default()
        }
    }

    pub fn hover(&mut self, index: Option<usize>) {
        if self.hover_target == index {
            return;
        }
        self.hover_target = index;
        self.hover_ms = 0.0;
        self.leave_ms = 0.0;
    }

    pub fn tick(&mut self, rail: &mut NavRailState, dt_ms: f32, reduced_motion: bool) {
        let dt = dt_ms.max(0.0);
        match self.hover_target {
            Some(index) if !rail.expanded => {
                self.hover_ms += dt;
                if self.hover_ms >= HOVER_INTENT_MS {
                    rail.expand_over_content(reduced_motion);
                    self.lens_y.retarget(NavRailState::item_slot_y(index, true));
                }
            }
            None if rail.expanded && !self.pinned => {
                self.leave_ms += dt;
                if self.leave_ms >= HOVER_CLOSE_MS {
                    rail.collapse_to_icons(reduced_motion);
                }
            }
            _ => {
                self.hover_ms = 0.0;
                self.leave_ms = 0.0;
            }
        }
        let seconds = dt / 1000.0;
        self.lens_y.step(
            NavRailState::item_slot_y(rail.selected_index, rail.expanded),
            SpringConfig::MOVE,
            seconds,
        );
    }

    pub fn lens_y(&self, rail: &NavRailState, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return NavRailState::item_slot_y(rail.selected_index, rail.expanded);
        }
        self.lens_y.value
    }

    pub fn lens_scale_y(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return 1.0;
        }
        let stretch = (self.lens_y.velocity.abs() * LENS_STRETCH_PER_UNIT_PER_MS).min(1.0);
        (1.0 + stretch * (LENS_MAX_STRETCH - 1.0)).clamp(1.0, LENS_MAX_STRETCH)
    }

    pub fn set_pinned(&mut self, pinned: bool, rail: &mut NavRailState, reduced_motion: bool) {
        self.pinned = pinned;
        if pinned && !rail.expanded {
            rail.expand_over_content(reduced_motion);
        }
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn handle_key(
        &mut self,
        key: RailKey,
        rail: &mut NavRailState,
        reduced_motion: bool,
    ) -> Option<&'static str> {
        match key {
            RailKey::ArrowDown => {
                self.move_focus(rail, 1);
                None
            }
            RailKey::ArrowUp => {
                self.move_focus(rail, -1);
                None
            }
            RailKey::Home => {
                self.focused_index = Some(0);
                None
            }
            RailKey::End => {
                self.focused_index = Some(NAV_ITEMS.len() - 1);
                None
            }
            RailKey::Enter => self.activate_focused(rail, reduced_motion),
            RailKey::Escape => {
                if rail.expanded && !self.pinned {
                    rail.collapse_to_icons(reduced_motion);
                }
                self.focused_index = None;
                None
            }
            RailKey::Alt(digit) => self.activate_shortcut(digit, rail, reduced_motion),
        }
    }

    fn move_focus(&mut self, rail: &mut NavRailState, step: isize) {
        let current = self.focused_index.or(if rail.expanded {
            Some(rail.selected_index)
        } else {
            None
        });
        let len = NAV_ITEMS.len() as isize;
        let next = match current {
            Some(index) => (index as isize + step).rem_euclid(len),
            None => {
                if step > 0 {
                    0
                } else {
                    len - 1
                }
            }
        };
        self.focused_index = Some(next as usize);
    }

    fn activate_focused(
        &mut self,
        rail: &mut NavRailState,
        reduced_motion: bool,
    ) -> Option<&'static str> {
        let index = self.focused_index?;
        rail.select_index(index, reduced_motion);
        Some(NAV_ITEMS[index].id)
    }

    fn activate_shortcut(
        &mut self,
        digit: u8,
        rail: &mut NavRailState,
        reduced_motion: bool,
    ) -> Option<&'static str> {
        let zero_based = digit.checked_sub(1).filter(|value| *value < 9)?;
        let index = usize::from(zero_based);
        if index >= NAV_ITEMS.len() {
            return None;
        }
        rail.select_index(index, reduced_motion);
        Some(NAV_ITEMS[index].id)
    }
}

pub fn accessible_name(index: usize, badges: &dyn Fn(&str) -> u64) -> String {
    let item = NAV_ITEMS.get(index);
    match item {
        Some(item) => {
            let badge = badges(item.id);
            if badge > 0 {
                format!("{}, {} new", item.label, badge)
            } else {
                item.label.to_string()
            }
        }
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rail() -> NavRailState {
        NavRailState::new(false, "overview", 1280)
    }

    #[test]
    fn hover_expands_only_after_the_intent_delay() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.hover(Some(2));
        input.tick(&mut rail, 60.0, false);
        assert!(!rail.expanded, "expanded before the 100 ms delay");
        input.tick(&mut rail, 50.0, false);
        assert!(rail.expanded, "did not expand after the delay");
    }

    #[test]
    fn leaving_keeps_the_rail_open_for_a_quarter_second() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.set_pinned(false, &mut rail, false);
        input.hover(Some(1));
        input.tick(&mut rail, 120.0, false);
        assert!(rail.expanded);
        input.hover(None);
        input.tick(&mut rail, 200.0, false);
        assert!(rail.expanded, "closed before the 250 ms grace period");
        input.tick(&mut rail, 60.0, false);
        assert!(!rail.expanded, "stayed open after the grace period");
    }

    #[test]
    fn a_pinned_rail_does_not_close_when_the_pointer_leaves() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.set_pinned(true, &mut rail, false);
        input.hover(Some(1));
        input.tick(&mut rail, 120.0, false);
        input.hover(None);
        input.tick(&mut rail, 600.0, false);
        assert!(rail.expanded);
    }

    #[test]
    fn the_lens_stretches_while_it_travels_and_settles_flat() {
        let mut rail = rail();
        let mut input = RailInput::with_lens(NavRailState::item_slot_y(0, false));
        rail.select_index(9, false);
        input.tick(&mut rail, 16.0, false);
        let moving = input.lens_scale_y(false);
        assert!(moving > 1.0, "lens did not stretch: {moving}");
        assert!(moving <= LENS_MAX_STRETCH);
        for _ in 0..120 {
            input.tick(&mut rail, 16.0, false);
        }
        assert!((input.lens_scale_y(false) - 1.0).abs() < 0.001);
        assert!((input.lens_y(&rail, false) - NavRailState::item_slot_y(9, false)).abs() < 0.5);
    }

    #[test]
    fn the_lens_keeps_its_value_when_the_selection_changes_mid_flight() {
        let mut rail = rail();
        let mut input = RailInput::with_lens(NavRailState::item_slot_y(0, false));
        rail.select_index(8, false);
        input.tick(&mut rail, 60.0, false);
        let mid = input.lens_y(&rail, false);
        assert!(mid > NavRailState::item_slot_y(0, false));
        rail.select_index(2, false);
        let after = input.lens_y(&rail, false);
        assert!(
            (after - mid).abs() < 1e-6,
            "lens jumped instead of redirecting"
        );
    }

    #[test]
    fn reduced_motion_puts_the_lens_on_the_selection_at_once() {
        let mut rail = rail();
        let input = RailInput::with_lens(0.0);
        rail.select_index(5, false);
        assert_eq!(
            input.lens_y(&rail, true),
            NavRailState::item_slot_y(5, false)
        );
        assert_eq!(input.lens_scale_y(true), 1.0);
    }

    #[test]
    fn arrows_walk_the_items_and_wrap() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.handle_key(RailKey::ArrowDown, &mut rail, false);
        assert_eq!(input.focused_index, Some(0));
        input.handle_key(RailKey::ArrowUp, &mut rail, false);
        assert_eq!(input.focused_index, Some(NAV_ITEMS.len() - 1));
        input.handle_key(RailKey::ArrowDown, &mut rail, false);
        assert_eq!(input.focused_index, Some(0));
    }

    #[test]
    fn home_end_and_enter_move_the_selection() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.handle_key(RailKey::End, &mut rail, false);
        let selected = input.handle_key(RailKey::Enter, &mut rail, false);
        assert_eq!(selected, Some(NAV_ITEMS[NAV_ITEMS.len() - 1].id));
        assert_eq!(rail.selected_index, NAV_ITEMS.len() - 1);
        input.handle_key(RailKey::Home, &mut rail, false);
        assert_eq!(input.focused_index, Some(0));
    }

    #[test]
    fn alt_digits_select_the_first_nine_screens() {
        let mut rail = rail();
        let mut input = RailInput::default();
        assert_eq!(
            input.handle_key(RailKey::Alt(2), &mut rail, false),
            Some(NAV_ITEMS[1].id)
        );
        assert_eq!(rail.selected_index, 1);
        assert_eq!(
            input.handle_key(RailKey::Alt(1), &mut rail, false),
            Some(NAV_ITEMS[0].id)
        );
        assert_eq!(rail.selected_index, 0);
        assert_eq!(input.handle_key(RailKey::Alt(0), &mut rail, false), None);
    }

    #[test]
    fn escape_closes_an_unpinned_rail_and_clears_focus() {
        let mut rail = rail();
        let mut input = RailInput::default();
        input.set_pinned(false, &mut rail, false);
        input.hover(Some(1));
        input.tick(&mut rail, 120.0, false);
        input.handle_key(RailKey::ArrowDown, &mut rail, false);
        input.handle_key(RailKey::Escape, &mut rail, false);
        assert_eq!(input.focused_index, None);
        assert!(!rail.expanded);
    }

    #[test]
    fn accessible_names_carry_the_badge_count() {
        let badges = |id: &str| if id == "alerts" { 4 } else { 0 };
        let index = NAV_ITEMS.iter().position(|item| item.id == "alerts");
        let name = accessible_name(index.unwrap(), &badges);
        assert!(name.starts_with("Alerts"));
        assert!(name.contains("4 new"));
        assert_eq!(accessible_name(0, &badges), NAV_ITEMS[0].label);
    }
}
