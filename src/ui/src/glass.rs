use crate::canvas::{Canvas, Rect};
use crate::material::GlassRecipe;
use crate::squircle::Squircle;
use crate::theme::Rgba;

const REFRACTION_DEPTH_PX: f32 = 14.0;
const SPECULAR_WIDTH_PX: f32 = 3.0;
const GRAIN_AMPLITUDE: f32 = 2.4;
const GRAIN_DARKEN: f32 = 1.4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassParams {
    pub tint: [f32; 3],
    pub tint_alpha: f32,
    pub blur_radius: f32,
    pub refraction: f32,
    pub specular: f32,
    pub inner_shadow: f32,
    pub grain: f32,
    pub light_dx: f32,
    pub light_dy: f32,
}

impl GlassParams {
    pub fn from_recipe(recipe: &GlassRecipe, dark: bool) -> Self {
        Self {
            tint: [
                recipe.tint.r as f32 / 255.0,
                recipe.tint.g as f32 / 255.0,
                recipe.tint.b as f32 / 255.0,
            ],
            tint_alpha: recipe.tint_alpha as f32 / 255.0,
            blur_radius: recipe.blur_radius,
            refraction: if dark { 1.0 } else { 0.72 },
            specular: (recipe.specular_alpha as f32 / 255.0) * 1.5,
            inner_shadow: recipe.inner_shadow as f32 / 255.0 * 0.85,
            grain: if dark { 1.0 } else { 0.6 },
            light_dx: -std::f32::consts::FRAC_1_SQRT_2,
            light_dy: -std::f32::consts::FRAC_1_SQRT_2,
        }
    }
}

pub fn edge_proximity(rect: Rect, px: f32, py: f32, depth: f32) -> f32 {
    let left = px - rect.x as f32 + 0.5;
    let right = rect.x as f32 + rect.w as f32 - 0.5 - px;
    let top = py - rect.y as f32 + 0.5;
    let bottom = rect.y as f32 + rect.h as f32 - 0.5 - py;
    let nearest = left.min(right).min(top).min(bottom);
    if nearest >= depth {
        0.0
    } else {
        let t = (nearest / depth).clamp(0.0, 1.0);
        (1.0 - t) * (1.0 - t)
    }
}

pub fn refraction_offset(rect: Rect, px: f32, py: f32, strength: f32) -> (f32, f32) {
    let near = edge_proximity(rect, px, py, REFRACTION_DEPTH_PX);
    if near <= 0.0 {
        return (0.0, 0.0);
    }
    let cx = rect.x as f32 + rect.w as f32 * 0.5;
    let cy = rect.y as f32 + rect.h as f32 * 0.5;
    let dx = px + 0.5 - cx;
    let dy = py + 0.5 - cy;
    let len = (dx * dx + dy * dy).sqrt().max(0.0001);
    let push = near * near * strength * 6.0;
    (dx / len * push, dy / len * push)
}

pub fn specular_at(
    rect: Rect,
    px: f32,
    py: f32,
    params: &GlassParams,
    pointer: Option<(f32, f32)>,
) -> f32 {
    let near = edge_proximity(rect, px, py, SPECULAR_WIDTH_PX * 3.0);
    if near <= 0.0 {
        return 0.0;
    }
    let lit = light_facing(rect, px, py, params);
    let mut amount = near * lit * params.specular;
    if let Some((mx, my)) = pointer {
        let dx = px + 0.5 - mx;
        let dy = py + 0.5 - my;
        let d2 = dx * dx + dy * dy;
        let glow = (-d2 / (2.0 * 110.0 * 110.0)).exp();
        amount += near * glow * params.specular * 0.9;
    }
    amount.clamp(0.0, 1.0)
}

fn light_facing(rect: Rect, px: f32, py: f32, params: &GlassParams) -> f32 {
    let cx = rect.x as f32 + rect.w as f32 * 0.5;
    let cy = rect.y as f32 + rect.h as f32 * 0.5;
    let mut dx = px + 0.5 - cx;
    let mut dy = py + 0.5 - cy;
    let len = (dx * dx + dy * dy).sqrt().max(0.0001);
    dx /= len;
    dy /= len;
    let cos = dx * params.light_dx + dy * params.light_dy;
    (cos * 0.5 + 0.5).powf(2.2)
}

pub fn inner_shadow_at(rect: Rect, px: f32, py: f32, params: &GlassParams) -> f32 {
    let near = edge_proximity(rect, px, py, 8.0);
    if near <= 0.0 {
        return 0.0;
    }
    let lit = light_facing(rect, px, py, params);
    near * (1.0 - lit) * params.inner_shadow
}

pub fn grain_at(x: u32, y: u32, params: &GlassParams) -> f32 {
    let h = hash2(x, y);
    let centred = (h as f32 / 255.0) * 2.0 - 1.0;
    centred * GRAIN_AMPLITUDE * params.grain
}

fn hash2(x: u32, y: u32) -> u32 {
    let mut v = x.wrapping_mul(0x9E37_79B9) ^ y.wrapping_mul(0x85EB_CA6B);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2545_F491);
    v ^= v >> 13;
    (v >> 8) & 0xff
}

struct Blurred {
    width: usize,
    height: usize,
    channels: Vec<[f32; 3]>,
}

fn blur_source(src: &[u32], width: usize, height: usize, radius: i32) -> Blurred {
    let r = radius.max(1) as usize;
    let stride = width + 1;
    let mut sums = vec![[0.0_f32; 3]; stride * (height + 1)];
    for y in 0..height {
        let mut row = [0.0_f32; 3];
        for x in 0..width {
            let p = src[y * width + x];
            row[0] += ((p >> 16) & 0xff) as f32;
            row[1] += ((p >> 8) & 0xff) as f32;
            row[2] += (p & 0xff) as f32;
            let above = sums[y * stride + x + 1];
            sums[(y + 1) * stride + x + 1] =
                [above[0] + row[0], above[1] + row[1], above[2] + row[2]];
        }
    }
    let area = |x0: usize, y0: usize, x1: usize, y1: usize| -> [f32; 3] {
        let a = sums[y1 * stride + x1];
        let b = sums[y0 * stride + x1];
        let c = sums[y1 * stride + x0];
        let d = sums[y0 * stride + x0];
        [
            a[0] - b[0] - c[0] + d[0],
            a[1] - b[1] - c[1] + d[1],
            a[2] - b[2] - c[2] + d[2],
        ]
    };
    let mut channels = vec![[0.0_f32; 3]; width * height];
    for y in 0..height {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(height);
        for x in 0..width {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(width);
            let total = area(x0, y0, x1, y1);
            let count = ((x1 - x0) * (y1 - y0)) as f32;
            channels[y * width + x] = [total[0] / count, total[1] / count, total[2] / count];
        }
    }
    Blurred {
        width,
        height,
        channels,
    }
}

impl Blurred {
    fn sample(&self, x: i32, y: i32) -> [f32; 3] {
        let sx = x.clamp(0, self.width as i32 - 1) as usize;
        let sy = y.clamp(0, self.height as i32 - 1) as usize;
        self.channels[sy * self.width + sx]
    }
}

fn shade_pixel(
    base: [f32; 3],
    near: f32,
    params: &GlassParams,
    spec: f32,
    shade: f32,
    grain: f32,
) -> Rgba {
    let tint_mix = params.tint_alpha * (0.55 + near * 0.55);
    let mut out = [
        base[0] + (params.tint[0] * 255.0 - base[0]) * tint_mix,
        base[1] + (params.tint[1] * 255.0 - base[1]) * tint_mix,
        base[2] + (params.tint[2] * 255.0 - base[2]) * tint_mix,
    ];
    for channel in out.iter_mut() {
        *channel += (255.0 - *channel) * spec;
        *channel *= 1.0 - shade;
    }
    for (index, channel) in out.iter_mut().enumerate() {
        let bias = if index == 2 { GRAIN_DARKEN } else { 1.0 };
        *channel = (*channel + grain * bias).clamp(0.0, 255.0);
    }
    Rgba::new(out[0] as u8, out[1] as u8, out[2] as u8, 255)
}

pub fn tint_surface(
    canvas: &mut Canvas,
    rect: Rect,
    radius: i32,
    params: &GlassParams,
    pointer: Option<(f32, f32)>,
) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let shape = Squircle::new(rect.w as f32, rect.h as f32, radius as f32, 0.6);
    let half_w = rect.w as f32 * 0.5;
    let width = canvas.width() as i32;
    let height = canvas.height() as i32;
    let y0 = (rect.y - 1).max(0);
    let y1 = (rect.y + rect.h + 1).min(height);
    for py in y0..y1 {
        let local_y = (py - rect.y) as f32 + 0.5;
        let half = shape.half_width_at(local_y);
        let left = rect.x as f32 + (half_w - half);
        let right = rect.x as f32 + (half_w + half);
        let x0 = (left.floor() as i32).max(0);
        let x1 = (right.ceil() as i32).min(width);
        for px in x0..x1 {
            let coverage = (right - px as f32).min(1.0).min(px as f32 + 1.0 - left);
            if coverage <= 0.002 {
                continue;
            }
            let near = edge_proximity(rect, px as f32, py as f32, REFRACTION_DEPTH_PX);
            let spec = specular_at(rect, px as f32, py as f32, params, pointer);
            let shade = inner_shadow_at(rect, px as f32, py as f32, params);
            let grain = grain_at(px as u32, py as u32, params);
            let idx = py as usize * canvas.width() as usize + px as usize;
            let p = canvas.pixels()[idx];
            let base = [
                ((p >> 16) & 0xff) as f32,
                ((p >> 8) & 0xff) as f32,
                (p & 0xff) as f32,
            ];
            let color = shade_pixel(base, near, params, spec, shade, grain);
            canvas.blend_pixel(px, py, color, coverage);
        }
    }
}

pub fn paint_glass(
    canvas: &mut Canvas,
    rect: Rect,
    radius: i32,
    params: &GlassParams,
    pointer: Option<(f32, f32)>,
) {
    paint_glass_with_source(canvas, rect, radius, params, pointer, None);
}

pub fn paint_glass_with_source(
    canvas: &mut Canvas,
    rect: Rect,
    radius: i32,
    params: &GlassParams,
    pointer: Option<(f32, f32)>,
    source: Option<&[u32]>,
) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let width = canvas.width() as usize;
    let height = canvas.height() as usize;
    let margin = 8;
    let region = Rect::new(
        (rect.x - margin).max(0),
        (rect.y - margin).max(0),
        (rect.w + margin * 2).min(width as i32 - (rect.x - margin).max(0)),
        (rect.h + margin * 2).min(height as i32 - (rect.y - margin).max(0)),
    );
    let region_w = region.w as usize;
    let region_h = region.h as usize;
    let patch = {
        let src: &[u32] = match source {
            Some(buffer) if buffer.len() == width * height => buffer,
            _ => canvas.pixels(),
        };
        let mut patch = vec![0_u32; region_w * region_h];
        for row in 0..region_h {
            let src_start = (region.y as usize + row) * width + region.x as usize;
            patch[row * region_w..(row + 1) * region_w]
                .copy_from_slice(&src[src_start..src_start + region_w]);
        }
        patch
    };

    let shape = Squircle::new(rect.w as f32, rect.h as f32, radius as f32, 0.6);
    let half_w = rect.w as f32 * 0.5;
    let blur_radius = ((params.blur_radius * 0.11).round() as i32).clamp(1, 6);
    let blurred = if params.blur_radius > 0.0 {
        Some(blur_source(&patch, region_w, region_h, blur_radius))
    } else {
        None
    };
    let y0 = (rect.y - 1).max(0);
    let y1 = (rect.y + rect.h + 1).min(height as i32);
    for py in y0..y1 {
        let local_y = (py - rect.y) as f32 + 0.5;
        let half = shape.half_width_at(local_y);
        let left = rect.x as f32 + (half_w - half);
        let right = rect.x as f32 + (half_w + half);
        let x0 = (left.floor() as i32).max(0);
        let x1 = (right.ceil() as i32).min(width as i32);
        for px in x0..x1 {
            let coverage = (right - px as f32).min(1.0).min(px as f32 + 1.0 - left);
            if coverage <= 0.002 {
                continue;
            }
            let (ox, oy) = refraction_offset(rect, px as f32, py as f32, params.refraction);
            let sx = (px as f32 + ox).round() as i32 - region.x;
            let sy = (py as f32 + oy).round() as i32 - region.y;
            let base = match &blurred {
                Some(map) => map.sample(sx, sy),
                None => {
                    let p = patch[sy.clamp(0, region_h as i32 - 1) as usize * region_w
                        + sx.clamp(0, region_w as i32 - 1) as usize];
                    [
                        ((p >> 16) & 0xff) as f32,
                        ((p >> 8) & 0xff) as f32,
                        (p & 0xff) as f32,
                    ]
                }
            };
            let near = edge_proximity(rect, px as f32, py as f32, REFRACTION_DEPTH_PX);
            let spec = specular_at(rect, px as f32, py as f32, params, pointer);
            let shade = inner_shadow_at(rect, px as f32, py as f32, params);
            let grain = grain_at(px as u32, py as u32, params);
            let color = shade_pixel(base, near, params, spec, shade, grain);
            canvas.blend_pixel(px, py, color, coverage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient_canvas(w: u32, h: u32) -> Canvas {
        let mut canvas = Canvas::new(w, h, Rgba::rgb(0, 0, 0));
        for y in 0..h {
            for x in 0..w {
                let r = (x * 255 / w.max(1)) as u8;
                let g = (y * 255 / h.max(1)) as u8;
                canvas.blend_pixel(x as i32, y as i32, Rgba::rgb(r, g, 120), 1.0);
            }
        }
        canvas
    }

    fn channel(canvas: &Canvas, x: u32, y: u32, shift: u32) -> i32 {
        let p = canvas.pixels()[y as usize * canvas.width() as usize + x as usize];
        ((p >> shift) & 0xff) as i32
    }

    #[test]
    fn a_glass_panel_softens_the_detail_behind_it() {
        let mut canvas = Canvas::new(64, 64, Rgba::rgb(0, 0, 0));
        for y in 0..64 {
            for x in 0..64 {
                let on = (x + y) % 2 == 0;
                let shade = if on { 240 } else { 10 };
                canvas.blend_pixel(x, y, Rgba::rgb(shade, shade, shade), 1.0);
            }
        }
        let before = channel(&canvas, 32, 32, 16);
        let params = GlassParams::from_recipe(
            &crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Panel, true),
            true,
        );
        let source = canvas.pixels().to_vec();
        paint_glass_with_source(
            &mut canvas,
            Rect::new(8, 8, 48, 48),
            14,
            &params,
            None,
            Some(&source),
        );
        let after = channel(&canvas, 32, 32, 16);
        assert!(
            (after - before).abs() > 20,
            "the checkerboard should be blurred behind the glass, {before} then {after}"
        );
        assert!(
            (20..=235).contains(&after),
            "a blurred checkerboard lands in the middle, not at either extreme: {after}"
        );
    }

    #[test]
    fn one_light_from_the_top_left_lights_the_top_rim_not_the_bottom() {
        let mut canvas = gradient_canvas(120, 80);
        let params = GlassParams::from_recipe(
            &crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Floating, true),
            true,
        );
        let source = canvas.pixels().to_vec();
        paint_glass_with_source(
            &mut canvas,
            Rect::new(10, 10, 100, 60),
            16,
            &params,
            None,
            Some(&source),
        );
        let top_rim = channel(&canvas, 60, 11, 16);
        let bottom_rim = channel(&canvas, 60, 68, 16);
        assert!(
            top_rim > bottom_rim,
            "the top rim should be lit and the bottom should not: {top_rim} against {bottom_rim}"
        );
    }

    #[test]
    fn the_glass_does_not_paint_outside_its_shape() {
        let mut canvas = Canvas::new(80, 80, Rgba::rgb(0, 0, 0));
        let params = GlassParams::from_recipe(
            &crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Card, true),
            true,
        );
        let source = canvas.pixels().to_vec();
        paint_glass_with_source(
            &mut canvas,
            Rect::new(20, 20, 40, 40),
            12,
            &params,
            None,
            Some(&source),
        );
        assert_eq!(channel(&canvas, 2, 2, 16), 0);
        assert_eq!(channel(&canvas, 78, 78, 16), 0);
        assert_eq!(channel(&canvas, 20, 20, 16), 0);
        assert!(
            channel(&canvas, 40, 40, 16) > 0,
            "the panel itself is blank"
        );
    }

    #[test]
    fn a_pointer_brightens_the_edge_it_sits_near() {
        let mut plain = gradient_canvas(120, 80);
        let mut hovered = gradient_canvas(120, 80);
        let params = GlassParams::from_recipe(
            &crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Floating, true),
            true,
        );
        let source = plain.pixels().to_vec();
        paint_glass_with_source(
            &mut plain,
            Rect::new(10, 10, 100, 60),
            16,
            &params,
            None,
            Some(&source),
        );
        paint_glass_with_source(
            &mut hovered,
            Rect::new(10, 10, 100, 60),
            16,
            &params,
            Some((70.0, 68.0)),
            Some(&source),
        );
        let without = channel(&plain, 60, 68, 8);
        let with = channel(&hovered, 60, 68, 8);
        assert!(
            with >= without,
            "the pointer did not lift the edge it was near: {with} against {without}"
        );
        assert!(with > without, "the pointer made no difference at all");
    }

    #[test]
    fn grain_moves_from_pixel_to_pixel_but_stays_small() {
        let params = GlassParams::from_recipe(
            &crate::material::GlassRecipe::for_layer_on(crate::material::Layer::Panel, true),
            true,
        );
        let samples: Vec<f32> = (0..64).map(|x| grain_at(x, 7, &params)).collect();
        let spread = samples.iter().cloned().fold(f32::MIN, f32::max)
            - samples.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 1.0, "the grain is flat");
        assert!(
            samples.iter().all(|v| v.abs() <= GRAIN_AMPLITUDE + 0.01),
            "the grain is louder than it should be"
        );
    }

    #[test]
    fn the_refraction_pushes_towards_the_middle_only_near_the_edge() {
        let rect = Rect::new(10, 10, 100, 60);
        let (mx, my) = refraction_offset(rect, 60.0, 40.0, 1.0);
        assert!(mx.abs() < 0.01 && my.abs() < 0.01);
        let (ex, ey) = refraction_offset(rect, 12.0, 40.0, 1.0);
        assert!(ex < 0.0, "the left edge should pull its sample outwards");
        assert!(ey.abs() < 6.0, "the vertical shift should stay small");
    }
}
