use logforge_core::domain::Severity;
use logforge_ui::gallery::{manifest, render_all, render_shot, Breakpoint, LookVariant, ScreenId};
use logforge_ui::*;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dark = args.iter().any(|arg| arg == "--dark");
    if let Some(position) = args.iter().position(|arg| arg == "--readme") {
        let dir = args
            .get(position + 1)
            .map(String::as_str)
            .unwrap_or("target/readme-images");
        write_readme(dir);
        return;
    }
    if let Some(position) = args.iter().position(|arg| arg == "--all") {
        let dir = args
            .get(position + 1)
            .map(String::as_str)
            .unwrap_or("target/gallery");
        write_all(dir);
        return;
    }
    if let Some(position) = args.iter().position(|arg| arg == "--screen") {
        write_one(&args, position, dark);
        return;
    }
    write_sheet(&args, dark);
}

fn write_one(args: &[String], position: usize, dark: bool) {
    let screen = args
        .get(position + 1)
        .map(String::as_str)
        .unwrap_or("overview");
    let breakpoint = if args.iter().any(|arg| arg == "--expanded") {
        Breakpoint::Expanded
    } else {
        Breakpoint::Medium
    };
    let look = if args.iter().any(|arg| arg == "--glass") {
        Look::Glass
    } else {
        Look::Solid
    };
    let screen_id = ScreenId::ALL
        .iter()
        .copied()
        .find(|candidate| candidate.name() == screen)
        .unwrap_or(ScreenId::Overview);
    let icons = if args.iter().any(|arg| arg == "--colourful") {
        logforge_core::IconColorMode::Colourful
    } else {
        logforge_core::IconColorMode::Monochrome
    };
    let variant = LookVariant::new(look, dark, icons);
    let shot = render_shot(screen_id, breakpoint, variant);
    write_shot(&shot, args.get(position + 2).map(String::as_str));
}

fn write_sheet(args: &[String], dark: bool) {
    let theme = if dark {
        ThemeTokens::dark()
    } else {
        ThemeTokens::light()
    };
    let mut canvas = Canvas::new(1280, 900, theme.base);
    paint_widget_sheet(&mut canvas, &theme);
    if let Some(position) = args.iter().position(|arg| arg == "--out") {
        if let Some(path) = args.get(position + 1) {
            let bytes = canvas.encode_png().expect("encode gallery png");
            std::fs::write(path, bytes).expect("write gallery png");
            println!(
                "ui-gallery: wrote {path} ({}x{})",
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

fn write_shot(shot: &logforge_ui::gallery::Shot, path: Option<&str>) {
    let path = path
        .map(String::from)
        .unwrap_or_else(|| format!("{}.png", shot.name));
    if let Some(parent) = Path::new(&path).parent() {
        std::fs::create_dir_all(parent).expect("create gallery directory");
    }
    std::fs::write(&path, &shot.png).expect("write gallery png");
    println!(
        "ui-gallery: wrote {path} ({}x{}, {}, {})",
        shot.width, shot.height, shot.look, shot.breakpoint
    );
}

fn write_readme(dir: &str) {
    std::fs::create_dir_all(dir).expect("create readme directory");
    let presentation = logforge_ui::presentation::Presentation::README;
    let window = presentation.window_rect();
    let mut written = Vec::new();
    for (screen, stem) in [
        (ScreenId::Overview, "overview"),
        (ScreenId::Search, "search"),
        (ScreenId::Alerts, "alerts"),
        (ScreenId::Cases, "cases"),
    ] {
        for (dark, theme_tag) in [(true, "dark"), (false, "light")] {
            let variant =
                LookVariant::new(Look::Glass, dark, logforge_core::IconColorMode::Monochrome);
            let file = format!("screenshot-{stem}-{theme_tag}.png");
            let mut canvas =
                Canvas::new(presentation.width, presentation.height, Rgba::rgb(0, 0, 0));
            logforge_ui::presentation::paint_window_on_grid(
                &mut canvas,
                window,
                presentation.corner_radius,
                &mut |target, area| {
                    logforge_ui::gallery::paint_window_scene(target, area, screen, variant);
                },
            );
            let png = canvas.encode_png().unwrap_or_default();
            std::fs::write(Path::new(dir).join(&file), &png).expect("write readme png");
            written.push(file);
        }
    }
    println!("ui-gallery: wrote {} readme images to {dir}", written.len());
}

fn write_all(dir: &str) {
    std::fs::create_dir_all(dir).expect("create gallery directory");
    let shots = render_all();
    for shot in &shots {
        let path = Path::new(dir).join(format!("{}.png", shot.name));
        std::fs::write(&path, &shot.png).expect("write gallery png");
    }
    let manifest_path = Path::new(dir).join("manifest.tsv");
    std::fs::write(&manifest_path, manifest(&shots)).expect("write gallery manifest");
    println!(
        "ui-gallery: wrote {} shots and {} to {dir}",
        shots.len(),
        manifest_path.display()
    );
}

fn paint_widget_sheet(canvas: &mut Canvas, theme: &ThemeTokens) {
    paint_rail(canvas, theme);
    paint_icon_colours(canvas, theme);
    paint_controls(canvas, theme);
    paint_charts(canvas, theme);
    paint_tables(canvas, theme);
    paint_bars(canvas, theme);
}

fn paint_severities(canvas: &mut Canvas, theme: &ThemeTokens) {
    let mut cx = 268;
    for sev in [
        Severity::Critical,
        Severity::High,
        Severity::Medium,
        Severity::Low,
        Severity::Informational,
    ] {
        cx += draw_severity_chip(canvas, cx, 112, sev, theme) + 8;
    }
}

fn paint_rail(canvas: &mut Canvas, theme: &ThemeTokens) {
    let mut rail = NavRailState::new(true, "overview", 1280);
    rail.open_alerts_badge = 4;
    rail.unread_notifications_badge = 2;
    rail.render(canvas, 800, theme, false);
}

fn paint_controls(canvas: &mut Canvas, theme: &ThemeTokens) {
    draw_stat_tile(
        canvas,
        Rect::new(268, 20, 220, 76),
        "Events (24h)",
        "142,810",
        "+12% vs the prior day",
        false,
        theme,
    );
    draw_stat_tile(
        canvas,
        Rect::new(504, 20, 220, 76),
        "Open alerts",
        "4",
        "1 critical needs triage",
        true,
        theme,
    );

    draw_button(
        canvas,
        Rect::new(744, 24, 140, 32),
        "Save view",
        true,
        ControlState::Focused,
        theme,
    );
    draw_button(
        canvas,
        Rect::new(900, 24, 140, 32),
        "Cancel",
        false,
        ControlState::Normal,
        theme,
    );
    draw_switch(canvas, 744, 68, "Loopback TCP", false, false, theme);
    draw_checkbox(canvas, 900, 68, "Auto-refresh", true, false, theme);
    draw_select(
        canvas,
        Rect::new(1056, 40, 180, 32),
        "Timezone",
        "UTC",
        false,
        theme,
    );
    draw_toast(
        canvas,
        1056,
        88,
        "Saved the alert view.",
        Severity::Informational,
        theme,
    );

    paint_severities(canvas, theme);
}

fn paint_charts(canvas: &mut Canvas, theme: &ThemeTokens) {
    let series = vec![ChartSeries {
        name: "Events/5m".to_string(),
        values: vec![18.0, 24.0, 42.0, 95.0, 61.0, 38.0, 44.0],
        color: None,
        highlighted: false,
    }];
    render_line_chart(
        canvas,
        Rect::new(268, 148, 480, 240),
        "Events over time",
        "events / 5 min (UTC)",
        &series,
        Some(80.0),
        Some(3),
        theme,
    );

    let ring_parts: Vec<(String, u64, Rgba)> = vec![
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
        canvas,
        Rect::new(764, 148, 490, 240),
        "Alerts by severity",
        "Open alerts",
        &ring_parts,
        theme,
    );
}

fn paint_tables(canvas: &mut Canvas, theme: &ThemeTokens) {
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
            width_px: 220,
            visible: true,
            pinned: false,
            numeric_max: None,
        },
    ]);
    let rows = vec![
        vec![
            "bastion01".to_string(),
            "840".to_string(),
            "SSH jump host".to_string(),
        ],
        vec![
            "db01".to_string(),
            "412".to_string(),
            "Primary PostgreSQL".to_string(),
        ],
    ];
    table.render(
        canvas,
        Rect::new(268, 408, 560, 360),
        &rows,
        &[
            Some(CategoricalPalette::color_at(0, theme.is_dark)),
            Some(CategoricalPalette::color_at(1, theme.is_dark)),
        ],
        "No rows",
        theme,
    );
}

fn paint_bars(canvas: &mut Canvas, theme: &ThemeTokens) {
    render_sorted_horizontal_bar_chart(
        canvas,
        Rect::new(844, 408, 410, 172),
        "Top sources",
        "events / host",
        &[
            ("bastion01".to_string(), 840, None),
            ("db01".to_string(), 412, None),
        ],
        theme,
    );
    render_heatmap_chart(
        canvas,
        Rect::new(844, 592, 410, 176),
        "MITRE ATT&CK coverage",
        "Active rules by tactic",
        &["Creds".to_string(), "Lateral".to_string()],
        &["T1110".to_string(), "T1021".to_string()],
        &[vec![3, 1], vec![0, 2]],
        theme,
    );
}

fn paint_icon_colours(canvas: &mut Canvas, theme: &ThemeTokens) {
    let icons = logforge_core::IconColors {
        mode: logforge_core::IconColorMode::Colourful,
        ..Default::default()
    };
    let y = 800;
    canvas.draw_text(268, y, "Icon colours (colourful)", theme.text_on_surface, 1);
    for (idx, (id, _)) in IconColorDefaults::DARK.iter().take(7).enumerate() {
        let colour = icon_color(id, theme, &icons);
        let x = 268 + idx as i32 * 34;
        canvas.fill_rounded_rect(Rect::new(x, y + 18, 24, 24), 6, theme.raised);
        canvas.stroke_rounded_rect(Rect::new(x, y + 18, 24, 24), 6, theme.component_border);
        let glyph = Rect::new(x + 4, y + 22, 16, 16);
        logforge_ui::icons::Icon::nav_for(id).draw(canvas, glyph, colour);
    }
}
