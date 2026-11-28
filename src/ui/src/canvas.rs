//! Software pixel buffer (`Canvas`) with anti-free crisp 4 px primitives, tabular bitmap font rendering, and PNG export.

use crate::theme::Rgba;
use font8x8::UnicodeFonts;

/// Axis-aligned pixel rectangle.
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

/// 32-bit `0RGB` pixel framebuffer written directly to `softbuffer` or encoded to PNG for chart exports.
#[derive(Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, clear: Rgba) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![clear.to_u32_0rgb(); len],
        }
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
        self.pixels
            .resize(self.width as usize * self.height as usize, clear.to_u32_0rgb());
        self.clear(clear);
    }

    pub fn clear(&mut self, color: Rgba) {
        self.pixels.fill(color.to_u32_0rgb());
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
            let row = &mut self.pixels[y as usize * stride + x0 as usize..y as usize * stride + x1 as usize];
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
            self.set_pixel(
                rect.x + rect.w - 1 - inset,
                rect.y + rect.h - 1 - dy,
                color,
            );
        }
    }

    /// Bresenham line rasterizer for custom line charts, crosshairs, and ring arcs.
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

    /// Renders crisp tabular-figure glyphs at integer scale (`1` = 8 px, `2` = 16 px for 200% scaling).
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

    /// Blits an RGBA image buffer (such as `assets/brand/sonix-devs.png` loaded at runtime) onto the canvas.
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

    /// Encodes a rectangular region of the canvas as a valid PNG byte buffer (used by chart PNG export).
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
