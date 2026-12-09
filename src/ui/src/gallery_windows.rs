use crate::canvas::{Canvas, Rect};
use crate::gallery::LookVariant;
use crate::interior::{badge, hairline, icon, label, panel};
use crate::material::Look;
use crate::theme::{Rgba, SeverityPalette, ThemeTokens};
use logforge_core::domain::Severity as Sev;
use logforge_core::IconColorMode;

pub const LOGICAL_WIDTH: i32 = 1600;
pub const LOGICAL_HEIGHT: i32 = 1000;
pub const SCALE: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    Dashboard,
    Search,
    EventDetail,
    Detections,
    Timeline,
    Cases,
    CaseDetail,
    Reports,
    Settings,
    Import,
    Empty,
    RailHover,
}

impl Shot {
    pub const ALL: [Self; 12] = [
        Self::Dashboard,
        Self::Search,
        Self::EventDetail,
        Self::Detections,
        Self::Timeline,
        Self::Cases,
        Self::CaseDetail,
        Self::Reports,
        Self::Settings,
        Self::Import,
        Self::Empty,
        Self::RailHover,
    ];

    pub fn number(self) -> u32 {
        match self {
            Self::Dashboard => 1,
            Self::Search => 2,
            Self::EventDetail => 3,
            Self::Detections => 4,
            Self::Timeline => 5,
            Self::Cases => 6,
            Self::CaseDetail => 7,
            Self::Reports => 8,
            Self::Settings => 9,
            Self::Import => 10,
            Self::Empty => 11,
            Self::RailHover => 12,
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Search => "search-results",
            Self::EventDetail => "event-detail",
            Self::Detections => "detections",
            Self::Timeline => "correlation-timeline",
            Self::Cases => "cases",
            Self::CaseDetail => "case-detail",
            Self::Reports => "reports",
            Self::Settings => "settings",
            Self::Import => "import-wizard",
            Self::Empty => "empty-state",
            Self::RailHover => "rail-hover",
        }
    }

    pub fn file_name(self, variant: LookVariant, suffix: &str) -> String {
        let theme = if variant.dark { "dark" } else { "light" };
        let look = match variant.look {
            Look::Glass => "glass",
            Look::Solid => "solid",
        };
        format!(
            "{theme}/{number:02}-{slug}-{look}{suffix}.png",
            number = self.number(),
            slug = self.slug(),
        )
    }

    pub fn gallery_names(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Search => "Search results",
            Self::EventDetail => "Event detail",
            Self::Detections => "Detections",
            Self::Timeline => "Correlation timeline",
            Self::Cases => "Cases",
            Self::CaseDetail => "Case detail",
            Self::Reports => "Reports",
            Self::Settings => "Settings",
            Self::Import => "Import wizard",
            Self::Empty => "Empty state",
            Self::RailHover => "Navigation rail",
        }
    }
}

trait Position {
    fn at(self) -> f32;
}

impl Position for i32 {
    fn at(self) -> f32 {
        self as f32
    }
}

impl Position for f32 {
    fn at(self) -> f32 {
        self
    }
}

fn text(
    canvas: &mut Canvas,
    x: impl Position,
    y: impl Position,
    message: &str,
    colour: Rgba,
    size: f32,
) {
    paint_text(
        canvas,
        x.at(),
        y.at(),
        message,
        colour,
        crate::text::Weight::Regular,
        size,
    );
}

fn strong(
    canvas: &mut Canvas,
    x: impl Position,
    y: impl Position,
    message: &str,
    colour: Rgba,
    size: f32,
) {
    paint_text(
        canvas,
        x.at(),
        y.at(),
        message,
        colour,
        crate::text::Weight::Medium,
        size,
    );
}

fn mono(
    canvas: &mut Canvas,
    x: impl Position,
    y: impl Position,
    message: &str,
    colour: Rgba,
    size: f32,
) {
    crate::interior::label(
        canvas,
        x.at(),
        y.at(),
        message,
        colour,
        crate::text::Family::Mono,
        crate::text::Weight::Regular,
        size,
    );
}

fn paint_text(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    message: &str,
    colour: Rgba,
    weight: crate::text::Weight,
    size: f32,
) {
    crate::interior::label(
        canvas,
        x,
        y,
        message,
        colour,
        crate::text::Family::Ui,
        weight,
        size,
    );
}

pub fn window_shot(shot: Shot, variant: LookVariant) -> Vec<u8> {
    let theme = variant.theme();
    let mut canvas = Canvas::at_device_scale(
        LOGICAL_WIDTH as u32,
        LOGICAL_HEIGHT as u32,
        SCALE,
        theme.base,
    );
    let frame = crate::frame::WindowFrame::new(LOGICAL_WIDTH, LOGICAL_HEIGHT, 48, 12);
    let frame_theme = if variant.dark {
        crate::frame::Theme::Dark
    } else {
        crate::frame::Theme::Light
    };
    crate::frame::paint_frame(&mut canvas, frame, frame_theme, "LogForge-SIEM");
    let content = frame.content_rect();
    paint_shell(&mut canvas, content, &theme, shot, variant);
    canvas
        .encode_png_rgba(theme.base)
        .unwrap_or_else(|error| panic!("encode {shot:?}: {error}"))
}

fn paint_shell(
    canvas: &mut Canvas,
    area: Rect,
    theme: &ThemeTokens,
    shot: Shot,
    variant: LookVariant,
) {
    canvas.fill_rect_clipped(area, theme.base, area);
    let rail_width = paint_rail(canvas, area, theme, shot, variant);
    let top = Rect::new(area.x + rail_width, area.y, area.w - rail_width, 52);
    paint_top_bar(canvas, top, theme, shot, variant);
    let body = Rect::new(
        area.x + rail_width,
        area.y + 52,
        area.w - rail_width,
        area.h - 52,
    );
    match shot {
        Shot::Dashboard => dashboard(canvas, body, theme),
        Shot::Search => search(canvas, body, theme),
        Shot::EventDetail => event_detail(canvas, body, theme),
        Shot::Detections => detections(canvas, body, theme),
        Shot::Timeline => timeline(canvas, body, theme),
        Shot::Cases => cases(canvas, body, theme),
        Shot::CaseDetail => case_detail(canvas, body, theme),
        Shot::Reports => reports(canvas, body, theme),
        Shot::Settings => settings(canvas, body, theme, variant),
        Shot::Import => import_wizard(canvas, body, theme),
        Shot::Empty => empty(canvas, body, theme),
        Shot::RailHover => dashboard(canvas, body, theme),
    }
}

const RAIL_EXPANDED: i32 = 248;

fn paint_rail(
    canvas: &mut Canvas,
    area: Rect,
    theme: &ThemeTokens,
    shot: Shot,
    variant: LookVariant,
) -> i32 {
    let width = RAIL_EXPANDED;
    let rail = Rect::new(area.x, area.y, width, area.h);
    canvas.fill_rect_clipped(rail, theme.rail_sunken, area);
    canvas.fill_rect(
        Rect::new(rail.x + rail.w - 1, rail.y, 1, rail.h),
        theme.border,
    );

    label(
        canvas,
        (rail.x + 20) as f32,
        (rail.y + 18) as f32,
        "LOG FORGE",
        theme.text_on_base,
        crate::text::Family::Ui,
        crate::text::Weight::Semibold,
        11.0,
    );
    hairline(canvas, rail.x + 16, rail.y + 54, rail.w - 32, theme.border);

    let items = [
        (crate::icons::Icon::Overview, "Overview", "14.2k"),
        (crate::icons::Icon::Search, "Search", ""),
        (crate::icons::Icon::SavedQueries, "Saved queries", "6"),
        (crate::icons::Icon::Sources, "Sources", "4"),
        (crate::icons::Icon::Schema, "Schema", ""),
        (crate::icons::Icon::Detections, "Detections", "12"),
        (crate::icons::Icon::Alerts, "Alerts", "4"),
        (crate::icons::Icon::Cases, "Cases", "3"),
        (crate::icons::Icon::Dashboards, "Dashboards", ""),
        (crate::icons::Icon::Retention, "Retention", ""),
        (crate::icons::Icon::Notifications, "Notifications", "2"),
        (crate::icons::Icon::Audit, "Audit", ""),
    ];
    let active = match shot {
        Shot::Search => 1,
        Shot::EventDetail => 1,
        Shot::Detections => 5,
        Shot::Timeline => 6,
        Shot::Cases => 7,
        Shot::CaseDetail => 7,
        Shot::Reports => 8,
        Shot::Settings => 12,
        _ => 0,
    };
    let hover = if shot == Shot::RailHover {
        Some(5)
    } else {
        None
    };
    let icons = variant.icon_colors();
    let mut y = rail.y + 66;
    for (index, (glyph, title, count)) in items.iter().enumerate() {
        let row = Rect::new(rail.x + 10, y, rail.w - 20, 38);
        if let Some(hover_index) = hover {
            if index == hover_index {
                panel(canvas, row, 9, theme, variant.preference());
            }
        } else if index == active {
            panel(canvas, row, 9, theme, variant.preference());
        }
        let colour = if index == active {
            theme.text_on_surface
        } else {
            crate::theme::icon_color(nav_slug(index), theme, &icons)
        };
        icon(canvas, *glyph, row.x + 12, row.y + 9, 20, colour);
        label(
            canvas,
            (row.x + 44) as f32,
            (row.y + 10) as f32,
            title,
            if index == active {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            crate::text::Family::Ui,
            crate::text::Weight::Medium,
            13.5,
        );
        if !count.is_empty() {
            label(
                canvas,
                (row.x + row.w - 34) as f32,
                (row.y + 11) as f32,
                count,
                theme.text_secondary,
                crate::text::Family::Mono,
                crate::text::Weight::Regular,
                11.5,
            );
        }
        y += 40;
    }

    if shot == Shot::RailHover {
        let lens_y = rail.y + 66 + 5 * 40;
        let lens = Rect::new(rail.x + 6, lens_y - 3, rail.w - 12, 44);
        canvas.stroke_squircle(lens, 11, 0.6, Rgba::new(120, 170, 255, 90));
    }

    let footer_y = rail.y + rail.h - 52;
    hairline(canvas, rail.x + 16, footer_y, rail.w - 32, theme.border);
    icon(
        canvas,
        crate::icons::Icon::Settings,
        rail.x + 20,
        footer_y + 14,
        18,
        theme.text_secondary,
    );
    label(
        canvas,
        (rail.x + 48) as f32,
        (footer_y + 15) as f32,
        "Settings",
        theme.text_on_base,
        crate::text::Family::Ui,
        crate::text::Weight::Regular,
        13.0,
    );
    width
}

fn accent(theme: &ThemeTokens) -> Rgba {
    SeverityPalette::color(Sev::Informational, theme.is_dark)
}

fn nav_slug(index: usize) -> &'static str {
    match index {
        0 => "overview",
        1 => "search",
        2 => "saved_queries",
        3 => "sources",
        4 => "schema",
        5 => "detections",
        6 => "alerts",
        7 => "cases",
        8 => "dashboards",
        9 => "retention",
        10 => "notifications",
        11 => "audit",
        _ => "settings",
    }
}

fn paint_top_bar(
    canvas: &mut Canvas,
    bar: Rect,
    theme: &ThemeTokens,
    shot: Shot,
    variant: LookVariant,
) {
    canvas.fill_rect_clipped(bar, theme.raised, bar);
    canvas.fill_rect(Rect::new(bar.x, bar.y + bar.h - 1, bar.w, 1), theme.border);
    let title = match shot {
        Shot::Dashboard | Shot::RailHover => "Dashboard",
        Shot::Search | Shot::EventDetail => "Search",
        Shot::Detections => "Detections",
        Shot::Timeline => "Correlation",
        Shot::Cases | Shot::CaseDetail => "Cases",
        Shot::Reports => "Reports",
        Shot::Settings => "Settings",
        Shot::Import => "Import",
        Shot::Empty => "Overview",
    };
    label(
        canvas,
        (bar.x + 24) as f32,
        (bar.y + 13) as f32,
        title,
        theme.text_on_surface,
        crate::text::Family::Ui,
        crate::text::Weight::Semibold,
        17.0,
    );
    let chip = Rect::new(bar.x + 150, bar.y + 12, 420, 28);
    canvas.fill_rounded_rect(chip, 8, theme.surface);
    canvas.stroke_rounded_rect(chip, 8, theme.border);
    icon(
        canvas,
        crate::icons::Icon::Search,
        chip.x + 8,
        chip.y + 6,
        16,
        theme.text_secondary,
    );
    let query = match shot {
        Shot::Search | Shot::EventDetail => "host:srv-web-04 AND outcome:failure",
        Shot::Detections => "severity:high OR severity:critical",
        _ => "*",
    };
    label(
        canvas,
        (chip.x + 32) as f32,
        (chip.y + 6) as f32,
        query,
        theme.text_on_base,
        crate::text::Family::Mono,
        crate::text::Weight::Regular,
        12.5,
    );
    let right = bar.x + bar.w - 24;
    badge(
        canvas,
        (right - 96) as f32,
        (bar.y + 16) as f32,
        "4 alerts",
        SeverityPalette::color(Sev::High, theme.is_dark),
        theme.base,
        11.5,
    );
    let _ = variant;
}

fn page_title(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens, title: &str, subtitle: &str) {
    label(
        canvas,
        (body.x + 28) as f32,
        (body.y + 22) as f32,
        title,
        theme.text_on_surface,
        crate::text::Family::Ui,
        crate::text::Weight::Semibold,
        22.0,
    );
    label(
        canvas,
        (body.x + 28) as f32,
        (body.y + 54) as f32,
        subtitle,
        theme.text_secondary,
        crate::text::Family::Ui,
        crate::text::Weight::Regular,
        13.0,
    );
}

fn dashboard(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Dashboard",
        "Last 24 hours, 1,014,882 events, 4 sources online",
    );
    let tiles = [
        (
            "Events",
            "1,014,882",
            "+4.2%",
            SeverityPalette::color(Sev::Informational, theme.is_dark),
        ),
        (
            "Alerts",
            "37",
            "12 new",
            SeverityPalette::color(Sev::High, theme.is_dark),
        ),
        (
            "Open cases",
            "3",
            "1 overdue",
            SeverityPalette::color(Sev::Medium, theme.is_dark),
        ),
        (
            "Ingest lag",
            "0.8 s",
            "steady",
            SeverityPalette::color(Sev::Low, theme.is_dark),
        ),
    ];
    let tile_w = (body.w - 28 * 2 - 3 * 16) / 4;
    for (index, (name, value, delta, colour)) in tiles.iter().enumerate() {
        let rect = Rect::new(
            body.x + 28 + index as i32 * (tile_w + 16),
            body.y + 84,
            tile_w,
            96,
        );
        panel(
            canvas,
            rect,
            10,
            theme,
            crate::material::LookPreference::Automatic,
        );
        strong(
            canvas,
            rect.x + 16,
            rect.y + 14,
            name,
            theme.text_secondary,
            12.0,
        );
        strong(
            canvas,
            rect.x + 16,
            rect.y + 36,
            value,
            theme.text_on_surface,
            26.0,
        );
        mono(canvas, rect.x + 16, rect.y + 70, delta, *colour, 11.5);
    }

    let chart = Rect::new(body.x + 28, body.y + 196, (body.w - 28 * 2) * 60 / 100, 280);
    panel(
        canvas,
        chart,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        chart.x + 16,
        chart.y + 14,
        "Events per hour",
        theme.text_on_surface,
        13.0,
    );
    let series = [
        38.0, 41.0, 36.0, 44.0, 52.0, 61.0, 58.0, 66.0, 72.0, 69.0, 75.0, 81.0, 77.0, 84.0, 79.0,
        88.0, 92.0, 86.0, 90.0, 95.0, 89.0, 93.0, 97.0, 91.0,
    ];
    let plot = Rect::new(chart.x + 16, chart.y + 44, chart.w - 32, chart.h - 64);
    let accent = SeverityPalette::color(Sev::Informational, theme.is_dark);
    let mut previous: Option<(i32, i32)> = None;
    let step = plot.w as f32 / (series.len() as f32 - 1.0);
    let max = 100.0;
    for (index, value) in series.iter().enumerate() {
        let x = plot.x as f32 + index as f32 * step;
        let y = plot.y as f32 + plot.h as f32 - (value / max) as f32 * plot.h as f32;
        if let Some((px, py)) = previous {
            canvas.stroke_line_aa(px as f32, py as f32, x, y, 2.4, accent);
        }
        previous = Some((x as i32, y as i32));
    }
    for row in 0..4 {
        let y = plot.y + plot.h * row / 4;
        hairline(canvas, plot.x, y, plot.w, theme.border);
    }

    let side = Rect::new(
        chart.x + chart.w + 16,
        chart.y,
        body.w - 28 * 2 - chart.w - 16,
        280,
    );
    panel(
        canvas,
        side,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        side.x + 16,
        side.y + 14,
        "Top sources",
        theme.text_on_surface,
        13.0,
    );
    let sources = [
        ("srv-web-04", 82.0),
        ("srv-app-11", 64.0),
        ("edge-proxy-03", 51.0),
        ("srv-db-01", 33.0),
    ];
    for (index, (host, share)) in sources.iter().enumerate() {
        let y = side.y + 48 + index as i32 * 52;
        mono(
            canvas,
            side.x + 16,
            y as f32,
            host,
            theme.text_on_base,
            12.5,
        );
        let track = Rect::new(side.x + 16, y + 22, side.w - 32, 6);
        canvas.fill_rounded_rect(track, 3, theme.surface);
        let filled = Rect::new(
            track.x,
            track.y,
            ((track.w as f32) * share / 100.0) as i32,
            6,
        );
        canvas.fill_rounded_rect(filled, 3, accent);
    }

    let table = Rect::new(
        body.x + 28,
        chart.y + chart.h + 16,
        body.w - 28 * 2,
        body.h - (chart.y + chart.h + 16) - body.y - 24,
    );
    panel(
        canvas,
        table,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let headers = ["Time", "Host", "User", "Action", "Outcome", "Severity"];
    let widths = [110, 170, 130, 150, 120, 110];
    let mut x = table.x + 16;
    for (index, header) in headers.iter().enumerate() {
        strong(
            canvas,
            x as f32,
            table.y + 12,
            header,
            theme.text_secondary,
            11.5,
        );
        x += widths[index];
    }
    hairline(
        canvas,
        table.x + 16,
        table.y + 34,
        table.w - 32,
        theme.border,
    );
    let rows = [
        (
            "14:38:07",
            "srv-web-04",
            "svc_deploy",
            "ssh_login",
            "failure",
            Sev::High,
        ),
        (
            "14:37:52",
            "edge-proxy-03",
            "analyst.k",
            "http_get",
            "success",
            Sev::Informational,
        ),
        (
            "14:37:31",
            "srv-db-01",
            "postgres",
            "db_auth",
            "success",
            Sev::Low,
        ),
        (
            "14:36:58",
            "bastion-02",
            "j.turner",
            "sudo",
            "failure",
            Sev::Critical,
        ),
        (
            "14:36:40",
            "srv-app-11",
            "api_gateway",
            "token_issue",
            "success",
            Sev::Informational,
        ),
    ];
    for (row_index, (time, host, user, action, outcome, severity)) in rows.iter().enumerate() {
        let y = table.y + 44 + row_index as i32 * 34;
        if row_index % 2 == 1 {
            canvas.fill_rect_clipped(
                Rect::new(table.x + 1, y - 6, table.w - 2, 30),
                theme.surface,
                table,
            );
        }
        let cells = [*time, *host, *user, *action, *outcome];
        let mut cx = table.x + 16;
        for (index, cell) in cells.iter().enumerate() {
            text(canvas, cx as f32, y as f32, cell, theme.text_on_base, 12.0);
            cx += widths[index];
        }
        let colour = SeverityPalette::color(*severity, theme.is_dark);
        badge(
            canvas,
            cx as f32,
            (y - 4) as f32,
            severity.label(),
            colour,
            theme.base,
            11.0,
        );
    }
}

fn search(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Search",
        "1,000,000 events scanned, 812 matches in 8.39 ms",
    );
    let bar = Rect::new(body.x + 28, body.y + 84, body.w - 28 * 2, 40);
    canvas.fill_rounded_rect(bar, 9, theme.surface);
    canvas.stroke_rounded_rect(bar, 9, theme.border);
    mono(
        canvas,
        bar.x + 14,
        bar.y + 11,
        "host:srv-web-04 AND outcome:failure",
        theme.text_on_surface,
        14.0,
    );
    let run = Rect::new(bar.x + bar.w - 96, bar.y + 6, 88, 28);
    canvas.fill_rounded_rect(
        run,
        7,
        SeverityPalette::color(Sev::Informational, theme.is_dark),
    );
    strong(canvas, run.x + 24, run.y + 7, "Run", theme.base, 12.5);
    mono(
        canvas,
        bar.x + bar.w - 260,
        bar.y + 12,
        "8.39 ms",
        theme.text_secondary,
        12.0,
    );

    let facets = Rect::new(
        body.x + 28,
        bar.y + 56,
        250,
        body.h - (bar.y + 56 - body.y) - 24,
    );
    panel(
        canvas,
        facets,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        facets.x + 16,
        facets.y + 14,
        "Facets",
        theme.text_on_surface,
        13.0,
    );
    let groups: [(&str, [(&str, &str); 4]); 3] = [
        (
            "Severity",
            [
                ("critical", "7"),
                ("high", "48"),
                ("medium", "133"),
                ("low", "624"),
            ],
        ),
        (
            "Host",
            [
                ("srv-web-04", "812"),
                ("edge-proxy-03", "204"),
                ("bastion-02", "96"),
                ("srv-db-01", "48"),
            ],
        ),
        (
            "User",
            [
                ("svc_deploy", "410"),
                ("j.turner", "233"),
                ("root", "169"),
                ("deploy-bot", "94"),
            ],
        ),
    ];
    let mut y = facets.y + 44;
    for (title, values) in groups.iter() {
        strong(
            canvas,
            facets.x + 16,
            y as f32,
            title,
            theme.text_secondary,
            11.5,
        );
        y += 22;
        for (name, count) in values.iter() {
            mono(
                canvas,
                facets.x + 16,
                y as f32,
                name,
                theme.text_on_base,
                12.0,
            );
            mono(
                canvas,
                facets.x + facets.w - 46,
                y as f32,
                count,
                theme.text_secondary,
                12.0,
            );
            y += 24;
        }
        y += 14;
    }

    let table = Rect::new(
        facets.x + facets.w + 16,
        facets.y,
        body.w - 28 * 2 - facets.w - 16,
        facets.h,
    );
    panel(
        canvas,
        table,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let headers = ["Time", "Host", "User", "Source IP", "Action"];
    let widths = [110, 170, 140, 150, 0];
    let mut x = table.x + 16;
    for (index, header) in headers.iter().enumerate() {
        strong(
            canvas,
            x as f32,
            table.y + 12,
            header,
            theme.text_secondary,
            11.5,
        );
        x += widths[index];
    }
    hairline(
        canvas,
        table.x + 16,
        table.y + 34,
        table.w - 32,
        theme.border,
    );
    let rows = [
        (
            "14:38:07.412",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
        ),
        (
            "14:35:19.088",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
        ),
        ("14:31:44.517", "srv-web-04", "root", "203.0.113.9", "sudo"),
        (
            "14:28:03.201",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
        ),
        (
            "14:22:55.640",
            "srv-web-04",
            "j.turner",
            "192.0.2.77",
            "key_rotate",
        ),
        (
            "14:19:31.118",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
        ),
        (
            "14:12:09.905",
            "srv-web-04",
            "deploy-bot",
            "198.51.100.42",
            "scp_upload",
        ),
        ("14:07:47.332", "srv-web-04", "root", "203.0.113.9", "sudo"),
        (
            "13:58:22.719",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
        ),
        (
            "13:51:40.264",
            "srv-web-04",
            "analyst.k",
            "192.0.2.31",
            "query_run",
        ),
    ];
    for (row_index, (time, host, user, ip, action)) in rows.iter().enumerate() {
        let y = table.y + 46 + row_index as i32 * 30;
        if row_index % 2 == 1 {
            canvas.fill_rect_clipped(
                Rect::new(table.x + 1, y - 6, table.w - 2, 26),
                theme.surface,
                table,
            );
        }
        let cells = [*time, *host, *user, *ip, *action];
        let mut cx = table.x + 16;
        for (index, cell) in cells.iter().enumerate() {
            text(canvas, cx as f32, y as f32, cell, theme.text_on_base, 11.5);
            cx += widths[index];
        }
    }
}

fn event_detail(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Event 1,482,003",
        "srv-web-04, 2026-11-28T14:38:07.412Z, parsed by rfc5424",
    );
    let left = Rect::new(
        body.x + 28,
        body.y + 84,
        (body.w - 28 * 2) * 55 / 100,
        body.h - 108,
    );
    panel(
        canvas,
        left,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        left.x + 16,
        left.y + 14,
        "Raw line",
        theme.text_secondary,
        11.5,
    );
    let raw = [
        "<134>1 2026-11-28T14:38:07.412Z srv-web-04 sshd 4821 - -",
        "Accepted publickey for svc_deploy from 198.51.100.42 port 51122",
        "ssh2: RSA SHA256:q3Zk9Xh2Lm4Tb8Vc1Wn7Yp0Rf6Jd5Hs",
    ];
    for (index, line) in raw.iter().enumerate() {
        mono(
            canvas,
            left.x + 16,
            left.y + 40 + index as i32 * 22,
            line,
            theme.text_on_base,
            11.5,
        );
    }
    hairline(canvas, left.x + 16, left.y + 116, left.w - 32, theme.border);
    let fields = [
        ("host", "srv-web-04"),
        ("user", "svc_deploy"),
        ("src_ip", "198.51.100.42"),
        ("action", "ssh_login"),
        ("outcome", "failure"),
        ("parser", "rfc5424"),
        ("ingested", "14:38:07.688"),
        ("fingerprint", "9f2c7a1e44b0"),
    ];
    for (index, (key, value)) in fields.iter().enumerate() {
        let y = left.y + 134 + index as i32 * 34;
        mono(
            canvas,
            left.x + 16,
            y as f32,
            key,
            theme.text_secondary,
            12.0,
        );
        mono(
            canvas,
            left.x + 150,
            y as f32,
            value,
            theme.text_on_base,
            12.0,
        );
    }

    let right = Rect::new(
        left.x + left.w + 16,
        left.y,
        body.w - 28 * 2 - left.w - 16,
        left.h,
    );
    panel(
        canvas,
        right,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        right.x + 16,
        right.y + 14,
        "Context",
        theme.text_on_surface,
        13.0,
    );
    let context = [
        ("Related alerts", "Threshold: failed SSH logins (high)"),
        ("Case", "#3 Bastion brute force investigation"),
        ("Same source in 1 h", "412 events from 198.51.100.42"),
        ("Redaction", "2 secrets masked before storage"),
    ];
    for (index, (key, value)) in context.iter().enumerate() {
        let y = right.y + 48 + index as i32 * 62;
        strong(
            canvas,
            right.x + 16,
            y as f32,
            key,
            theme.text_secondary,
            11.5,
        );
        text(
            canvas,
            right.x + 16,
            y + 20,
            value,
            theme.text_on_base,
            12.5,
        );
        hairline(canvas, right.x + 16, y + 44, right.w - 32, theme.border);
    }
}

fn detections(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Detections",
        "12 rules enabled, 6 types, 37 alerts in the last 24 hours",
    );
    let list = Rect::new(body.x + 28, body.y + 84, 380, body.h - 108);
    panel(
        canvas,
        list,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let rules = [
        ("Failed SSH logins", "threshold", "high", true),
        (
            "Password spray across hosts",
            "distinct_count",
            "critical",
            true,
        ),
        ("Sudo then file copy", "sequence", "medium", true),
        ("New admin account created", "first_seen", "high", true),
        ("Ingest silence from edge", "absence", "low", false),
        ("Auth failures spiking", "rate_change", "medium", true),
    ];
    for (index, (name, kind, severity, enabled)) in rules.iter().enumerate() {
        let row = Rect::new(list.x + 8, list.y + 8 + index as i32 * 74, list.w - 16, 66);
        if index == 0 {
            panel(
                canvas,
                row,
                8,
                theme,
                crate::material::LookPreference::Glass,
            );
        }
        strong(
            canvas,
            row.x + 12,
            row.y + 10,
            name,
            theme.text_on_surface,
            13.0,
        );
        mono(
            canvas,
            row.x + 12,
            row.y + 32,
            kind,
            theme.text_secondary,
            11.5,
        );
        let sev = match *severity {
            "critical" => Sev::Critical,
            "high" => Sev::High,
            "medium" => Sev::Medium,
            _ => Sev::Low,
        };
        badge(
            canvas,
            (row.x + row.w - 92) as f32,
            (row.y + 8) as f32,
            severity,
            SeverityPalette::color(sev, theme.is_dark),
            theme.base,
            10.5,
        );
        let state = if *enabled { "enabled" } else { "paused" };
        text(
            canvas,
            row.x + row.w - 88,
            row.y + 34,
            state,
            if *enabled {
                theme.text_on_base
            } else {
                theme.text_secondary
            },
            11.5,
        );
    }

    let detail = Rect::new(
        list.x + list.w + 16,
        list.y,
        body.w - 28 * 2 - list.w - 16,
        list.h,
    );
    panel(
        canvas,
        detail,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        detail.x + 18,
        detail.y + 16,
        "Failed SSH logins",
        theme.text_on_surface,
        16.0,
    );
    mono(
        canvas,
        detail.x + 18,
        detail.y + 44,
        "threshold, 8 events within 300 s, group by host and user",
        theme.text_secondary,
        12.0,
    );
    hairline(
        canvas,
        detail.x + 18,
        detail.y + 74,
        detail.w - 36,
        theme.border,
    );
    let fields = [
        ("Query", "action:ssh_login AND outcome:failure"),
        ("Group by", "host, user"),
        ("Window", "300 s"),
        ("Threshold", "8"),
        ("Suppression", "same host and user, 900 s"),
        ("Fires", "once per window, then re-arms"),
    ];
    for (index, (key, value)) in fields.iter().enumerate() {
        let y = detail.y + 94 + index as i32 * 40;
        strong(
            canvas,
            detail.x + 18,
            y as f32,
            key,
            theme.text_secondary,
            11.5,
        );
        mono(
            canvas,
            detail.x + 150,
            y as f32,
            value,
            theme.text_on_base,
            12.0,
        );
    }
    let recent = Rect::new(detail.x + 18, detail.y + 344, detail.w - 36, detail.h - 366);
    panel(
        canvas,
        recent,
        8,
        theme,
        crate::material::LookPreference::Solid,
    );
    strong(
        canvas,
        recent.x + 12,
        recent.y + 10,
        "Recent firings",
        theme.text_secondary,
        11.5,
    );
    let fires = [
        ("14:38", "srv-web-04 / svc_deploy", "high"),
        ("13:52", "bastion-02 / j.turner", "high"),
        ("12:19", "srv-app-11 / root", "medium"),
        ("11:07", "edge-proxy-03 / admin", "medium"),
    ];
    for (index, (time, target, severity)) in fires.iter().enumerate() {
        let y = recent.y + 36 + index as i32 * 30;
        mono(
            canvas,
            recent.x + 12,
            y as f32,
            time,
            theme.text_secondary,
            11.5,
        );
        mono(
            canvas,
            recent.x + 66,
            y as f32,
            target,
            theme.text_on_base,
            11.5,
        );
        let sev = if *severity == "high" {
            Sev::High
        } else {
            Sev::Medium
        };
        badge(
            canvas,
            (recent.x + recent.w - 70) as f32,
            (y - 4) as f32,
            severity,
            SeverityPalette::color(sev, theme.is_dark),
            theme.base,
            10.5,
        );
    }
}

fn timeline(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Correlation timeline",
        "Case #3, Bastion brute force investigation",
    );
    let plot = Rect::new(body.x + 28, body.y + 84, body.w - 28 * 2, 300);
    panel(
        canvas,
        plot,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        plot.x + 16,
        plot.y + 14,
        "Events and alerts, last 24 hours",
        theme.text_on_surface,
        13.0,
    );
    for hour in 0..24 {
        let x = plot.x + 40 + hour * (plot.w - 60) / 24;
        let height = 24 + ((hour * 37) % 90);
        let bar = Rect::new(x, plot.y + plot.h - 40 - height, 18, height);
        let accent = if height > 80 {
            SeverityPalette::color(Sev::High, theme.is_dark)
        } else {
            SeverityPalette::color(Sev::Informational, theme.is_dark)
        };
        canvas.fill_rounded_rect(bar, 4, Rgba::new(accent.r, accent.g, accent.b, 180));
        if hour % 4 == 0 {
            mono(
                canvas,
                x as f32,
                plot.y + plot.h - 30,
                &format!("{hour:02}:00"),
                theme.text_secondary,
                10.5,
            );
        }
    }
    let events = Rect::new(
        plot.x,
        plot.y + plot.h + 16,
        plot.w,
        body.h - (plot.y + plot.h + 16 - body.y) - 24,
    );
    panel(
        canvas,
        events,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        events.x + 16,
        events.y + 14,
        "Sequence: sudo then file copy",
        theme.text_on_surface,
        13.0,
    );
    let steps = [
        ("14:02:11", "j.turner", "sudo -i on bastion-02", "step 1"),
        ("14:02:19", "j.turner", "login shell opened", "step 1"),
        (
            "14:03:04",
            "j.turner",
            "tar czf /tmp/keys.tgz /etc/ssl",
            "step 2",
        ),
        (
            "14:03:31",
            "j.turner",
            "scp /tmp/keys.tgz to 198.51.100.42",
            "step 2",
        ),
        (
            "14:03:32",
            "rule",
            "sequence matched, alert 41 raised",
            "fired",
        ),
    ];
    for (index, (time, actor, action, stage)) in steps.iter().enumerate() {
        let y = events.y + 48 + index as i32 * 34;
        mono(
            canvas,
            events.x + 16,
            y as f32,
            time,
            theme.text_secondary,
            11.5,
        );
        mono(
            canvas,
            events.x + 110,
            y as f32,
            actor,
            theme.text_on_base,
            11.5,
        );
        text(
            canvas,
            events.x + 220,
            y as f32,
            action,
            theme.text_on_surface,
            12.0,
        );
        let accent = if *stage == "fired" {
            SeverityPalette::color(Sev::High, theme.is_dark)
        } else {
            theme.text_secondary
        };
        mono(
            canvas,
            events.x + events.w - 90,
            y as f32,
            stage,
            accent,
            11.0,
        );
    }
}

fn cases(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Cases",
        "3 open, 1 overdue, median time to close 6 h 14 m",
    );
    let table = Rect::new(body.x + 28, body.y + 84, body.w - 28 * 2, body.h - 108);
    panel(
        canvas,
        table,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let headers = ["#", "Title", "Severity", "Owner", "Opened", "State"];
    let widths = [60, 340, 110, 140, 150, 110];
    let mut x = table.x + 16;
    for (index, header) in headers.iter().enumerate() {
        strong(
            canvas,
            x as f32,
            table.y + 12,
            header,
            theme.text_secondary,
            11.5,
        );
        x += widths[index];
    }
    hairline(
        canvas,
        table.x + 16,
        table.y + 34,
        table.w - 32,
        theme.border,
    );
    let rows = [
        (
            "3",
            "Bastion brute force investigation",
            "critical",
            "analyst.k",
            "2026-11-28 11:42",
            "investigating",
        ),
        (
            "4",
            "Unexpected egress from srv-app-11",
            "high",
            "j.turner",
            "2026-11-28 09:18",
            "investigating",
        ),
        (
            "5",
            "Repeated sudo failures on db-01",
            "medium",
            "m.okafor",
            "2026-11-27 22:05",
            "waiting",
        ),
        (
            "6",
            "Certificate expiry on edge-proxy",
            "low",
            "unassigned",
            "2026-11-27 16:30",
            "closed",
        ),
        (
            "7",
            "DNS tunneling suspicion",
            "high",
            "analyst.k",
            "2026-11-26 13:55",
            "closed",
        ),
    ];
    for (row_index, (id, title, severity, owner, opened, state)) in rows.iter().enumerate() {
        let y = table.y + 46 + row_index as i32 * 40;
        if row_index % 2 == 1 {
            canvas.fill_rect_clipped(
                Rect::new(table.x + 1, y - 8, table.w - 2, 36),
                theme.surface,
                table,
            );
        }
        mono(
            canvas,
            table.x + 16,
            y as f32,
            id,
            theme.text_secondary,
            12.0,
        );
        strong(
            canvas,
            table.x + 76,
            y as f32,
            title,
            theme.text_on_surface,
            12.5,
        );
        let sev = match *severity {
            "critical" => Sev::Critical,
            "high" => Sev::High,
            "medium" => Sev::Medium,
            _ => Sev::Low,
        };
        badge(
            canvas,
            (table.x + 416) as f32,
            (y - 5) as f32,
            severity,
            SeverityPalette::color(sev, theme.is_dark),
            theme.base,
            10.5,
        );
        text(
            canvas,
            table.x + 526,
            y as f32,
            owner,
            theme.text_on_base,
            12.0,
        );
        mono(
            canvas,
            table.x + 666,
            y as f32,
            opened,
            theme.text_secondary,
            11.5,
        );
        text(
            canvas,
            table.x + 816,
            y as f32,
            state,
            if *state == "closed" {
                theme.text_secondary
            } else {
                theme.text_on_base
            },
            12.0,
        );
    }
}

fn case_detail(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Case #3",
        "Bastion brute force investigation, critical, opened 2026-11-28 11:42",
    );
    let main = Rect::new(
        body.x + 28,
        body.y + 84,
        (body.w - 28 * 2) * 62 / 100,
        body.h - 108,
    );
    panel(
        canvas,
        main,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        main.x + 18,
        main.y + 16,
        "Timeline",
        theme.text_on_surface,
        13.0,
    );
    let notes = [
        (
            "11:42",
            "analyst.k",
            "Opened from alert 41, four failed logins from 198.51.100.42.",
        ),
        (
            "11:58",
            "analyst.k",
            "Same address hit edge-proxy-03 eight minutes later.",
        ),
        (
            "12:26",
            "j.turner",
            "Blocked the range at the edge firewall.",
        ),
        (
            "13:04",
            "analyst.k",
            "Rotated deploy keys, verified no writes after 14:03.",
        ),
        (
            "13:41",
            "m.okafor",
            "Reviewed the timeline; tagging as credential access attempt.",
        ),
    ];
    for (index, (time, author, note)) in notes.iter().enumerate() {
        let y = main.y + 50 + index as i32 * 52;
        mono(
            canvas,
            main.x + 18,
            y as f32,
            time,
            theme.text_secondary,
            11.5,
        );
        strong(
            canvas,
            main.x + 70,
            y as f32,
            author,
            theme.text_on_surface,
            12.0,
        );
        text(canvas, main.x + 70, y + 20, note, theme.text_on_base, 12.0);
        hairline(canvas, main.x + 18, y + 40, main.w - 36, theme.border);
    }
    let side = Rect::new(
        main.x + main.w + 16,
        main.y,
        body.w - 28 * 2 - main.w - 16,
        main.h,
    );
    panel(
        canvas,
        side,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        side.x + 16,
        side.y + 16,
        "Tasks",
        theme.text_on_surface,
        13.0,
    );
    let tasks = [
        ("Rotate deploy SSH keys", true),
        ("Block 198.51.100.42 at edge", true),
        ("Notify the platform team", true),
        ("Write the after-action note", false),
    ];
    for (index, (task, done)) in tasks.iter().enumerate() {
        let y = side.y + 46 + index as i32 * 32;
        let box_rect = Rect::new(side.x + 16, y - 2, 14, 14);
        canvas.fill_rounded_rect(
            box_rect,
            3,
            if *done { accent(theme) } else { theme.surface },
        );
        canvas.stroke_rounded_rect(box_rect, 3, theme.border);
        if *done {
            canvas.draw_line(
                box_rect.x + 3,
                box_rect.y + 7,
                box_rect.x + 6,
                box_rect.y + 10,
                theme.base,
            );
            canvas.draw_line(
                box_rect.x + 6,
                box_rect.y + 10,
                box_rect.x + 11,
                box_rect.y + 4,
                theme.base,
            );
        }
        text(
            canvas,
            side.x + 40,
            y as f32,
            task,
            if *done {
                theme.text_secondary
            } else {
                theme.text_on_base
            },
            12.0,
        );
    }
    hairline(canvas, side.x + 16, side.y + 190, side.w - 32, theme.border);
    let linked = Rect::new(side.x + 16, side.y + 204, side.w - 32, 160);
    panel(
        canvas,
        linked,
        8,
        theme,
        crate::material::LookPreference::Solid,
    );
    strong(
        canvas,
        linked.x + 12,
        linked.y + 10,
        "Linked alerts",
        theme.text_secondary,
        11.5,
    );
    let alerts = [("#41", "high"), ("#44", "high"), ("#46", "medium")];
    for (index, (id, severity)) in alerts.iter().enumerate() {
        let y = linked.y + 34 + index as i32 * 30;
        mono(
            canvas,
            linked.x + 12,
            y as f32,
            id,
            theme.text_on_base,
            12.0,
        );
        let sev = if *severity == "high" {
            Sev::High
        } else {
            Sev::Medium
        };
        badge(
            canvas,
            (linked.x + 70) as f32,
            (y - 4) as f32,
            severity,
            SeverityPalette::color(sev, theme.is_dark),
            theme.base,
            10.5,
        );
    }
}

fn reports(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Reports",
        "Eight sections, exported as HTML, Markdown or CSV",
    );
    let menu = Rect::new(body.x + 28, body.y + 84, 330, body.h - 108);
    panel(
        canvas,
        menu,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let sections = [
        ("Executive summary", true),
        ("Coverage", false),
        ("Alerts by severity", false),
        ("Rule performance", false),
        ("Case outcomes", false),
        ("Data quality", false),
        ("Audit health", false),
        ("Appendix", false),
    ];
    for (index, (name, selected)) in sections.iter().enumerate() {
        let row = Rect::new(menu.x + 8, menu.y + 8 + index as i32 * 40, menu.w - 16, 34);
        if *selected {
            panel(
                canvas,
                row,
                8,
                theme,
                crate::material::LookPreference::Glass,
            );
        }
        strong(
            canvas,
            row.x + 12,
            row.y + 9,
            name,
            if *selected {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            12.5,
        );
    }
    let preview = Rect::new(
        menu.x + menu.w + 16,
        menu.y,
        body.w - 28 * 2 - menu.w - 16,
        menu.h,
    );
    canvas.fill_rect_clipped(preview, Rgba::rgb(245, 246, 248), preview);
    canvas.stroke_rounded_rect(preview, 2, theme.border);
    let ink = Rgba::rgb(28, 30, 34);
    let faint = Rgba::rgb(96, 100, 108);
    strong(
        canvas,
        preview.x + 40,
        preview.y + 34,
        "LogForge-SIEM, report 2026-11-28",
        ink,
        19.0,
    );
    text(
        canvas,
        preview.x + 40,
        preview.y + 64,
        "Generated 14:41 UTC, window 24 hours, 1,014,882 events",
        faint,
        11.5,
    );
    hairline(
        canvas,
        preview.x + 40,
        preview.y + 88,
        preview.w - 80,
        Rgba::rgb(210, 214, 220),
    );
    let paragraphs = [
        "In the last 24 hours the pipeline ingested 1,014,882 events from four sources.",
        "Thirty-seven alerts fired from six enabled rules; twelve remain new, four high.",
        "Three cases are open. The median time to close was six hours and fourteen minutes.",
        "No audit chain gaps were found; the last verification ran at 14:30 UTC.",
    ];
    for (index, line) in paragraphs.iter().enumerate() {
        text(
            canvas,
            preview.x + 40,
            preview.y + 112 + index as i32 * 26,
            line,
            ink,
            12.0,
        );
    }
    let table = Rect::new(preview.x + 40, preview.y + 236, preview.w - 80, 190);
    let headers = ["Rule", "Fired", "Median first fire", "Suppressed"];
    let widths = [260, 90, 170, 120];
    let mut x = table.x;
    for (index, header) in headers.iter().enumerate() {
        strong(canvas, x as f32, table.y as f32, header, faint, 11.0);
        x += widths[index];
    }
    hairline(
        canvas,
        table.x,
        table.y + 22,
        table.w,
        Rgba::rgb(210, 214, 220),
    );
    let rows = [
        ("Failed SSH logins", "14", "38 min", "62"),
        ("Distinct source IPs", "9", "1 h 12 m", "24"),
        ("Sudo then file copy", "6", "2 h 04 m", "0"),
        ("Rate change on auth", "5", "44 min", "11"),
        ("Absence of edge traffic", "3", "6 h 30 m", "0"),
    ];
    for (row_index, (rule, fired, median, suppressed)) in rows.iter().enumerate() {
        let y = table.y + 34 + row_index as i32 * 28;
        let cells = [*rule, *fired, *median, *suppressed];
        let mut cx = table.x;
        for (index, cell) in cells.iter().enumerate() {
            text(canvas, cx as f32, y as f32, cell, ink, 11.5);
            cx += widths[index];
        }
    }
    mono(
        canvas,
        preview.x + 40,
        preview.y + preview.h - 40,
        "LogForge-SIEM 0.1.0-dev, generated by Sonix Devs",
        faint,
        10.5,
    );
}

fn settings(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens, variant: LookVariant) {
    page_title(
        canvas,
        body,
        theme,
        "Settings",
        "Appearance, data, ingestion and shortcuts",
    );
    let tabs = Rect::new(body.x + 28, body.y + 84, 240, body.h - 108);
    panel(
        canvas,
        tabs,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let names = ["Appearance", "Data", "Ingestion", "Shortcuts", "About"];
    for (index, name) in names.iter().enumerate() {
        let row = Rect::new(tabs.x + 8, tabs.y + 8 + index as i32 * 40, tabs.w - 16, 34);
        if index == 0 {
            panel(
                canvas,
                row,
                8,
                theme,
                crate::material::LookPreference::Glass,
            );
        }
        strong(
            canvas,
            row.x + 12,
            row.y + 9,
            name,
            if index == 0 {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            12.5,
        );
    }
    let pane = Rect::new(
        tabs.x + tabs.w + 16,
        tabs.y,
        body.w - 28 * 2 - tabs.w - 16,
        tabs.h,
    );
    panel(
        canvas,
        pane,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    strong(
        canvas,
        pane.x + 24,
        pane.y + 22,
        "Theme",
        theme.text_on_surface,
        13.0,
    );
    let themes = ["Automatic", "Dark", "Light"];
    for (index, name) in themes.iter().enumerate() {
        let chip = Rect::new(pane.x + 24 + index as i32 * 132, pane.y + 46, 120, 34);
        let pick = if variant.dark { index == 1 } else { index == 2 };
        canvas.fill_rounded_rect(chip, 8, if pick { theme.surface } else { theme.base });
        canvas.stroke_rounded_rect(
            chip,
            8,
            if pick {
                theme.text_on_surface
            } else {
                theme.border
            },
        );
        strong(
            canvas,
            chip.x + 16,
            chip.y + 9,
            name,
            if pick {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            12.0,
        );
    }
    hairline(canvas, pane.x + 24, pane.y + 100, pane.w - 48, theme.border);

    strong(
        canvas,
        pane.x + 24,
        pane.y + 116,
        "Material",
        theme.text_on_surface,
        13.0,
    );
    let materials = ["Automatic", "Glass", "Solid"];
    for (index, name) in materials.iter().enumerate() {
        let chip = Rect::new(pane.x + 24 + index as i32 * 132, pane.y + 140, 120, 34);
        let pick = match variant.look {
            Look::Glass => index == 1,
            Look::Solid => index == 2,
        };
        canvas.fill_rounded_rect(chip, 8, if pick { theme.surface } else { theme.base });
        canvas.stroke_rounded_rect(
            chip,
            8,
            if pick {
                theme.text_on_surface
            } else {
                theme.border
            },
        );
        strong(
            canvas,
            chip.x + 16,
            chip.y + 9,
            name,
            if pick {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            12.0,
        );
    }
    hairline(canvas, pane.x + 24, pane.y + 194, pane.w - 48, theme.border);

    strong(
        canvas,
        pane.x + 24,
        pane.y + 210,
        "Icon colours",
        theme.text_on_surface,
        13.0,
    );
    let icons = variant.icon_colors();
    let show_colour = matches!(icons.mode, IconColorMode::Colourful);
    for (index, mode) in [(0, "Monochrome"), (1, "Colourful")].iter() {
        let chip = Rect::new(pane.x + 24 + *index * 152, pane.y + 234, 140, 34);
        let pick = match icons.mode {
            IconColorMode::Monochrome => *index == 0,
            IconColorMode::Colourful => *index == 1,
        };
        canvas.fill_rounded_rect(chip, 8, if pick { theme.surface } else { theme.base });
        canvas.stroke_rounded_rect(
            chip,
            8,
            if pick {
                theme.text_on_surface
            } else {
                theme.border
            },
        );
        strong(
            canvas,
            chip.x + 16,
            chip.y + 9,
            mode,
            if pick {
                theme.text_on_surface
            } else {
                theme.text_on_base
            },
            12.0,
        );
    }
    let swatches = ["alerts", "cases", "detections", "audit"];
    for (index, name) in swatches.iter().enumerate() {
        let swatch = Rect::new(pane.x + 24 + index as i32 * 44, pane.y + 284, 32, 32);
        let colour = crate::theme::icon_color(name, theme, &icons);
        canvas.fill_rounded_rect(
            swatch,
            8,
            if show_colour {
                Rgba::new(colour.r, colour.g, colour.b, 46)
            } else {
                theme.surface
            },
        );
        canvas.stroke_rounded_rect(swatch, 8, theme.border);
        canvas.fill_circle_aa((swatch.x + 16) as f32, (swatch.y + 16) as f32, 6.0, colour);
    }

    let memo = Rect::new(
        pane.x + pane.w * 52 / 100,
        pane.y + 116,
        pane.w * 48 / 100 - 24,
        200,
    );
    panel(
        canvas,
        memo,
        8,
        theme,
        crate::material::LookPreference::Solid,
    );
    strong(
        canvas,
        memo.x + 14,
        memo.y + 12,
        "Preview",
        theme.text_secondary,
        11.0,
    );
    icon(
        canvas,
        crate::icons::Icon::Alerts,
        memo.x + 14,
        memo.y + 38,
        20,
        crate::theme::icon_color("alerts", theme, &icons),
    );
    strong(
        canvas,
        memo.x + 44,
        memo.y + 40,
        "Alerts",
        theme.text_on_surface,
        12.5,
    );
    icon(
        canvas,
        crate::icons::Icon::Cases,
        memo.x + 14,
        memo.y + 74,
        20,
        crate::theme::icon_color("cases", theme, &icons),
    );
    text(
        canvas,
        memo.x + 44,
        memo.y + 76,
        "Cases",
        theme.text_on_base,
        12.5,
    );
    icon(
        canvas,
        crate::icons::Icon::Detections,
        memo.x + 14,
        memo.y + 110,
        20,
        crate::theme::icon_color("detections", theme, &icons),
    );
    text(
        canvas,
        memo.x + 44,
        memo.y + 112,
        "Detections",
        theme.text_on_base,
        12.5,
    );
    let note = if show_colour {
        "Each category carries its own hue."
    } else {
        "All icons follow the text colour."
    };
    text(
        canvas,
        memo.x + 14,
        memo.y + 150,
        note,
        theme.text_secondary,
        11.0,
    );
}

fn import_wizard(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Import",
        "Step 2 of 3, preview 500 of 128,441 lines",
    );
    let steps = Rect::new(body.x + 28, body.y + 84, body.w - 28 * 2, 60);
    panel(
        canvas,
        steps,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let names = ["Choose file", "Map fields", "Commit"];
    for (index, name) in names.iter().enumerate() {
        let x = steps.x + 28 + index as i32 * 300;
        let done = index < 1;
        let current = index == 1;
        let circle = Rect::new(x, steps.y + 18, 24, 24);
        canvas.fill_circle_aa(
            (circle.x + 12) as f32,
            (circle.y + 12) as f32,
            12.0,
            if done || current {
                accent(theme)
            } else {
                theme.surface
            },
        );
        strong(
            canvas,
            circle.x + 9,
            circle.y + 5,
            &(index + 1).to_string(),
            theme.base,
            11.0,
        );
        strong(
            canvas,
            circle.x + 34,
            circle.y + 5,
            name,
            if done || current {
                theme.text_on_surface
            } else {
                theme.text_secondary
            },
            12.5,
        );
        if index < 2 {
            canvas.draw_line(
                circle.x + 150,
                circle.y + 12,
                circle.x + 286,
                circle.y + 12,
                theme.border,
            );
        }
    }
    let table = Rect::new(body.x + 28, body.y + 160, body.w - 28 * 2, body.h - 184);
    panel(
        canvas,
        table,
        10,
        theme,
        crate::material::LookPreference::Automatic,
    );
    let headers = [
        "Line",
        "Timestamp",
        "Host",
        "User",
        "Source IP",
        "Action",
        "Outcome",
    ];
    let widths = [70, 210, 160, 150, 160, 140, 120];
    let mut x = table.x + 16;
    for (index, header) in headers.iter().enumerate() {
        strong(
            canvas,
            x as f32,
            table.y + 12,
            header,
            theme.text_secondary,
            11.5,
        );
        x += widths[index];
    }
    hairline(
        canvas,
        table.x + 16,
        table.y + 34,
        table.w - 32,
        theme.border,
    );
    let rows = [
        (
            "1",
            "2026-11-28T14:38:07Z",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
            "success",
        ),
        (
            "2",
            "2026-11-28T14:38:09Z",
            "srv-web-04",
            "svc_deploy",
            "198.51.100.42",
            "ssh_login",
            "failure",
        ),
        (
            "3",
            "2026-11-28T14:38:11Z",
            "bastion-02",
            "j.turner",
            "192.0.2.77",
            "sudo",
            "success",
        ),
        (
            "4",
            "2026-11-28T14:38:14Z",
            "edge-proxy-03",
            "analyst.k",
            "203.0.113.9",
            "http_get",
            "success",
        ),
        (
            "5",
            "2026-11-28T14:38:19Z",
            "srv-db-01",
            "postgres",
            "10.0.4.18",
            "db_auth",
            "success",
        ),
        (
            "6",
            "2026-11-28T14:38:22Z",
            "srv-app-11",
            "api_gateway",
            "10.0.7.3",
            "token_issue",
            "failure",
        ),
        (
            "7",
            "2026-11-28T14:38:27Z",
            "srv-dns-01",
            "named",
            "10.0.2.9",
            "zone_transfer",
            "denied",
        ),
    ];
    for (row_index, cells) in rows.iter().enumerate() {
        let y = table.y + 46 + row_index as i32 * 34;
        if row_index % 2 == 1 {
            canvas.fill_rect_clipped(
                Rect::new(table.x + 1, y - 8, table.w - 2, 30),
                theme.surface,
                table,
            );
        }
        let mut cx = table.x + 16;
        for (index, cell) in [
            cells.0, cells.1, cells.2, cells.3, cells.4, cells.5, cells.6,
        ]
        .iter()
        .enumerate()
        {
            text(canvas, cx as f32, y as f32, cell, theme.text_on_base, 11.5);
            cx += widths[index];
        }
    }
    let footer = Rect::new(table.x + 16, table.y + table.h - 46, table.w - 32, 34);
    text(
        canvas,
        footer.x as f32,
        footer.y + 9,
        "Detected format: RFC 5424 syslog, tab fallback, 7 fields mapped",
        theme.text_secondary,
        11.5,
    );
    let commit = Rect::new(footer.x + footer.w - 120, footer.y, 120, 34);
    canvas.fill_rounded_rect(
        commit,
        8,
        SeverityPalette::color(Sev::Informational, theme.is_dark),
    );
    strong(
        canvas,
        commit.x + 30,
        commit.y + 9,
        "Commit",
        theme.base,
        12.5,
    );
}

fn empty(canvas: &mut Canvas, body: Rect, theme: &ThemeTokens) {
    page_title(
        canvas,
        body,
        theme,
        "Overview",
        "Nothing has been ingested yet",
    );
    let card = Rect::new(
        body.x + body.w / 2 - 300,
        body.y + body.h / 2 - 170,
        600,
        320,
    );
    panel(
        canvas,
        card,
        12,
        theme,
        crate::material::LookPreference::Automatic,
    );
    crate::mark::paint_mark_in_tile(
        canvas,
        Rect::new(card.x + card.w / 2 - 30, card.y + 48, 60, 60),
        Rgba::rgb(24, 24, 26),
        Rgba::rgb(255, 255, 255),
    );
    strong(
        canvas,
        card.x + card.w / 2 - 150,
        card.y + 132,
        "Add your first source",
        theme.text_on_surface,
        17.0,
    );
    text(
        canvas,
        card.x + 80,
        card.y + 166,
        "Point LogForge-SIEM at a log file or a folder. Parsing,",
        theme.text_secondary,
        12.5,
    );
    text(
        canvas,
        card.x + 80,
        card.y + 186,
        "redaction and indexing run locally on this machine.",
        theme.text_secondary,
        12.5,
    );
    let commands = [
        "logforge source add web --kind file_batch --location /var/log/nginx",
        "logforge ingest file /var/log/auth.log --parser rfc3164 --resume",
        "logforge demo load",
    ];
    for (index, command) in commands.iter().enumerate() {
        let y = card.y + 214 + index as i32 * 26;
        canvas.fill_rounded_rect(
            Rect::new(card.x + 80, y - 4, card.w - 160, 22),
            6,
            theme.surface,
        );
        mono(
            canvas,
            card.x + 90,
            y as f32,
            command,
            theme.text_on_base,
            11.5,
        );
    }
}
