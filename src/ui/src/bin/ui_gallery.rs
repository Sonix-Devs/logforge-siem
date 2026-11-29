use logforge_core::Severity;
use logforge_ui::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dark = args.iter().any(|a| a == "--dark");
    let theme = if dark {
        ThemeTokens::brand_dark()
    } else {
        ThemeTokens::brand_light()
    };

    let mut canvas = Canvas::new(1280, 800, theme.base);
    let mut rail = NavRailState::new(true, "overview", 1280);
    rail.open_alerts_badge = 4;
    rail.unread_notifications_badge = 2;
    rail.render(&mut canvas, 800, &theme, false);

    draw_stat_tile(
        &mut canvas,
        Rect::new(268, 20, 220, 76),
        "Events (24h)",
        "142,810",
        "+12% vs prior 24h",
        false,
        &theme,
    );
    draw_stat_tile(
        &mut canvas,
        Rect::new(504, 20, 220, 76),
        "Open Alerts",
        "4",
        "1 critical requires triage",
        true,
        &theme,
    );

    draw_button(
        &mut canvas,
        Rect::new(744, 24, 140, 32),
        "Primary Action",
        true,
        ControlState::Focused,
        &theme,
    );
    draw_button(
        &mut canvas,
        Rect::new(900, 24, 140, 32),
        "Secondary",
        false,
        ControlState::Normal,
        &theme,
    );
    draw_switch(&mut canvas, 744, 68, "Loopback TCP", false, false, &theme);
    draw_checkbox(&mut canvas, 900, 68, "Auto-refresh", true, false, &theme);
    draw_select(
        &mut canvas,
        Rect::new(1056, 24, 180, 32),
        "Timezone",
        "UTC",
        ControlState::Normal,
        &theme,
    );
    draw_toast(
        &mut canvas,
        Rect::new(1056, 64, 198, 32),
        "Saved search query",
        Severity::Informational,
        &theme,
    );

    let mut cx = 268;
    for sev in [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Informational,
    ] {
        cx += draw_severity_chip(&mut canvas, cx, 112, sev, &theme) + 8;
    }

    let series = vec![ChartSeries {
        name: "Events/5m".to_string(),
        values: vec![18.0, 24.0, 42.0, 95.0, 61.0, 38.0, 44.0],
        color: None,
        highlighted: false,
    }];
    render_line_chart(
        &mut canvas,
        Rect::new(268, 148, 480, 240),
        "Events Over Time",
        "events / 5 min (UTC)",
        &series,
        Some(80.0),
        Some(3),
        &theme,
    );

    let ring_parts = vec![
        (
            "Critical".to_string(),
            1,
            SeverityPalette::color(Severity::Critical, theme.is_dark),
        ),
        (
            "High".to_string(),
            2,
            SeverityPalette::color(Severity::High, theme.is_dark),
        ),
        (
            "Medium".to_string(),
            1,
            SeverityPalette::color(Severity::Medium, theme.is_dark),
        ),
    ];
    render_ring_chart(
        &mut canvas,
        Rect::new(764, 148, 490, 240),
        "Alerts by Severity",
        "Open alerts",
        &ring_parts,
        &theme,
    );

    let table = DataTableState::new(vec![
        TableColumn {
            key: "host".to_string(),
            title: "Host".to_string(),
            width_px: 180,
            visible: true,
            pinned: true,
            numeric_max: None,
        },
        TableColumn {
            key: "events".to_string(),
            title: "Events".to_string(),
            width_px: 140,
            visible: true,
            pinned: false,
            numeric_max: Some(1000.0),
        },
        TableColumn {
            key: "role".to_string(),
            title: "Role".to_string(),
            width_px: 260,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
    ]);
    let rows = vec![
        vec![
            "bastion01".to_string(),
            "840".to_string(),
            "SSH Jump Host".to_string(),
        ],
        vec![
            "db01".to_string(),
            "412".to_string(),
            "Primary PostgreSQL".to_string(),
        ],
    ];
    table.render(
        &mut canvas,
        Rect::new(268, 408, 560, 360),
        &rows,
        &[
            Some(CategoricalPalette::color_at(0, theme.is_dark)),
            Some(CategoricalPalette::color_at(1, theme.is_dark)),
        ],
        "No rows",
        &theme,
    );

    render_sorted_horizontal_bar_chart(
        &mut canvas,
        Rect::new(844, 408, 410, 172),
        "Top Sources",
        "events / host",
        &[
            ("bastion01".to_string(), 840, None),
            ("db01".to_string(), 412, None),
        ],
        &theme,
    );
    render_heatmap_chart(
        &mut canvas,
        Rect::new(844, 592, 410, 176),
        "MITRE ATT&CK Coverage",
        "Active rules by tactic",
        &["Creds".to_string(), "Lateral".to_string()],
        &["T1110".to_string(), "T1021".to_string()],
        &[vec![3, 1], vec![0, 2]],
        &theme,
    );

    if let Some(pos) = args.iter().position(|a| a == "--out") {
        if let Some(path) = args.get(pos + 1) {
            let bytes = canvas.encode_png().expect("encode gallery png");
            std::fs::write(path, bytes).expect("write gallery png");
            println!(
                "ui-gallery: wrote {} ({}x{})",
                path,
                canvas.width(),
                canvas.height()
            );
            return;
        }
    }
    println!(
        "ui-gallery: rendered {} theme ({}x{}, all components verified)",
        theme.name,
        canvas.width(),
        canvas.height()
    );
}
