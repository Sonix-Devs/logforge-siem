use crate::canvas::{Canvas, Rect};
use crate::icons::Icon;
use crate::material::{material_for, Layer, RenderingBudget, SurfaceRequest};
use crate::squircle::Squircle;
use crate::text::{Family, Weight};
use crate::theme::{Rgba, ThemeTokens};

pub(crate) fn panel(
    canvas: &mut Canvas,
    rect: Rect,
    radius: i32,
    theme: &ThemeTokens,
    look: crate::material::LookPreference,
) {
    let request = SurfaceRequest {
        layer: Layer::Floating,
        dark: theme.is_dark,
        parent: None,
        preference: look,
        budget: RenderingBudget::DEFAULT,
        pixel_area: (rect.w * rect.h) as f32,
        solid_fill: if theme.is_dark {
            theme.raised
        } else {
            theme.surface
        },
        border: theme.border,
    };
    let material = material_for(request);
    let smoothing = Squircle::from_radius(radius as f32);
    match material.glass {
        Some(recipe) => {
            let params = crate::glass::GlassParams::from_recipe(&recipe, theme.is_dark);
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

pub(crate) fn label(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    text: &str,
    color: Rgba,
    family: Family,
    weight: Weight,
    px: f32,
) -> f32 {
    let clip = Rect::new(0, 0, canvas.width() as i32, canvas.height() as i32);
    canvas.draw_styled(x, y, text, color, family, weight, px, clip)
}

pub(crate) fn badge(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    text: &str,
    background: Rgba,
    foreground: Rgba,
    px: f32,
) -> f32 {
    let width = canvas.measure_text(text, Weight::Medium, px) + px * 1.6;
    let height = px + 8.0;
    canvas.fill_rounded_rect(
        Rect::new(
            x as i32,
            y as i32,
            width.ceil() as i32,
            height.ceil() as i32,
        ),
        (height / 2.0) as i32,
        background,
    );
    label(
        canvas,
        x + px * 0.8,
        y + 4.0,
        text,
        foreground,
        Family::Ui,
        Weight::Medium,
        px,
    );
    width
}

pub(crate) fn hairline(canvas: &mut Canvas, x: i32, y: i32, w: i32, color: Rgba) {
    canvas.fill_rect(Rect::new(x, y, w, 1), color);
}

pub(crate) fn icon(canvas: &mut Canvas, glyph: Icon, x: i32, y: i32, size: i32, color: Rgba) {
    glyph.draw(canvas, Rect::new(x, y, size, size), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_draws_a_label_at_the_final_size() {
        let mut canvas = Canvas::at_device_scale(200, 80, 2, Rgba::rgb(0, 0, 0));
        label(
            &mut canvas,
            8.0,
            8.0,
            "Events",
            Rgba::rgb(255, 255, 255),
            Family::Ui,
            Weight::Medium,
            21.0,
        );
        let lit = canvas.pixels().iter().filter(|&&p| p != 0).count();
        assert!(lit > 60, "expected glyph pixels, found {lit}");
    }

    #[test]
    fn a_badge_is_wide_enough_for_its_text() {
        let mut canvas = Canvas::at_device_scale(240, 60, 2, Rgba::rgb(0, 0, 0));
        let width = badge(
            &mut canvas,
            4.0,
            4.0,
            "Critical",
            Rgba::rgb(90, 20, 20),
            Rgba::rgb(255, 220, 220),
            13.0,
        );
        let text = canvas.measure_text("Critical", Weight::Medium, 13.0);
        assert!(width >= text, "badge {width} narrower than text {text}");
    }
}
