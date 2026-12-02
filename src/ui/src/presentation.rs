use crate::canvas::{Canvas, Rect};
use crate::theme::Rgba;

pub const MINOR_STEP: i32 = 8;
pub const MAJOR_STEP: i32 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presentation {
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    pub window_margin: i32,
    pub corner_radius: i32,
}

impl Presentation {
    pub const README: Self = Self {
        width: 2880,
        height: 2080,
        scale: 2,
        window_margin: 160,
        corner_radius: 28,
    };

    pub const SOCIAL: Self = Self {
        width: 2560,
        height: 1280,
        scale: 2,
        window_margin: 0,
        corner_radius: 24,
    };

    pub fn window_rect(self) -> Rect {
        Rect::new(
            self.window_margin,
            self.window_margin,
            self.width as i32 - self.window_margin * 2,
            self.height as i32 - self.window_margin * 2,
        )
    }
}

pub fn grid_line_strength(index: i32, major_every: i32) -> f32 {
    if index % major_every == 0 {
        0.085
    } else {
        0.032
    }
}

pub fn paint_millimetre_grid(canvas: &mut Canvas, minor: i32, major: i32) {
    let w = canvas.width() as i32;
    let h = canvas.height() as i32;
    let minor_color = Rgba::rgb(255, 255, 255);
    let mut x = 0;
    let mut index = 0;
    while x <= w {
        let strength = grid_line_strength(index, major / minor.max(1));
        canvas.stroke_line_aa(
            x as f32 + 0.5,
            0.0,
            x as f32 + 0.5,
            h as f32,
            if strength > 0.05 { 1.0 } else { 0.7 },
            Rgba {
                r: minor_color.r,
                g: minor_color.g,
                b: minor_color.b,
                a: (strength * 255.0) as u8,
            },
        );
        x += minor;
        index += 1;
    }
    let mut y = 0;
    index = 0;
    while y <= h {
        let strength = grid_line_strength(index, major / minor.max(1));
        canvas.stroke_line_aa(
            0.0,
            y as f32 + 0.5,
            w as f32,
            y as f32 + 0.5,
            if strength > 0.05 { 1.0 } else { 0.7 },
            Rgba {
                r: minor_color.r,
                g: minor_color.g,
                b: minor_color.b,
                a: (strength * 255.0) as u8,
            },
        );
        y += minor;
        index += 1;
    }
}

pub fn paint_soft_shadow(canvas: &mut Canvas, rect: Rect, radius: i32, spread: i32, alpha: f32) {
    for step in (0..spread).rev() {
        let t = 1.0 - (step as f32 / spread.max(1) as f32);
        let grow = step;
        let shade = Rect::new(
            rect.x - grow,
            rect.y - grow,
            rect.w + grow * 2,
            rect.h + grow * 2,
        );
        let a = (alpha * (1.0 - t).powi(2) * 255.0 * 0.09) as u8;
        if a == 0 {
            continue;
        }
        canvas.fill_rounded_rect(
            shade,
            radius + grow,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a,
            },
        );
    }
}

pub fn paint_window_on_grid(
    canvas: &mut Canvas,
    window: Rect,
    radius: i32,
    draw_window: &mut dyn FnMut(&mut Canvas, Rect),
) {
    paint_millimetre_grid(canvas, MINOR_STEP, MAJOR_STEP);
    paint_soft_shadow(canvas, window, radius, 56, 1.0);
    canvas.fill_rounded_rect(window, radius, Rgba::rgb(9, 10, 14));
    draw_window(canvas, window);
    canvas.stroke_rounded_rect(window, radius, Rgba::rgb(38, 42, 52));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readme_presentation_is_two_times_a_1440_by_900_window() {
        let p = Presentation::README;
        let window = p.window_rect();
        assert_eq!(window.w, 1440 * 2);
        assert_eq!(window.h, 900 * 2);
        assert_eq!(p.width, 2880 + 0);
        assert_eq!(p.height, 2080);
    }

    #[test]
    fn the_social_presentation_is_1280_by_640_at_two_times() {
        let p = Presentation::SOCIAL;
        assert_eq!(p.width, 1280 * 2);
        assert_eq!(p.height, 640 * 2);
    }

    #[test]
    fn major_grid_lines_are_stronger_than_minor_ones() {
        assert!(grid_line_strength(0, 5) > grid_line_strength(1, 5));
        assert!(grid_line_strength(10, 5) > grid_line_strength(11, 5));
    }

    #[test]
    fn the_grid_paints_on_black_and_stays_dim() {
        let mut canvas = Canvas::new(240, 160, Rgba::rgb(0, 0, 0));
        paint_millimetre_grid(&mut canvas, MINOR_STEP, MAJOR_STEP);
        let lit = canvas.pixels().iter().filter(|p| **p != 0).count();
        assert!(lit > 0, "the grid drew nothing");
        let brightest = canvas
            .pixels()
            .iter()
            .map(|p| (*p >> 16) & 0xff)
            .max()
            .unwrap_or(0);
        assert!(brightest > 3, "the grid is invisible");
        assert!(brightest < 60, "the grid is too bright at {brightest}");
        let centre = canvas.pixels()[80 * 240 + 120];
        assert_eq!(centre & 0xffffff, 0, "the cell interior is not black");
    }
}
