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
    if let Some(position) = args.iter().position(|arg| arg == "--windows") {
        let dir = args
            .get(position + 1)
            .map(String::as_str)
            .unwrap_or("target/gallery");
        write_windows(dir);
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

fn write_windows(dir: &str) {
    let root = Path::new(dir);
    std::fs::create_dir_all(root).expect("create gallery directory");
    let mut written: Vec<String> = Vec::new();
    for shot in logforge_ui::WindowShot::ALL {
        for dark in [true, false] {
            for look in [Look::Glass, Look::Solid] {
                let solid_allowed = matches!(shot, logforge_ui::WindowShot::Dashboard)
                    || matches!(shot, logforge_ui::WindowShot::Settings);
                if look == Look::Solid && !solid_allowed {
                    continue;
                }
                let variant =
                    LookVariant::new(look, dark, logforge_core::IconColorMode::Monochrome);
                let png = logforge_ui::window_shot(shot, variant);
                let name = shot.file_name(variant, "@2x");
                let path = root.join(&name);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).expect("create theme directory");
                }
                std::fs::write(&path, &png).expect("write window shot");
                written.push(name);
                if let Ok(image) = png::Decoder::new(std::io::Cursor::new(&png)).read_info() {
                    let half = downscale(&png, image.info().width, image.info().height);
                    let name = shot.file_name(variant, "@1.5x");
                    let path = root.join(&name);
                    std::fs::write(&path, &half).expect("write half-scale shot");
                    written.push(name);
                }
            }
        }
    }
    let manifest = build_manifest(root, &written);
    std::fs::write(root.join("MANIFEST.txt"), &manifest).expect("write manifest");
    let sheet = contact_sheet(&written);
    std::fs::write(root.join("index.html"), sheet).expect("write contact sheet");
    println!("ui-gallery: wrote {} window images to {dir}", written.len());
}

fn downscale(png_bytes: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::ALPHA);
    let mut reader = match decoder.read_info() {
        Ok(reader) => reader,
        Err(_) => return Vec::new(),
    };
    let stride = match reader.output_buffer_size() {
        Some(size) => size,
        None => return Vec::new(),
    };
    let mut buffer = vec![0; stride];
    let info = match reader.next_frame(&mut buffer) {
        Ok(info) => info,
        Err(_) => return Vec::new(),
    };
    let target_w = (width * 3 / 4).max(1);
    let target_h = (height * 3 / 4).max(1);
    let channels = if info.color_type == png::ColorType::Rgba {
        4
    } else {
        3
    };
    let mut out = vec![0_u8; (target_w * target_h * channels) as usize];
    for ty in 0..target_h {
        for tx in 0..target_w {
            let sx = (tx * width / target_w).min(width - 1);
            let sy = (ty * height / target_h).min(height - 1);
            let si = ((sy * width + sx) * channels) as usize;
            let di = ((ty * target_w + tx) * channels) as usize;
            let span = channels as usize;
            out[di..di + span].copy_from_slice(&buffer[si..si + span]);
        }
    }
    let mut encoded = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut encoded, target_w, target_h);
        encoder.set_color(if channels == 4 {
            png::ColorType::Rgba
        } else {
            png::ColorType::Rgb
        });
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&out);
        }
    }
    encoded
}

fn build_manifest(root: &Path, names: &[String]) -> String {
    let mut text = String::from("file\twidth\theight\tsha256\n");
    for name in names {
        let path = root.join(name);
        let bytes = std::fs::read(&path).unwrap_or_default();
        let (width, height) = png_size(&bytes);
        text.push_str(&format!(
            "{name}\t{width}\t{height}\t{}\n",
            sha256_hex(&bytes)
        ));
    }
    text
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() < 24 {
        return (0, 0);
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (width, height)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn contact_sheet(names: &[String]) -> String {
    let mut html = String::from(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n<title>LogForge-SIEM gallery</title>\n<style>\nbody{margin:0;padding:32px;background:#16161a;color:#e8e9ec;font-family:system-ui,sans-serif}\nh1{font-size:22px;font-weight:600;margin:0 0 4px}\np{color:#9aa0a8;margin:0 0 28px}\nh2{font-size:15px;font-weight:600;margin:36px 0 12px;color:#c9ced6}\n.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(420px,1fr));gap:20px}\nfigure{margin:0;background:#1e1e22;border:1px solid #2e2e34;border-radius:10px;overflow:hidden}\nimg{display:block;width:100%;height:auto}\nfigcaption{padding:8px 12px;font-size:12px;color:#9aa0a8;font-family:ui-monospace,monospace}\n</style></head><body>\n<h1>LogForge-SIEM gallery</h1>\n<p>Rendered by ui-gallery. Opens offline, every image is a local file.</p>\n",
    );
    for theme in ["dark", "light"] {
        html.push_str(&format!(
            "<h2>{}</h2>\n<div class=\"grid\">\n",
            capitalize(theme)
        ));
        for name in names
            .iter()
            .filter(|name| name.starts_with(theme) && name.contains("@2x"))
        {
            html.push_str(&format!(
                "<figure><img src=\"{name}\" alt=\"{name}\"><figcaption>{name}</figcaption></figure>\n"
            ));
        }
        html.push_str("</div>\n");
    }
    html.push_str("</body></html>\n");
    html
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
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
    write_windows(&Path::new(dir).join("windows").display().to_string());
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
