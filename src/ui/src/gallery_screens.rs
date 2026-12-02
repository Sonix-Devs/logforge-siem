use super::gallery_scene::{column, event_rows, stat_row, Scene};
use crate::canvas::{Canvas, Rect};
use crate::theme::SeverityPalette;
use crate::widgets::*;
use logforge_core::domain::Severity;

pub(super) fn paint_overview(canvas: &mut Canvas, scene: &Scene) {
    stat_row(canvas, scene);
    let body = scene.body;
    let gap = 16;
    let top = body.y + 100;
    let working_h = body.y + body.h - top;
    let left_w = body.w * 62 / 100;
    let right_w = body.w - left_w - gap;
    let right_x = body.x + left_w + gap;

    let chart_h = (working_h * 52 / 100).max(180);
    let series = [
        crate::charts::ChartSeries {
            name: "Events".to_string(),
            values: overview_series(0.55, 0.22, 3.1),
            color: None,
            highlighted: true,
        },
        crate::charts::ChartSeries {
            name: "Alerts".to_string(),
            values: overview_series(0.20, 0.12, 1.7),
            color: Some(SeverityPalette::color(Severity::High, scene.theme.is_dark)),
            highlighted: false,
        },
    ];
    crate::charts::render_line_chart(
        canvas,
        Rect::new(body.x, top, left_w, chart_h),
        "Events over time",
        "Last 24 hours, one hour per point. Alerts overlaid.",
        &series,
        Some(240.0),
        Some(17),
        scene.theme,
    );

    let heat_y = top + chart_h + gap;
    let heat_h = (working_h - chart_h - gap * 2) / 2;
    crate::charts::render_heatmap_chart(
        canvas,
        Rect::new(body.x, heat_y, left_w, heat_h),
        "Severity by hour",
        "Every cell is one hour and one severity.",
        &[
            "Critical".to_string(),
            "High".to_string(),
            "Medium".to_string(),
            "Low".to_string(),
        ],
        &hour_labels(),
        &severity_cells(),
        scene.theme,
    );

    let hosts_y = top;
    crate::charts::render_sorted_horizontal_bar_chart(
        canvas,
        Rect::new(right_x, hosts_y, right_w, (working_h * 40 / 100).max(150)),
        "Top hosts",
        "By events in the last 24 hours.",
        &top_host_items(scene.theme),
        scene.theme,
    );
    crate::charts::render_sorted_horizontal_bar_chart(
        canvas,
        Rect::new(
            right_x,
            hosts_y + (working_h * 40 / 100).max(150) + gap,
            right_w,
            (working_h * 32 / 100).max(130),
        ),
        "Top rules",
        "Detections that fired most often.",
        &top_rule_items(scene.theme),
        scene.theme,
    );

    let (table, rows, markers) = event_rows(scene.theme);
    table.render(
        canvas,
        Rect::new(
            body.x,
            heat_y + heat_h + gap,
            body.w,
            (body.y + body.h - (heat_y + heat_h + gap)).max(80),
        ),
        &rows,
        &markers,
        "No events match this query yet.",
        scene.theme,
    );
}

fn overview_series(base: f64, swing: f64, speed: f64) -> Vec<f64> {
    (0..24)
        .map(|step| {
            let wave = (step as f64 / speed).sin() * 0.5 + 0.5;
            (base + wave * swing) * 1000.0
        })
        .collect()
}

fn hour_labels() -> Vec<String> {
    (0..24)
        .map(|hour| {
            if hour % 4 == 0 {
                format!("{hour:02}")
            } else {
                String::new()
            }
        })
        .collect()
}

fn severity_cells() -> Vec<Vec<u64>> {
    (0..4)
        .map(|row| {
            (0..24)
                .map(|hour| {
                    let wave = ((hour * 7 + row * 13) % 19) as u64;
                    (wave * (4 - row as u64)) / 2
                })
                .collect()
        })
        .collect()
}

fn top_host_items(
    theme: &crate::theme::ThemeTokens,
) -> Vec<(String, u64, Option<crate::theme::Rgba>)> {
    let accent = crate::theme::SeverityPalette::color(Severity::High, theme.is_dark);
    vec![
        ("srv04.corp.example".to_string(), 18_420, Some(accent)),
        ("srv11.corp.example".to_string(), 14_260, None),
        ("edge-gw-02".to_string(), 9_840, None),
        ("db-primary".to_string(), 6_310, None),
        ("vpn-concentrator".to_string(), 3_205, None),
        ("build-runner-7".to_string(), 1_180, None),
    ]
}

fn top_rule_items(
    theme: &crate::theme::ThemeTokens,
) -> Vec<(String, u64, Option<crate::theme::Rgba>)> {
    let critical = crate::theme::SeverityPalette::color(Severity::Critical, theme.is_dark);
    vec![
        ("Repeated auth failure".to_string(), 42, Some(critical)),
        ("Impossible travel".to_string(), 27, None),
        ("Privileged group change".to_string(), 18, None),
        ("Outbound spike".to_string(), 12, None),
        ("New listening port".to_string(), 7, None),
    ]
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
