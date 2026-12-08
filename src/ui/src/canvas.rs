use crate::theme::Rgba;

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
    scale: u32,
    pixels: Vec<u32>,
    layout: Option<LayoutSnapshot>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, clear: Rgba) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            scale: 1,
            pixels: vec![clear.to_u32_0rgb(); len],
            layout: None,
        }
    }

    pub fn at_device_scale(logical_w: u32, logical_h: u32, scale: u32, clear: Rgba) -> Self {
        let scale = scale.max(1);
        let mut canvas = Self::new(logical_w * scale, logical_h * scale, clear);
        canvas.scale = scale;
        canvas
    }

    pub fn device_scale(&self) -> u32 {
        self.scale
    }

    fn device_len(&self, logical: i32) -> i32 {
        logical * self.scale as i32
    }

    fn device_rect(&self, rect: Rect) -> Rect {
        let s = self.scale as i32;
        if s == 1 {
            return rect;
        }
        Rect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s)
    }

    pub fn record_layout(&mut self) {
        self.layout = Some(LayoutSnapshot::default());
    }

    pub fn layout(&self) -> Option<&LayoutSnapshot> {
        self.layout.as_ref()
    }

    pub fn width(&self) -> u32 {
        self.width / self.scale
    }

    pub fn height(&self) -> u32 {
        self.height / self.scale
    }

    pub fn device_width(&self) -> u32 {
        self.width
    }

    pub fn device_height(&self) -> u32 {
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
    fn blend_device_pixel(&mut self, x: i32, y: i32, color: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let a = coverage.clamp(0.0, 1.0);
        if a <= 0.002 {
            return;
        }
        let idx = y as usize * self.width as usize + x as usize;
        let dst = self.pixels[idx];
        let dr = ((dst >> 16) & 0xff) as f32;
        let dg = ((dst >> 8) & 0xff) as f32;
        let db = (dst & 0xff) as f32;
        let r = dr + (color.r as f32 - dr) * a;
        let g = dg + (color.g as f32 - dg) * a;
        let b = db + (color.b as f32 - db) * a;
        self.pixels[idx] = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba, coverage: f32) {
        let s = self.scale as i32;
        self.blend_device_pixel(x * s, y * s, color, coverage);
    }

    pub fn blend_pixel_rows(&mut self, rect: Rect, color: Rgba, coverage: f32) {
        let rr = self.device_rect(rect);
        for py in rr.y..(rr.y + rr.h) {
            for px in rr.x..(rr.x + rr.w) {
                self.blend_device_pixel(px, py, color, coverage);
            }
        }
    }

    fn stroke_line_aa_device(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Rgba) {
        let half = (width * 0.5).max(0.5);
        let min_x = (x0.min(x1) - half - 1.0).floor() as i32;
        let max_x = (x0.max(x1) + half + 1.0).ceil() as i32;
        let min_y = (y0.min(y1) - half - 1.0).floor() as i32;
        let max_y = (y0.max(y1) + half + 1.0).ceil() as i32;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = (dx * dx + dy * dy).max(0.0001);
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let t = (((cx - x0) * dx + (cy - y0) * dy) / len2).clamp(0.0, 1.0);
                let nx = x0 + t * dx;
                let ny = y0 + t * dy;
                let dist = ((cx - nx).powi(2) + (cy - ny).powi(2)).sqrt();
                let coverage = (half + 0.5 - dist).clamp(0.0, 1.0);
                self.blend_device_pixel(px, py, color, coverage);
            }
        }
    }

    fn fill_circle_aa_device(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let min_x = (cx - radius - 1.0).floor() as i32;
        let max_x = (cx + radius + 1.0).ceil() as i32;
        let min_y = (cy - radius - 1.0).floor() as i32;
        let max_y = (cy + radius + 1.0).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let coverage = (radius + 0.5 - dist).clamp(0.0, 1.0);
                self.blend_device_pixel(px, py, color, coverage);
            }
        }
    }

    fn fill_polygon_aa_device(&mut self, points: &[(f32, f32)], color: Rgba) {
        if points.len() < 3 {
            return;
        }
        let min_x = points.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32;
        let max_x = points.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
        let min_y = points.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let max_y = points.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        let sub = 4;
        let step = 1.0 / sub as f32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let mut hits = 0;
                for sy in 0..sub {
                    for sx in 0..sub {
                        let tx = px as f32 + (sx as f32 + 0.5) * step;
                        let ty = py as f32 + (sy as f32 + 0.5) * step;
                        if point_in_polygon(tx, ty, points) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    let coverage = hits as f32 / (sub * sub) as f32;
                    self.blend_device_pixel(px, py, color, coverage);
                }
            }
        }
    }

    #[inline]
    fn set_device_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = y as usize * self.width as usize + x as usize;
        self.pixels[idx] = color.to_u32_0rgb();
    }

    fn fill_rect_device(&mut self, rect: Rect, color: Rgba) {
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
        self.fill_rect_device(Rect::new(rect.x, rect.y, rect.w, 1), color);
        self.fill_rect_device(Rect::new(rect.x, rect.y + rect.h - 1, rect.w, 1), color);
        self.fill_rect_device(Rect::new(rect.x, rect.y, 1, rect.h), color);
        self.fill_rect_device(Rect::new(rect.x + rect.w - 1, rect.y, 1, rect.h), color);
    }

    fn fill_rounded_rect_device(&mut self, rect: Rect, radius: i32, color: Rgba) {
        let r = radius.clamp(0, (rect.w.min(rect.h)) / 2);
        if r == 0 {
            self.fill_rect_device(rect, color);
            return;
        }
        let rf = r as f32;
        let y0 = rect.y.max(0);
        let y1 = (rect.y + rect.h).min(self.height as i32);
        for py in y0..y1 {
            let cy = (py - rect.y) as f32 + 0.5;
            let corner_center_y = if cy < rf {
                rf
            } else if cy > rect.h as f32 - rf {
                rect.h as f32 - rf
            } else {
                cy
            };
            let dy = cy - corner_center_y;
            let reach = (rf * rf - (dy * dy).min(rf * rf)).max(0.0).sqrt();
            let left = rect.x as f32 + rf - reach;
            let right = rect.x as f32 + rect.w as f32 - rf + reach;
            let x0 = (left.floor() as i32).max(0);
            let x1 = (right.ceil() as i32).min(self.width as i32);
            for px in x0..x1 {
                let cx = px as f32 + 0.5;
                let coverage = (cx - left + 0.5).min(right - cx + 0.5).min(1.0);
                if coverage > 0.0 {
                    self.blend_device_pixel(px, py, color, coverage.clamp(0.0, 1.0));
                }
            }
        }
    }

    fn fill_squircle_device(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let shape =
            crate::squircle::Squircle::new(rect.w as f32, rect.h as f32, radius as f32, smoothing);
        let half_w = rect.w as f32 / 2.0;
        let y0 = (rect.y - 1).max(0);
        let y1 = (rect.y + rect.h + 1).min(self.height as i32);
        for py in y0..y1 {
            let local_y = (py - rect.y) as f32 + 0.5;
            let half = shape.half_width_at(local_y);
            let left = rect.x as f32 + (half_w - half);
            let right = rect.x as f32 + (half_w + half);
            let x0 = (left.floor() as i32).max(0);
            let x1 = (right.ceil() as i32).min(self.width as i32);
            for px in x0..x1 {
                let coverage = (right - px as f32).min(1.0).min(px as f32 + 1.0 - left);
                self.blend_device_pixel(px, py, color, coverage);
            }
        }
    }

    fn stroke_squircle_device(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let outer =
            crate::squircle::Squircle::new(rect.w as f32, rect.h as f32, radius as f32, smoothing);
        let inner = crate::squircle::Squircle::new(
            (rect.w - 2).max(2) as f32,
            (rect.h - 2).max(2) as f32,
            (radius - 1).max(0) as f32,
            smoothing,
        );
        let half_w = rect.w as f32 / 2.0;
        let y0 = rect.y.max(0);
        let y1 = (rect.y + rect.h).min(self.height as i32);
        for py in y0..y1 {
            let local_y = (py - rect.y) as f32 + 0.5;
            let outer_half = outer.half_width_at(local_y);
            let inner_y = local_y - 1.0;
            let inner_half = if inner_y >= 0.0 && inner_y <= rect.h as f32 - 2.0 {
                inner.half_width_at(inner_y)
            } else {
                0.0
            };
            let outer_left = rect.x as f32 + (half_w - outer_half);
            let outer_right = rect.x as f32 + (half_w + outer_half);
            let inner_left = rect.x as f32 + (half_w - inner_half) + 1.0;
            let inner_right = rect.x as f32 + (half_w + inner_half) - 1.0;
            let x0 = (outer_left.floor() as i32 - 1).max(0);
            let x1 = (outer_right.ceil() as i32 + 1).min(self.width as i32);
            for px in x0..x1 {
                let cx = px as f32 + 0.5;
                let covered_left = (cx - outer_left + 0.5).clamp(0.0, 1.0);
                let covered_right = (outer_right - cx + 0.5).clamp(0.0, 1.0);
                let covered = covered_left.min(covered_right);
                let hole_left = (cx - inner_left + 0.5).clamp(0.0, 1.0);
                let hole_right = (inner_right - cx + 0.5).clamp(0.0, 1.0);
                let hole = hole_left.min(hole_right);
                let coverage = covered - hole;
                if coverage > 0.004 {
                    self.blend_device_pixel(px, py, color, coverage);
                }
            }
        }
    }

    fn inner_highlight_device(&mut self, rect: Rect, radius: i32, alpha: f32) {
        let light = Rgba::rgb(255, 255, 255);
        let top = Rgba {
            r: light.r,
            g: light.g,
            b: light.b,
            a: (alpha.clamp(0.0, 1.0) * 255.0) as u8,
        };
        let inset = Rect::new(rect.x + 1, rect.y + 1, rect.w - 2, rect.h - 2);
        if inset.w <= 0 || inset.h <= 0 {
            return;
        }
        let r = radius.clamp(0, inset.h / 2);
        for step in 0..2 {
            let width = 2 - step;
            let shade = Rgba {
                a: ((top.a as f32) * (1.0 - step as f32 * 0.45)) as u8,
                ..top
            };
            let layer = Rect::new(
                inset.x,
                inset.y + step,
                inset.w - step,
                (inset.h / 3).max(1) - step.min(1),
            );
            if layer.w > 0 && layer.h > 0 {
                self.fill_rounded_rect_top_only(layer, r, shade, width);
            }
        }
    }

    fn fill_rounded_rect_top_only(&mut self, rect: Rect, _radius: i32, color: Rgba, rows: i32) {
        for row in 0..rows.max(1) {
            let y = rect.y + row;
            let fade = 1.0 - row as f32 / rows.max(1) as f32;
            for px in rect.x..rect.x + rect.w {
                self.blend_pixel(px, y, color, fade * (color.a as f32 / 255.0));
            }
        }
    }

    fn soft_shadow_device(&mut self, rect: Rect, radius: i32, spread: i32, alpha: f32) {
        if spread <= 0 || alpha <= 0.0 {
            return;
        }
        let x0 = (rect.x - spread).max(0);
        let y0 = (rect.y - spread).max(0);
        let x1 = (rect.x + rect.w + spread).min(self.width as i32);
        let y1 = (rect.y + rect.h + spread).min(self.height as i32);
        let w = (x1 - x0).max(1) as usize;
        let h = (y1 - y0).max(1) as usize;
        let shape = crate::squircle::Squircle::new(
            rect.w as f32,
            rect.h as f32,
            radius as f32,
            crate::squircle::Squircle::from_radius(radius as f32),
        );
        let mut mask = vec![0.0_f32; w * h];
        for row in 0..h {
            let local_y = (y0 + row as i32 - rect.y) as f32 + 0.5;
            if local_y < 0.0 || local_y >= rect.h as f32 {
                continue;
            }
            let half = shape.half_width_at(local_y);
            let left = rect.x as f32 + (rect.w as f32 * 0.5 - half) - x0 as f32;
            let right = rect.x as f32 + (rect.w as f32 * 0.5 + half) - x0 as f32;
            for col in 0..w {
                let coverage = (right - col as f32).min(1.0).min(col as f32 + 1.0 - left);
                mask[row * w + col] = coverage.max(0.0);
            }
        }
        let pass = (spread / 2).max(1) as usize;
        let mut scratch = vec![0.0_f32; w * h];
        for row in 0..h {
            for col in 0..w {
                let lo = col.saturating_sub(pass);
                let hi = (col + pass).min(w - 1);
                let mut acc = 0.0;
                for cell in lo..=hi {
                    acc += mask[row * w + cell];
                }
                scratch[row * w + col] = acc / (hi - lo + 1) as f32;
            }
        }
        for col in 0..w {
            for row in 0..h {
                let lo = row.saturating_sub(pass);
                let hi = (row + pass).min(h - 1);
                let mut acc = 0.0;
                for cell in lo..=hi {
                    acc += scratch[cell * w + col];
                }
                scratch[row * w + col] = acc / (hi - lo + 1) as f32;
            }
        }
        for row in 0..h {
            for col in 0..w {
                let outside = (scratch[row * w + col] - mask[row * w + col]).max(0.0);
                let strength = outside * alpha * 0.55;
                if strength <= 0.003 {
                    continue;
                }
                self.blend_pixel(
                    x0 + col as i32,
                    y0 + row as i32,
                    Rgba::rgb(0, 0, 0),
                    strength,
                );
            }
        }
    }

    fn stroke_rounded_rect_device(&mut self, rect: Rect, radius: i32, color: Rgba) {
        let r = radius.clamp(0, (rect.w.min(rect.h)) / 2);
        if r <= 1 {
            self.stroke_rect(rect, color);
            return;
        }
        self.fill_rect_device(Rect::new(rect.x + r, rect.y, rect.w - 2 * r, 1), color);
        self.fill_rect_device(
            Rect::new(rect.x + r, rect.y + rect.h - 1, rect.w - 2 * r, 1),
            color,
        );
        self.fill_rect_device(Rect::new(rect.x, rect.y + r, 1, rect.h - 2 * r), color);
        self.fill_rect_device(
            Rect::new(rect.x + rect.w - 1, rect.y + r, 1, rect.h - 2 * r),
            color,
        );
        for dy in 0..r {
            let inset = corner_inset(r, r - 1 - dy);
            self.set_device_pixel(rect.x + inset, rect.y + dy, color);
            self.set_device_pixel(rect.x + rect.w - 1 - inset, rect.y + dy, color);
            self.set_device_pixel(rect.x + inset, rect.y + rect.h - 1 - dy, color);
            self.set_device_pixel(rect.x + rect.w - 1 - inset, rect.y + rect.h - 1 - dy, color);
        }
    }

    fn draw_line_device(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Rgba) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_device_pixel(x0, y0, color);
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

    pub fn stroke_line_aa(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Rgba) {
        let s = self.scale as f32;
        self.stroke_line_aa_device(x0 * s, y0 * s, x1 * s, y1 * s, width * s, color);
    }

    pub fn fill_circle_aa(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let s = self.scale as f32;
        self.fill_circle_aa_device(cx * s, cy * s, radius * s, color);
    }

    pub fn fill_polygon_aa(&mut self, points: &[(f32, f32)], color: Rgba) {
        let s = self.scale as f32;
        let scaled: Vec<(f32, f32)> = points.iter().map(|(x, y)| (x * s, y * s)).collect();
        self.fill_polygon_aa_device(&scaled, color);
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        let s = self.scale as i32;
        self.set_device_pixel(x * s, y * s, color);
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Rgba) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        self.fill_rect_device(rr, color);
    }

    pub fn fill_rect_clipped(&mut self, rect: Rect, color: Rgba, clip: Rect) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        let cc = self.device_rect(clip);
        let x0 = rr.x.max(cc.x).max(0);
        let y0 = rr.y.max(cc.y).max(0);
        let x1 = (rr.x + rr.w).min(cc.x + cc.w).min(self.width as i32);
        let y1 = (rr.y + rr.h).min(cc.y + cc.h).min(self.height as i32);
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
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        let edge = self.scale as i32;
        self.fill_rect_device(Rect::new(rr.x, rr.y, rr.w, edge), color);
        self.fill_rect_device(Rect::new(rr.x, rr.y + rr.h - edge, rr.w, edge), color);
        self.fill_rect_device(Rect::new(rr.x, rr.y, edge, rr.h), color);
        self.fill_rect_device(Rect::new(rr.x + rr.w - edge, rr.y, edge, rr.h), color);
    }

    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: i32, color: Rgba) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        self.fill_rounded_rect_device(rr, radius * self.scale as i32, color);
    }

    pub fn fill_squircle(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        self.fill_squircle_device(rr, radius * self.scale as i32, smoothing, color);
    }

    pub fn stroke_squircle(&mut self, rect: Rect, radius: i32, smoothing: f32, color: Rgba) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        self.stroke_squircle_device(rr, radius * self.scale as i32, smoothing, color);
    }

    pub fn inner_highlight(&mut self, rect: Rect, radius: i32, alpha: f32) {
        let rr = self.device_rect(rect);
        self.inner_highlight_device(rr, radius * self.scale as i32, alpha);
    }

    pub fn soft_shadow(&mut self, rect: Rect, radius: i32, spread: i32, alpha: f32) {
        let rr = self.device_rect(rect);
        let s = self.scale as i32;
        self.soft_shadow_device(rr, radius * s, spread * s, alpha);
    }

    pub fn stroke_rounded_rect(&mut self, rect: Rect, radius: i32, color: Rgba) {
        self.note_rect(rect);
        let rr = self.device_rect(rect);
        self.stroke_rounded_rect_device(rr, radius * self.scale as i32, color);
    }

    pub fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Rgba) {
        let s = self.scale as i32;
        self.draw_line_device(x0 * s, y0 * s, x1 * s, y1 * s, color);
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, color: Rgba, scale: i32) {
        let clip = Rect::new(0, 0, self.width() as i32, self.height() as i32);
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
        let s = self.scale as f32;
        let device_clip = if s > 1.0 { self.device_rect(clip) } else { clip };
        self.draw_styled(
            x as f32 * s,
            y as f32 * s,
            text,
            color,
            crate::text::Family::Ui,
            crate::text::Weight::Regular,
            (scale.max(1) as f32 * crate::text::BASE_PX * s)
                .min(crate::text::MAX_TEXT_PX * s),
            device_clip,
        );
    }

    pub fn measure_text(&self, text: &str, weight: crate::text::Weight, px: f32) -> f32 {
        match crate::text::shared_engine() {
            Some(font) => font.measure(text, crate::text::Family::Ui, weight, px),
            None => text.chars().count() as f32 * px * 0.55,
        }
    }

    pub fn measure_text_in(
        &self,
        text: &str,
        family: crate::text::Family,
        weight: crate::text::Weight,
        px: f32,
    ) -> f32 {
        match crate::text::shared_engine() {
            Some(font) => font.measure(text, family, weight, px),
            None => text.chars().count() as f32 * px * 0.55,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_styled(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        color: Rgba,
        family: crate::text::Family,
        weight: crate::text::Weight,
        px: f32,
        clip: Rect,
    ) -> f32 {
        self.note_text(x as i32, y as i32, text, 1);
        let font = match crate::text::shared_engine() {
            Some(font) => font,
            None => return 0.0,
        };
        let clip = Rect::new(
            clip.x.max(0),
            clip.y.max(0),
            clip.w.min(self.width as i32 - clip.x.max(0)),
            clip.h.min(self.height as i32 - clip.y.max(0)),
        );
        if clip.w <= 0 || clip.h <= 0 {
            return 0.0;
        }
        let start_pen = x;
        let mut pen = x;
        for ch in text.chars() {
            let advance = font.advance_of(ch, family, weight, px);
            if pen > clip.x as f32 + clip.w as f32 {
                break;
            }
            let whole = pen.floor();
            let fraction = pen - whole;
            let subpixel = ((fraction * crate::text::SUBPIXEL_STEPS as f32).round() as usize)
                .min(crate::text::SUBPIXEL_STEPS - 1);
            if ch != ' ' {
                if let Some(glyph) = font.glyph_cached(ch, family, weight, px, subpixel) {
                    let base_y = y + font.metrics(family, weight, px).ascent_px;
                    let origin_x = whole as i32 + glyph.left;
                    let origin_y = (base_y + glyph.top as f32).round() as i32;
                    for row in 0..glyph.height {
                        for col in 0..glyph.width {
                            let cov = glyph.at(col, row);
                            if cov > 0.004 {
                                let px_x = origin_x + col as i32;
                                let px_y = origin_y + row as i32;
                                if clip.contains(px_x, px_y) {
                                    self.blend_device_pixel(px_x, px_y, color, cov);
                                }
                            }
                        }
                    }
                }
            }
            pen += advance;
        }
        (pen - start_pen) / self.scale as f32
    }

    pub fn blit_canvas(&mut self, dst_x: i32, dst_y: i32, src: &Canvas, clip: Rect) {
        for row in 0..src.height as i32 {
            for col in 0..src.width as i32 {
                let dx = dst_x + col;
                let dy = dst_y + row;
                if !clip.contains(dx, dy) {
                    continue;
                }
                let value = src.pixels[row as usize * src.width as usize + col as usize];
                self.set_device_pixel(
                    dx,
                    dy,
                    Rgba::rgb(
                        ((value >> 16) & 0xff) as u8,
                        ((value >> 8) & 0xff) as u8,
                        (value & 0xff) as u8,
                    ),
                );
            }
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
                    self.set_device_pixel(
                        dst_x + col as i32,
                        dst_y + row as i32,
                        Rgba::rgb(rgba[idx], rgba[idx + 1], rgba[idx + 2]),
                    );
                }
            }
        }
    }

    pub fn encode_png_rgba(&self, clear: Rgba) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
            let key = clear.to_u32_0rgb();
            for &px in &self.pixels {
                rgba.push(((px >> 16) & 0xFF) as u8);
                rgba.push(((px >> 8) & 0xFF) as u8);
                rgba.push((px & 0xFF) as u8);
                rgba.push(if px == key { 0 } else { 255 });
            }
            writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
        }
        Ok(out)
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

fn point_in_polygon(x: f32, y: f32, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = points.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi).max(1e-6) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod aa_tests {
    use super::*;

    fn lit(canvas: &Canvas) -> usize {
        canvas
            .pixels()
            .iter()
            .filter(|p| (**p & 0xffffff) != 0)
            .count()
    }

    fn red(canvas: &Canvas, x: usize, y: usize, width: usize) -> u32 {
        (canvas.pixels()[y * width + x] >> 16) & 0xff
    }

    #[test]
    fn a_squircle_edge_lands_on_partial_coverage_instead_of_a_jagged_round() {
        let mut canvas = Canvas::new(220, 140, Rgba::rgb(0, 0, 0));
        canvas.fill_squircle(
            Rect::new(10, 10, 200, 120),
            28,
            0.6,
            Rgba::rgb(200, 200, 200),
        );
        assert!(lit(&canvas) > 20_000);
        let shades: std::collections::BTreeSet<u32> = canvas
            .pixels()
            .iter()
            .map(|p| (*p >> 16) & 0xff)
            .filter(|v| *v > 0)
            .collect();
        assert!(
            shades.len() > 8,
            "the edge has only {} shades, so it is not anti aliased",
            shades.len()
        );
        let edges = canvas
            .pixels()
            .iter()
            .map(|p| (*p >> 16) & 0xff)
            .filter(|v| *v > 0 && *v < 200)
            .count();
        assert!(edges > 20, "no pixel is partially covered");
    }

    #[test]
    fn the_corner_of_a_squircle_is_not_reached_outside_the_shape() {
        let mut canvas = Canvas::new(220, 140, Rgba::rgb(0, 0, 0));
        canvas.fill_squircle(
            Rect::new(10, 10, 200, 120),
            28,
            0.6,
            Rgba::rgb(255, 255, 255),
        );
        assert_eq!(canvas.pixels()[10 * 220 + 10] & 0xffffff, 0);
        assert_eq!(canvas.pixels()[10 * 220 + 209] & 0xffffff, 0);
        assert_ne!(canvas.pixels()[70 * 220 + 110] & 0xffffff, 0);
    }

    #[test]
    fn a_soft_shadow_darkens_around_a_shape_on_a_lighter_background() {
        let mut canvas = Canvas::new(300, 240, Rgba::rgb(90, 90, 90));
        canvas.soft_shadow(Rect::new(90, 80, 120, 80), 20, 30, 1.0);
        let near = red(&canvas, 150, 78, 300);
        let mid = red(&canvas, 150, 72, 300);
        let far = red(&canvas, 150, 40, 300);
        let under = red(&canvas, 150, 120, 300);
        assert!(near < 90, "the shadow is invisible beside the shape");
        assert!(
            near < mid,
            "the shadow is not darkest at the edge: {near} close, {mid} further"
        );
        assert!(
            mid <= far,
            "the shadow does not fade outwards: {mid} then {far}"
        );
        assert_eq!(
            under, 90,
            "the shape covers its own shadow instead of casting it outside"
        );
    }

    #[test]
    fn a_stroked_squircle_draws_a_ring_and_leaves_the_inside_alone() {
        let mut canvas = Canvas::new(220, 140, Rgba::rgb(0, 0, 0));
        canvas.stroke_squircle(
            Rect::new(10, 10, 200, 120),
            28,
            0.6,
            Rgba::rgb(255, 255, 255),
        );
        let left_edge = (70 * 220 + 10) as usize;
        let top_edge = (10 * 220 + 110) as usize;
        let inside = (70 * 220 + 110) as usize;
        let corner = (10 * 220 + 10) as usize;
        assert_ne!(
            canvas.pixels()[left_edge] & 0xffffff,
            0,
            "the left edge is missing"
        );
        assert_ne!(
            canvas.pixels()[top_edge] & 0xffffff,
            0,
            "the top edge is missing"
        );
        assert_eq!(
            canvas.pixels()[inside] & 0xffffff,
            0,
            "the inside was filled"
        );
        assert_eq!(
            canvas.pixels()[corner] & 0xffffff,
            0,
            "the ring ran past the corner"
        );
    }

    #[test]
    fn an_inner_highlight_is_brightest_at_the_top_and_gone_below() {
        let mut canvas = Canvas::new(160, 120, Rgba::rgb(0, 0, 0));
        canvas.inner_highlight(Rect::new(10, 10, 140, 100), 16, 0.5);
        let top = canvas.pixels()[11 * 160 + 80] & 0xff;
        let lower = canvas.pixels()[40 * 160 + 80] & 0xff;
        assert!(top > 0, "the highlight is missing");
        assert_eq!(lower, 0, "the highlight leaked into the middle");
    }
}

fn corner_inset(radius: i32, dist_from_center: i32) -> i32 {
    let r = radius as f32;
    let d = dist_from_center as f32;
    let inner = (r * r - d * d).max(0.0).sqrt();
    (r - inner).ceil() as i32
}
