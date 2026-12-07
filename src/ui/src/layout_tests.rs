use crate::canvas::Canvas;
use crate::gallery::{render_shot, Breakpoint, LookVariant, ScreenId};
use crate::nav_rail::{NavRailState, RAIL_COLLAPSED_WIDTH, RAIL_EXPANDED_WIDTH};
use crate::theme::ThemeTokens;

fn snapshot(screen: ScreenId, breakpoint: Breakpoint) -> crate::canvas::LayoutSnapshot {
    let variant = LookVariant::new(
        crate::material::Look::Solid,
        true,
        logforge_core::IconColorMode::Monochrome,
    );
    let theme = variant.theme();
    let mut canvas = Canvas::new(breakpoint.width(), breakpoint.height(), theme.base);
    canvas.record_layout();
    crate::gallery_scene::paint_scene(&mut canvas, screen, breakpoint, variant, &theme);
    canvas.layout().cloned().unwrap_or_default()
}

fn texts(layout: &crate::canvas::LayoutSnapshot) -> Vec<&str> {
    layout.texts.iter().map(|run| run.text.as_str()).collect()
}

#[test]
fn every_screen_draws_inside_the_window() {
    for screen in ScreenId::ALL {
        for breakpoint in [Breakpoint::Medium, Breakpoint::Expanded] {
            let layout = snapshot(screen, breakpoint);
            let width = breakpoint.width() as i32;
            let height = breakpoint.height() as i32;
            assert!(!layout.texts.is_empty(), "{screen:?} drew no text");
            for run in &layout.texts {
                assert!(
                    run.x >= 0 && run.y >= 0 && run.x < width && run.y < height,
                    "{screen:?} text {:?} at ({}, {}) left the window",
                    run.text,
                    run.x,
                    run.y
                );
            }
        }
    }
}

#[test]
fn the_rail_is_on_the_left_and_the_body_starts_past_it() {
    let layout = snapshot(ScreenId::Overview, Breakpoint::Expanded);
    let rail_text = layout
        .texts
        .iter()
        .find(|run| run.text == "LogForge-SIEM")
        .expect("rail title");
    assert!(rail_text.x < RAIL_EXPANDED_WIDTH as i32);
    let body_text = layout.texts.iter().filter(|run| run.x > 200).count();
    assert!(body_text > 4, "the body drew only {body_text} texts");
    assert!(layout.rects.iter().any(|rect| rect.x >= 200));
}

#[test]
fn the_wide_layout_puts_more_on_one_row_than_the_narrow_one() {
    let wide = snapshot(ScreenId::Overview, Breakpoint::Expanded);
    let narrow = snapshot(ScreenId::Overview, Breakpoint::Medium);
    let wide_last_x = wide.texts.iter().map(|run| run.x).max().unwrap_or(0);
    let narrow_last_x = narrow.texts.iter().map(|run| run.x).max().unwrap_or(0);
    assert!(wide_last_x > narrow_last_x);
}

#[test]
fn the_measure_screen_keeps_its_four_stat_tiles() {
    let layout = snapshot(ScreenId::Overview, Breakpoint::Expanded);
    let labels = texts(&layout);
    for label in ["Events (24h)", "Open alerts", "Cases open", "Ingest lag"] {
        assert!(labels.contains(&label), "missing stat tile {label}");
    }
}

#[test]
fn the_search_screen_shows_the_query_and_both_buttons() {
    let layout = snapshot(ScreenId::Search, Breakpoint::Expanded);
    let labels = texts(&layout);
    assert!(labels.contains(&"Query"));
    assert!(labels.contains(&"Search"));
    assert!(labels.contains(&"Save view"));
    let joined = labels.join("|");
    assert!(joined.contains("severity >= high"));
}

#[test]
fn the_palette_screen_draws_its_items_on_top_of_the_overview() {
    let layout = snapshot(ScreenId::Palette, Breakpoint::Expanded);
    let labels = texts(&layout);
    assert!(labels.contains(&"Export filtered events as CSV"));
    assert!(labels.contains(&"Copy a link to this search"));
    assert!(labels.contains(&"Open alerts"));
}

#[test]
fn every_shot_has_the_expected_pixel_size() {
    for breakpoint in [Breakpoint::Medium, Breakpoint::Expanded] {
        for variant in LookVariant::ALL {
            let shot = render_shot(ScreenId::Alerts, breakpoint, variant);
            assert_eq!(shot.width, breakpoint.width());
            assert_eq!(shot.height, breakpoint.height());
        }
    }
}

#[test]
fn the_rail_paints_its_items_and_its_badges() {
    let theme = ThemeTokens::dark();
    let mut canvas = Canvas::new(1280, 800, theme.base);
    canvas.record_layout();
    let mut rail = NavRailState::new(true, "overview", 1280);
    rail.open_alerts_badge = 4;
    rail.unread_notifications_badge = 2;
    rail.render(&mut canvas, 800, &theme, false);
    let layout = canvas.layout().cloned().unwrap_or_default();
    let labels = texts(&layout);
    assert!(labels.contains(&"Overview"));
    let joined = labels.join("|");
    assert!(
        joined.contains("Alerts"),
        "rail did not draw the alerts item"
    );
    let has_badge = labels
        .iter()
        .filter(|label| label.len() <= 3 && label.chars().all(|c| c.is_ascii_digit()))
        .count();
    assert!(has_badge > 0, "no badge was drawn");
    let rail_texts: Vec<_> = layout
        .texts
        .iter()
        .filter(|run| run.x < RAIL_EXPANDED_WIDTH as i32)
        .collect();
    assert!(rail_texts.len() > 10);
}

#[test]
fn the_collapsed_rail_stays_narrow_and_keeps_its_short_codes() {
    let theme = ThemeTokens::dark();
    let mut canvas = Canvas::new(1280, 800, theme.base);
    canvas.record_layout();
    let rail = NavRailState::new(false, "overview", 1280);
    rail.render(&mut canvas, 800, &theme, true);
    let layout = canvas.layout().cloned().unwrap_or_default();
    let widest = layout.texts.iter().map(|run| run.x).max().unwrap_or(0);
    assert!(
        widest < RAIL_COLLAPSED_WIDTH as i32 + 16,
        "collapsed rail drew text at x={widest}"
    );
    assert!(!layout.texts.is_empty());
}

#[test]
fn reduced_motion_does_not_change_the_layout() {
    let theme = ThemeTokens::dark();
    let render = |reduced: bool| {
        let mut canvas = Canvas::new(1280, 800, theme.base);
        canvas.record_layout();
        let rail = NavRailState::new(true, "search", 1280);
        rail.render(&mut canvas, 800, &theme, reduced);
        canvas.layout().cloned().unwrap_or_default()
    };
    let moving = render(false);
    let still = render(true);
    assert_eq!(moving.texts.len(), still.texts.len());
}

#[test]
fn the_two_icon_modes_paint_visibly_different_rails_in_both_themes() {
    for dark in [true, false] {
        let mono = crate::gallery::render_shot(
            ScreenId::Overview,
            Breakpoint::Expanded,
            LookVariant::new(
                crate::material::Look::Glass,
                dark,
                logforge_core::IconColorMode::Monochrome,
            ),
        );
        let hue = crate::gallery::render_shot(
            ScreenId::Overview,
            Breakpoint::Expanded,
            LookVariant::new(
                crate::material::Look::Glass,
                dark,
                logforge_core::IconColorMode::Colourful,
            ),
        );
        assert_ne!(
            mono.png, hue.png,
            "colourful icons must paint a different image to monochrome ones (dark={dark})"
        );
    }
}

#[test]
fn colourful_rail_icons_carry_a_hue_in_both_themes() {
    for theme in [ThemeTokens::light(), ThemeTokens::dark()] {
        let icons = logforge_core::IconColors {
            mode: logforge_core::IconColorMode::Colourful,
            ..Default::default()
        };
        let hue = crate::theme::icon_color("alerts", &theme, &icons);
        let plain = crate::theme::icon_color(
            "alerts",
            &theme,
            &logforge_core::IconColors::default(),
        );
        assert_ne!(
            (hue.r, hue.g, hue.b),
            (plain.r, plain.g, plain.b),
            "a colourful rail icon must differ from the monochrome text colour"
        );
    }
}
