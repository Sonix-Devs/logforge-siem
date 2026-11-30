use crate::theme::Rgba;
use font8x8::UnicodeFonts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub scale: i32,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LayoutSnapshot {
    pub rects: Vec<Rect>,
    pub texts: Vec<TextRun>,
}

#[derive(Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
    layout: Option<LayoutSnapshot>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, clear: Rgba) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![clear.to_u32_0rgb(); len],
            layout: None,
        }
    }

    pub fn record_layout(&mut self) {
        self.layout = Some(LayoutSnapshot::default());
    }

    pub fn layout(&self) -> Option<&LayoutSnapshot> {
        self.layout.as_ref()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn resize(&mut self, width: u32, height: u32, clear: Rgba) {
        self.width = width.max(1);
        self.height = height.max(1);
        self.pixels.resize(
            self.width as usize * self.height as usize,
            clear.to_u32_0rgb(),
        );
        self.clear(clear);
    }

    pub fn clear(&mut self, color: Rgba) {
        self.pixels.fill(color.to_u32_0rgb());
    }

    fn note_rect(&mut self, rect: Rect) {
        if let Some(layout) = self.layout.as_mut() {
            if !layout.rects.contains(&rect) {
                layout.rects.push(rect);
            }
        }
    }

    fn note_text(&mut self, x: i32, y: i32, text: &str, scale: i32) {
        if let Some(layout) = self.layout.as_mut() {
            layout.texts.push(TextRun {
                x,
                y,
                text: text.to_string(),
                scale,
            });
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = y as usize * self.width as usize + x as usize;
        self.pixels[idx] = color.to_u32_0rgb();
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        self.note_rect(rect);
        let x0 = rect.x.max(0);
        let y0 = rect.y.max(0);
        let x1 = (rect.x + rect.w).min(self.width as i32);
        let y1 = (rect.y + rect.h).min(self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let val = color.to_u32_0rgb();
        let stride = self.width as usize;
        for y in y0..y1 {
            let row = &mut self.pixels
                [y as usize * stride + x0 as usize..y as usize * stride + x1 as usize];
            row.fill(val);
        }
    }

    pub fn stroke_rect(&mut self, rect: Rect, color: Rgba) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        self.fill_rect(Rect::new(rect.x, rect.y, rect.w, 1), color);
        self.fill_rect(Rect::new(rect.x, rect.y + rect.h - 1, rect.w, 1), color);
        self.fill_rect(Rect::new(rect.x, rect.y, 1, rect.h), color);
        self.fill_rect(Rect::new(rect.x + rect.w - 1, rect.y, 1, rect.h), color);
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: i32, color: Rgba) {
        let r = radius.clamp(0, (rect.w.min(rect.h)) / 2);
        if r == 0 {
            self.fill_rect(rect, color);
            return;
        }
        for dy in 0..rect.h {
            let py = rect.y + dy;
            let inset = if dy < r {
                corner_inset(r, r - 1 - dy)
            } else if dy >= rect.h - r {
                corner_inset(r, dy - (rect.h - r))
            } else {
                0
            };
            self.fill_rect(Rect::new(rect.x + inset, py, rect.w - inset * 2, 1), color);
        }
    }

    pub fn fill_squircle(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let shape =
            crate::squircle::Squircle::new(rect.w as f32, rect.h as f32, radius as f32, smoothing);
        let val = color.to_u32_0rgb();
        let stride = self.width as usize;
        let half_w = rect.w as f32 / 2.0;
        let y0 = rect.y.max(0);
        let y1 = (rect.y + rect.h).min(self.height as i32);
        for py in y0..y1 {
            let local_y = (py - rect.y) as f32 + 0.5;
            let half = shape.half_width_at(local_y);
            let left = rect.x + (half_w - half).round() as i32;
            let right = rect.x + (half_w + half).round() as i32;
            let x0 = left.max(0);
            let x1 = right.min(self.width as i32);
            if x1 <= x0 {
                continue;
            }
            let start = py as usize * stride + x0 as usize;
            let row = &mut self.pixels[start..start + (x1 - x0) as usize];
            row.fill(val);
        }
    }

    pub fn stroke_squircle(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let shape =
            crate::squircle::Squircle::new(rect.w as f32, rect.h as f32, radius as f32, smoothing);
        let half_w = rect.w as f32 / 2.0;
        let y0 = rect.y.max(0);
        let y1 = (rect.y + rect.h).min(self.height as i32);
        for py in y0..y1 {
            let local_y = (py - rect.y) as f32 + 0.5;
            let half = shape.half_width_at(local_y);
            let left = rect.x + (half_w - half).round() as i32;
            let right = rect.x + (half_w + half).round() as i32 - 1;
            self.set_pixel(left, py, color);
            self.set_pixel(right, py, color);
        }
        let top = rect.y;
        let bottom = rect.y + rect.h - 1;
        for px in rect.x..rect.x + rect.w {
            let local_x = (px - rect.x) as f32 + 0.5;
            if shape.contains(local_x, 0.5) {
                self.set_pixel(px, top, color);
            }
            if shape.contains(local_x, rect.h as f32 - 0.5) {
                self.set_pixel(px, bottom, color);
            }
        }
    }

    pub fn stroke_rounded_rect(&mut self, rect: Rect, radius: i32, color: Rgba) {
        let r = radius.clamp(0, (rect.w.min(rect.h)) / 2);
        if r <= 1 {
            self.stroke_rect(rect, color);
            return;
        }
        self.fill_rect(Rect::new(rect.x + r, rect.y, rect.w - 2 * r, 1), color);
        self.fill_rect(
            Rect::new(rect.x + r, rect.y + rect.h - 1, rect.w - 2 * r, 1),
            color,
        );
        self.fill_rect(Rect::new(rect.x, rect.y + r, 1, rect.h - 2 * r), color);
        self.fill_rect(
            Rect::new(rect.x + rect.w - 1, rect.y + r, 1, rect.h - 2 * r),
            color,
        );
        for dy in 0..r {
            let inset = corner_inset(r, r - 1 - dy);
            self.set_pixel(rect.x + inset, rect.y + dy, color);
            self.set_pixel(rect.x + rect.w - 1 - inset, rect.y + dy, color);
            self.set_pixel(rect.x + inset, rect.y + rect.h - 1 - dy, color);
            self.set_pixel(rect.x + rect.w - 1 - inset, rect.y + rect.h - 1 - dy, color);
        }
    }

    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Rgba) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_pixel(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, color: Rgba, scale: i32) {
        let clip = Rect::new(0, 0, self.width as i32, self.height as i32);
        self.draw_text_clipped(x, y, text, color, scale, clip);
    }

    pub fn draw_text_clipped(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        color: Rgba,
        scale: i32,
        clip: Rect,
    ) {
        self.note_text(x, y, text, scale);
        let s = scale.clamp(1, 4);
        let mut cursor_x = x;
        for ch in text.chars() {
            if cursor_x > clip.x + clip.w {
                break;
            }
            if let Some(glyph) = font8x8::BASIC_FONTS
                .get(ch)
                .or_else(|| font8x8::BASIC_FONTS.get('?'))
            {
                for (row_idx, &bits) in glyph.iter().enumerate() {
                    for col_idx in 0..8 {
                        if (bits >> col_idx) & 1 == 1 {
                            for sy in 0..s {
                                for sx in 0..s {
                                    let px = cursor_x + col_idx * s + sx;
                                    let py = y + row_idx as i32 * s + sy;
                                    if clip.contains(px, py) {
                                        self.set_pixel(px, py, color);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            cursor_x += 8 * s;
        }
    }

    pub fn blit_rgba(&mut self, dst_x: i32, dst_y: i32, img_w: u32, img_h: u32, rgba: &[u8]) {
        for row in 0..img_h {
            for col in 0..img_w {
                let idx = (row as usize * img_w as usize + col as usize) * 4;
                if idx + 3 >= rgba.len() {
                    return;
                }
                let alpha = rgba[idx + 3];
                if alpha > 32 {
                    self.set_pixel(
                        dst_x + col as i32,
                        dst_y + row as i32,
                        Rgba::rgb(rgba[idx], rgba[idx + 1], rgba[idx + 2]),
                    );
                }
            }
        }
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            let mut rgb = Vec::with_capacity(self.pixels.len() * 3);
            for &px in &self.pixels {
                rgb.push(((px >> 16) & 0xFF) as u8);
                rgb.push(((px >> 8) & 0xFF) as u8);
                rgb.push((px & 0xFF) as u8);
            }
            writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
        }
        Ok(out)
    }
}

fn corner_inset(radius: i32, dist_from_center: i32) -> i32 {
    let r2 = (radius * radius) as f64;
    let d2 = (dist_from_center * dist_from_center) as f64;
    let dx = (r2 - d2).max(0.0).sqrt();
    (radius as f64 - dx).round().max(0.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(canvas: &Canvas, x: i32, y: i32) -> bool {
        canvas.pixels()[y as usize * canvas.width() as usize + x as usize] != 0
    }

    #[test]
    fn squircle_fill_covers_the_centre_and_spares_the_corner() {
        let mut canvas = Canvas::new(120, 80, Rgba::rgb(0, 0, 0));
        canvas.fill_squircle(Rect::new(0, 0, 120, 80), 20, 0.8, Rgba::rgb(255, 255, 255));
        assert!(painted(&canvas, 60, 40));
        assert!(!painted(&canvas, 1, 1));
        assert!(painted(&canvas, 60, 1));
        assert!(painted(&canvas, 1, 40));
    }

    #[test]
    fn smooth_squircle_fills_more_of_the_corner_than_a_quarter_circle() {
        let mut round = Canvas::new(100, 100, Rgba::rgb(0, 0, 0));
        round.fill_squircle(Rect::new(0, 0, 100, 100), 30, 0.0, Rgba::rgb(255, 255, 255));
        let mut smooth = Canvas::new(100, 100, Rgba::rgb(0, 0, 0));
        smooth.fill_squircle(Rect::new(0, 0, 100, 100), 30, 1.0, Rgba::rgb(255, 255, 255));
        let mut round_corner = 0;
        let mut smooth_corner = 0;
        for y in 0..12 {
            for x in 0..12 {
                round_corner += painted(&round, x, y) as i32;
                smooth_corner += painted(&smooth, x, y) as i32;
            }
        }
        assert!(smooth_corner > round_corner);
    }

    #[test]
    fn squircle_fill_clips_to_the_canvas() {
        let mut canvas = Canvas::new(40, 40, Rgba::rgb(0, 0, 0));
        canvas.fill_squircle(
            Rect::new(-20, -20, 80, 80),
            12,
            0.6,
            Rgba::rgb(255, 255, 255),
        );
        assert!(painted(&canvas, 20, 20));
    }

    #[test]
    fn stroke_squircle_marks_the_border_not_the_middle() {
        let mut canvas = Canvas::new(100, 60, Rgba::rgb(0, 0, 0));
        canvas.stroke_squircle(Rect::new(0, 0, 100, 60), 16, 0.7, Rgba::rgb(255, 255, 255));
        assert!(!painted(&canvas, 50, 30));
        assert!(painted(&canvas, 50, 0));
    }

    #[test]
    fn empty_rect_draws_nothing() {
        let mut canvas = Canvas::new(10, 10, Rgba::rgb(0, 0, 0));
        canvas.fill_squircle(Rect::new(0, 0, 0, 0), 4, 0.5, Rgba::rgb(255, 255, 255));
        assert!(canvas.pixels().iter().all(|pixel| *pixel == 0));
    }
}
