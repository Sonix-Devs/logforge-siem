use super::gallery::{Breakpoint, LookVariant, ScreenId};
use crate::canvas::{Canvas, Rect};
use crate::material::{material_for, Layer, RenderingBudget, SurfaceRequest};
use crate::nav_rail::NavRailState;
use crate::squircle::Squircle;
use crate::theme::{Rgba, SeverityPalette, ThemeTokens};
use crate::widgets::*;
use logforge_core::domain::Severity;

pub(super) struct Scene<'a> {
    pub(super) variant: LookVariant,
    pub(super) theme: &'a ThemeTokens,
    pub(super) body: Rect,
    pub(super) width: i32,
}

impl Scene<'_> {
    pub(super) fn panel(&self, canvas: &mut Canvas, rect: Rect, radius: i32) {
        let request = SurfaceRequest {
            layer: Layer::Floating,
            dark: self.theme.is_dark,
            parent: None,
            preference: self.variant.preference(),
            budget: RenderingBudget::DEFAULT,
            pixel_area: (rect.w * rect.h) as f32,
            solid_fill: if self.theme.is_dark {
                self.theme.raised
            } else {
                self.theme.surface
            },
            border: self.theme.border,
        };
        let material = material_for(request);
        let smoothing = Squircle::from_radius(radius as f32);
        match material.glass {
            Some(recipe) => {
                let params = crate::glass::GlassParams::from_recipe(&recipe, self.theme.is_dark);
                canvas.soft_shadow(rect, radius, 22, 1.0);
                crate::glass::paint_glass(canvas, rect, radius, &params, None);
                canvas.stroke_squircle(
                    rect,
                    radius,
                    smoothing,
                    Rgba::new(255, 255, 255, recipe.edge_highlight / 3),
                );
            }
            None => {
                canvas.fill_squircle(rect, radius, smoothing, material.solid_fill);
                canvas.stroke_squircle(rect, radius, smoothing, material.border);
            }
        }
    }
}

pub(super) fn paint_scene(
    canvas: &mut Canvas,
    screen: ScreenId,
    breakpoint: Breakpoint,
    variant: LookVariant,
    theme: &ThemeTokens,
) {
    let width = canvas.width() as i32;
    let height = canvas.height() as i32;
    let expanded = breakpoint == Breakpoint::Expanded;
    let rail = paint_chrome(
        canvas,
        screen,
        breakpoint,
        theme,
        height,
        expanded,
        variant.icons,
    );
    let body = Rect::new(rail + 24, 80, width - rail - 48, height - 132);
    let scene = Scene {
        variant,
        theme,
        body,
        width,
    };
    match screen {
        ScreenId::Overview => crate::gallery_screens::paint_overview(canvas, &scene),
        ScreenId::Search => crate::gallery_screens::paint_search(canvas, &scene),
        ScreenId::Alerts => crate::gallery_screens::paint_alerts(canvas, &scene),
        ScreenId::Cases => crate::gallery_screens::paint_cases(canvas, &scene),
        ScreenId::Settings => crate::gallery_screens::paint_settings(canvas, &scene),
        ScreenId::Palette => crate::gallery_screens::paint_palette(canvas, &scene),
        ScreenId::EmptyState => crate::gallery_screens::paint_empty(canvas, &scene),
        ScreenId::ErrorState => crate::gallery_screens::paint_error(canvas, &scene),
    }
    draw_toast(
        canvas,
        width - 360,
        height - 48,
        "Saved the alert view. Undo within 8 s.",
        Severity::Informational,
        theme,
    );
}

fn paint_top_bar(canvas: &mut Canvas, rail_w: i32, width: i32, theme: &ThemeTokens) {
    let bar = Rect::new(rail_w, 0, width - rail_w, 56);
    if theme.is_dark {
        let recipe =
            crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Panel, true);
        let mut params = crate::glass::GlassParams::from_recipe(&recipe, true);
        params.tint_alpha = 0.90;
        params.specular = 0.08;
        params.grain = 0.5;
        crate::glass::paint_glass(canvas, bar, 0, &params, None);
    } else {
        canvas.fill_rect(bar, theme.surface);
    }
    canvas.fill_rect(Rect::new(rail_w, 55, width - rail_w, 1), theme.border);
}

fn paint_chrome(
    canvas: &mut Canvas,
    screen: ScreenId,
    breakpoint: Breakpoint,
    theme: &ThemeTokens,
    height: i32,
    expanded: bool,
    icons: logforge_core::IconColorMode,
) -> i32 {
    let width = canvas.width() as i32;
    let mut rail = NavRailState::new(expanded, "overview", breakpoint.width());
    rail.icons = logforge_core::IconColors {
        mode: icons,
        ..Default::default()
    };
    rail.open_alerts_badge = 4;
    rail.unread_notifications_badge = 2;
    rail.render(canvas, height, theme, true);
    let rail_w = breakpoint.rail_width(expanded);
    paint_top_bar(canvas, rail_w, width, theme);
    canvas.draw_text(rail_w + 24, 18, screen.title(), theme.text_on_surface, 2);
    canvas.draw_text(
        rail_w + 24,
        42,
        "Updated 12 s ago. Demo data from the starter pack.",
        theme.text_on_surface,
        1,
    );
    draw_severity_chip(canvas, width - 128, 20, Severity::High, theme);
    rail_w
}

pub(super) fn stat_row(canvas: &mut Canvas, scene: &Scene) {
    let gap = 16;
    let tile_w = (scene.body.w - 3 * gap) / 4;
    let tiles = [
        ("Events (24h)", "142,810", "+12% vs the prior day", false),
        ("Open alerts", "4", "1 critical needs triage", true),
        ("Cases open", "7", "2 waiting on you", false),
        ("Ingest lag", "0.4 s", "under the 2 s budget", false),
    ];
    for (index, (label, value, context, highlight)) in tiles.iter().enumerate() {
        draw_stat_tile(
            canvas,
            Rect::new(
                scene.body.x + index as i32 * (tile_w + gap),
                scene.body.y,
                tile_w,
                84,
            ),
            label,
            value,
            context,
            *highlight,
            scene.theme,
        );
    }
}

pub(super) fn column(key: &str, title: &str, width_px: i32, pinned: bool) -> TableColumn {
    TableColumn {
        key: key.to_string(),
        title: title.to_string(),
        width_px,
        visible: true,
        pinned,
        numeric_max: None,
    }
}

fn event_markers(theme: &ThemeTokens) -> Vec<Option<Rgba>> {
    let high = SeverityPalette::color(Severity::High, theme.is_dark);
    let critical = SeverityPalette::color(Severity::Critical, theme.is_dark);
    vec![Some(high), Some(high), Some(critical), None, None]
}

pub(super) fn event_rows(
    theme: &ThemeTokens,
) -> (DataTableState, Vec<Vec<String>>, Vec<Option<Rgba>>) {
    let table = DataTableState::new(vec![
        column("time", "Time (UTC)", 130, true),
        column("host", "Host", 130, false),
        column("program", "Program", 110, false),
        column("message", "Message", 460, false),
    ]);
    let rows = vec![
        vec![
            "12:04:11".to_string(),
            "bastion01".to_string(),
            "sshd".to_string(),
            "Failed password for root from 203.0.113.44".to_string(),
        ],
        vec![
            "12:04:12".to_string(),
            "bastion01".to_string(),
            "sshd".to_string(),
            "Failed password for root from 203.0.113.44".to_string(),
        ],
        vec![
            "12:04:13".to_string(),
            "bastion01".to_string(),
            "sshd".to_string(),
            "Failed password for admin from 203.0.113.44".to_string(),
        ],
        vec![
            "12:04:19".to_string(),
            "db01".to_string(),
            "postgres".to_string(),
            "connection authorized: user=app database=events".to_string(),
        ],
        vec![
            "12:05:02".to_string(),
            "web02".to_string(),
            "nginx".to_string(),
            "GET /api/v1/events 200 in 18 ms".to_string(),
        ],
    ];
    (table, rows, event_markers(theme))
}
