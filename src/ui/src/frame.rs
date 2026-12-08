use crate::canvas::{Canvas, Rect};
use crate::theme::Rgba;

pub const TITLE_HEIGHT: i32 = 40;
pub const BORDER: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn backdrop(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(28, 28, 30),
            Theme::Light => Rgba::rgb(214, 216, 220),
        }
    }

    pub fn desktop_shade(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(22, 22, 24),
            Theme::Light => Rgba::rgb(202, 205, 210),
        }
    }

    pub fn window_fill(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(32, 32, 34),
            Theme::Light => Rgba::rgb(243, 244, 246),
        }
    }

    pub fn title_fill(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(38, 38, 40),
            Theme::Light => Rgba::rgb(248, 249, 250),
        }
    }

    pub fn border(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(58, 58, 61),
            Theme::Light => Rgba::rgb(186, 190, 196),
        }
    }

    pub fn title_text(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(232, 233, 236),
            Theme::Light => Rgba::rgb(28, 30, 34),
        }
    }

    pub fn control(self) -> Rgba {
        match self {
            Theme::Dark => Rgba::rgb(210, 212, 216),
            Theme::Light => Rgba::rgb(62, 66, 72),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowFrame {
    pub canvas_width: i32,
    pub canvas_height: i32,
    pub margin: i32,
    pub radius: i32,
}

impl WindowFrame {
    pub fn new(canvas_width: i32, canvas_height: i32, margin: i32, radius: i32) -> Self {
        Self {
            canvas_width,
            canvas_height,
            margin,
            radius,
        }
    }

    pub fn window_rect(self) -> Rect {
        Rect::new(
            self.margin,
            self.margin,
            self.canvas_width - self.margin * 2,
            self.canvas_height - self.margin * 2,
        )
    }

    pub fn content_rect(self) -> Rect {
        let window = self.window_rect();
        Rect::new(
            window.x + BORDER,
            window.y + TITLE_HEIGHT + BORDER,
            window.w - BORDER * 2,
            window.h - TITLE_HEIGHT - BORDER * 2,
        )
    }
}

pub fn paint_frame(canvas: &mut Canvas, frame: WindowFrame, theme: Theme, title: &str) {
    let width = canvas.width() as i32;
    let height = canvas.height() as i32;
    paint_backdrop(canvas, width, height, theme);
    let window = frame.window_rect();
    canvas.soft_shadow(window, frame.radius, 36, 0.55);
    canvas.soft_shadow(
        Rect::new(window.x + 2, window.y + 6, window.w - 4, window.h - 4),
        frame.radius,
        12,
        0.35,
    );
    canvas.fill_squircle(window, frame.radius, 0.6, theme.window_fill());
    paint_title_bar(canvas, frame, theme, title);
    canvas.stroke_squircle(window, frame.radius, 0.6, theme.border());
}

fn paint_backdrop(canvas: &mut Canvas, width: i32, height: i32, theme: Theme) {
    canvas.clear(theme.desktop_shade());
    let band = (height / 6).max(1);
    let base = theme.backdrop();
    let shade = theme.desktop_shade();
    for row in 0..height {
        let t = (row as f32 / band as f32).min(1.0);
        let colour = mix(base, shade, t * 0.45);
        canvas.fill_rect(Rect::new(0, row, width, 1), colour);
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba::rgb(
        (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
    )
}

fn paint_title_bar(canvas: &mut Canvas, frame: WindowFrame, theme: Theme, title: &str) {
    let window = frame.window_rect();
    let bar = Rect::new(
        window.x + BORDER,
        window.y + BORDER,
        window.w - BORDER * 2,
        TITLE_HEIGHT,
    );
    let clip_top = crate::canvas::Rect::new(bar.x, bar.y, bar.w, bar.h + frame.radius);
    canvas.fill_rect_clipped(bar, theme.title_fill(), clip_top);
    canvas.fill_rect(
        Rect::new(bar.x, bar.y + bar.h, bar.w, 1),
        theme.border(),
    );

    let icon_box = 20;
    let icon_x = bar.x + 14;
    let icon_y = bar.y + (TITLE_HEIGHT - icon_box) / 2;
    crate::mark::paint_mark_in_tile(
        canvas,
        Rect::new(icon_x, icon_y, icon_box, icon_box),
        Rgba::rgb(24, 24, 26),
        Rgba::rgb(255, 255, 255),
    );

    crate::interior::label(
        canvas,
        (icon_x + icon_box + 10) as f32,
        (bar.y + 11) as f32,
        title,
        theme.title_text(),
        crate::text::Family::Ui,
        crate::text::Weight::Medium,
        14.0,
    );

    paint_controls(canvas, bar, theme);
}

fn paint_controls(canvas: &mut Canvas, bar: Rect, theme: Theme) {
    let colour = theme.control();
    let cy = bar.y + TITLE_HEIGHT / 2;
    let close_cx = bar.x + bar.w - 26;
    let max_cx = close_cx - 46;
    let min_cx = max_cx - 46;

    let arm = 5;
    canvas.draw_line(
        close_cx - arm,
        cy - arm,
        close_cx + arm,
        cy + arm,
        colour,
    );
    canvas.draw_line(
        close_cx - arm,
        cy + arm,
        close_cx + arm,
        cy - arm,
        colour,
    );

    canvas.stroke_rect(Rect::new(max_cx - 5, cy - 5, 11, 11), colour);

    canvas.draw_line(min_cx - 6, cy, min_cx + 6, cy, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_rect_sits_inside_the_window_below_the_title() {
        let frame = WindowFrame::new(400, 300, 20, 12);
        let window = frame.window_rect();
        let content = frame.content_rect();
        assert!(content.x > window.x);
        assert!(content.y >= window.y + TITLE_HEIGHT);
        assert!(content.x + content.w <= window.x + window.w);
        assert!(content.y + content.h <= window.y + window.h);
    }

    #[test]
    fn the_desktop_backdrop_is_not_the_window_fill() {
        for theme in [Theme::Dark, Theme::Light] {
            assert_ne!(theme.backdrop(), theme.window_fill());
            assert_ne!(theme.title_fill(), theme.window_fill());
        }
    }

    #[test]
    fn a_painted_frame_leaves_a_margin_of_backdrop_around_the_window() {
        let mut canvas = Canvas::new(360, 280, Rgba::rgb(0, 0, 0));
        let frame = WindowFrame::new(360, 280, 24, 14);
        paint_frame(&mut canvas, frame, Theme::Light, "LogForge-SIEM");
        let corner = canvas.pixels()[0];
        let inside = canvas.pixels()[140 * 360 + 180];
        assert_ne!(corner, inside, "the window must stand out from the desktop");
    }
}
