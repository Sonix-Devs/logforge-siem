use super::gallery_scene::{column, event_rows, stat_row, Scene};
use crate::canvas::{Canvas, Rect};
use crate::theme::SeverityPalette;
use crate::widgets::*;
use logforge_core::domain::Severity;

pub(super) fn paint_overview(canvas: &mut Canvas, scene: &Scene) {
    stat_row(canvas, scene);
    let (table, rows, markers) = event_rows(scene.theme);
    table.render(
        canvas,
        Rect::new(
            scene.body.x,
            scene.body.y + 108,
            scene.body.w,
            scene.body.h - 108,
        ),
        &rows,
        &markers,
        "No events match this query yet.",
        scene.theme,
    );
}

pub(super) fn paint_search(canvas: &mut Canvas, scene: &Scene) {
    let body = scene.body;
    draw_text_input(
        canvas,
        Rect::new(body.x, body.y + 18, body.w - 208, 34),
        "Query",
        "severity >= high AND host:bastion01 AND message:\"Failed password\"",
        true,
        scene.theme,
    );
    draw_button(
        canvas,
        Rect::new(body.x + body.w - 192, body.y + 18, 88, 34),
        "Search",
        true,
        ControlState::Normal,
        scene.theme,
    );
    draw_button(
        canvas,
        Rect::new(body.x + body.w - 96, body.y + 18, 96, 34),
        "Save view",
        false,
        ControlState::Normal,
        scene.theme,
    );
    let (table, rows, markers) = event_rows(scene.theme);
    table.render(
        canvas,
        Rect::new(body.x, body.y + 76, body.w, body.h - 76),
        &rows,
        &markers,
        "No events match this query yet.",
        scene.theme,
    );
}

fn alert_table() -> DataTableState {
    DataTableState::new(vec![
        column("state", "State", 150, true),
        column("rule", "Rule", 280, false),
        column("count", "Events", 100, false),
        column("owner", "Owner", 180, false),
    ])
}

fn alert_rows() -> Vec<Vec<String>> {
    vec![
        vec![
            "New".to_string(),
            "Repeated failed SSH password".to_string(),
            "6".to_string(),
            "unassigned".to_string(),
        ],
        vec![
            "Acknowledged".to_string(),
            "Root login from a new address".to_string(),
            "1".to_string(),
            "k.mavrou".to_string(),
        ],
        vec![
            "In progress".to_string(),
            "Sudo where a login shell was expected".to_string(),
            "3".to_string(),
            "a.papadaki".to_string(),
        ],
    ]
}

pub(super) fn paint_alerts(canvas: &mut Canvas, scene: &Scene) {
    let body = scene.body;
    let mut cx = body.x;
    for severity in [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Informational,
    ] {
        cx += draw_severity_chip(canvas, cx, body.y + 8, severity, scene.theme) + 8;
    }
    draw_button(
        canvas,
        Rect::new(body.x + body.w - 184, body.y, 88, 32),
        "Assign",
        false,
        ControlState::Normal,
        scene.theme,
    );
    draw_button(
        canvas,
        Rect::new(body.x + body.w - 88, body.y, 88, 32),
        "Close alert",
        true,
        ControlState::Normal,
        scene.theme,
    );
    let critical = SeverityPalette::color(Severity::Critical, scene.theme.is_dark);
    let high = SeverityPalette::color(Severity::High, scene.theme.is_dark);
    alert_table().render(
        canvas,
        Rect::new(body.x, body.y + 52, body.w, body.h - 52),
        &alert_rows(),
        &[Some(critical), Some(high), None],
        "No open alerts.",
        scene.theme,
    );
}

pub(super) fn paint_cases(canvas: &mut Canvas, scene: &Scene) {
    let body = scene.body;
    let half = (body.w - 24) / 2;
    let (table, rows, markers) = event_rows(scene.theme);
    table.render(
        canvas,
        Rect::new(body.x, body.y, half, body.h),
        &rows,
        &markers,
        "No events linked to this case.",
        scene.theme,
    );
    draw_stat_tile(
        canvas,
        Rect::new(body.x + half + 24, body.y, half, 84),
        "Case CS-1042",
        "Credential stuffing on bastion01",
        "Open, owned by k.mavrou",
        false,
        scene.theme,
    );
    draw_text_input(
        canvas,
        Rect::new(body.x + half + 24, body.y + 140, half, 72),
        "Notes",
        "Blocked the source range and added a rule for the next attempt.",
        false,
        scene.theme,
    );
    draw_button(
        canvas,
        Rect::new(body.x + half + 24, body.y + 236, 84, 32),
        "Add note",
        true,
        ControlState::Normal,
        scene.theme,
    );
}

pub(super) fn paint_settings(canvas: &mut Canvas, scene: &Scene) {
    let body = scene.body;
    let mut y = body.y + 8;
    draw_switch(
        canvas,
        body.x,
        y,
        "Loopback TCP listener",
        false,
        false,
        scene.theme,
    );
    y += 32;
    draw_checkbox(
        canvas,
        body.x,
        y,
        "Redact secrets before writing",
        true,
        false,
        scene.theme,
    );
    y += 32;
    draw_checkbox(
        canvas,
        body.x,
        y,
        "Follow the system theme",
        true,
        false,
        scene.theme,
    );
    y += 40;
    draw_select(
        canvas,
        Rect::new(body.x, y, 260, 32),
        "Timezone",
        "UTC",
        true,
        scene.theme,
    );
    draw_select(
        canvas,
        Rect::new(body.x + 292, y, 260, 32),
        "Retention",
        "90 days",
        false,
        scene.theme,
    );
    y += 60;
    draw_button(
        canvas,
        Rect::new(body.x, y, 128, 32),
        "Save settings",
        true,
        ControlState::Focused,
        scene.theme,
    );
    draw_button(
        canvas,
        Rect::new(body.x + 144, y, 96, 32),
        "Cancel",
        false,
        ControlState::Normal,
        scene.theme,
    );
}

pub(super) fn paint_palette(canvas: &mut Canvas, scene: &Scene) {
    paint_overview(canvas, scene);
    let modal_w = 520.min(scene.width - 64);
    scene.panel(
        canvas,
        Rect::new((scene.width - modal_w) / 2, 56, modal_w, 216),
        20,
    );
    draw_command_palette(
        canvas,
        scene.width,
        "export",
        &[
            ("Export filtered events as CSV", "Ctrl+E"),
            ("Export the visible table as JSON", "Ctrl+Shift+E"),
            ("Open export settings", "Ctrl+,"),
            ("Copy a link to this search", "Ctrl+L"),
        ],
        0,
        scene.theme,
    );
}

pub(super) fn paint_empty(canvas: &mut Canvas, scene: &Scene) {
    paint_overview(canvas, scene);
    draw_screen_state_overlay(
        canvas,
        Rect::new(scene.body.x, scene.body.y + 300, scene.body.w, 200),
        &crate::widgets::ScreenLoadState::Empty {
            next_step: "Run logforge demo load, then search host:bastion01.".to_string(),
        },
        scene.theme,
    );
}

pub(super) fn paint_error(canvas: &mut Canvas, scene: &Scene) {
    paint_overview(canvas, scene);
    draw_screen_state_overlay(
        canvas,
        Rect::new(scene.body.x, scene.body.y + 300, scene.body.w, 200),
        &crate::widgets::ScreenLoadState::Error {
            message: "The database is locked by another writer.".to_string(),
            fix: "Close the other logforge process, then retry the query.".to_string(),
        },
        scene.theme,
    );
}
