#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Squircle {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub smoothing: f32,
}

impl Squircle {
    pub fn new(width: f32, height: f32, radius: f32, smoothing: f32) -> Self {
        let limit = width.min(height) / 2.0;
        Self {
            width: width.max(1.0),
            height: height.max(1.0),
            radius: radius.clamp(0.0, limit.max(0.0)),
            smoothing: smoothing.clamp(0.0, 1.0),
        }
    }

    pub fn exponent(&self) -> f32 {
        2.0 + 3.0 * self.smoothing
    }

    pub fn from_radius(radius: f32) -> f32 {
        (radius / 14.0).clamp(0.0, 1.0)
    }

    pub fn half_width_at(&self, local_y: f32) -> f32 {
        let half_h = self.height / 2.0;
        let inner_h = half_h - self.radius;
        let qy = (local_y - half_h).abs() - inner_h;
        if qy <= 0.0 {
            return self.width / 2.0;
        }
        let exponent = self.exponent();
        let reach = (self.radius.powf(exponent) - qy.powf(exponent)).max(0.0);
        self.width / 2.0 - self.radius + reach.powf(1.0 / exponent)
    }

    pub fn sample(&self, steps_per_corner: usize) -> Vec<(f32, f32)> {
        let steps = steps_per_corner.clamp(4, 256);
        let radius = self.radius;
        if radius <= 0.01 {
            return vec![
                (0.0, 0.0),
                (self.width, 0.0),
                (self.width, self.height),
                (0.0, self.height),
            ];
        }
        let (w, h) = (self.width, self.height);
        let corners = [
            (w - radius, radius, -std::f32::consts::FRAC_PI_2),
            (w - radius, h - radius, 0.0),
            (radius, h - radius, std::f32::consts::FRAC_PI_2),
            (radius, radius, std::f32::consts::PI),
        ];
        let exponent = self.exponent();
        let mut points = Vec::with_capacity(steps * 4 + 2);
        for (cx, cy, start) in corners {
            for step in 0..=steps {
                let angle = start + std::f32::consts::FRAC_PI_2 * (step as f32 / steps as f32);
                let (sin, cos) = angle.sin_cos();
                let unit_x = cos.abs().powf(2.0 / exponent);
                let unit_y = sin.abs().powf(2.0 / exponent);
                let x = cx + radius * unit_x * snap_sign(cos);
                let y = cy + radius * unit_y * snap_sign(sin);
                points.push((x, y));
            }
        }
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        points
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        if px < 0.0 || py < 0.0 || px > self.width || py > self.height {
            return false;
        }
        let half_w = self.width / 2.0;
        let half_h = self.height / 2.0;
        squircle_signed_distance(
            px - half_w,
            py - half_h,
            half_w,
            half_h,
            self.radius,
            self.smoothing,
        ) <= 0.0
    }
}

fn snap_sign(value: f32) -> f32 {
    if value >= 0.0 {
        1.0
    } else {
        -1.0
    }
}

pub fn squircle_signed_distance(
    x: f32,
    y: f32,
    half_w: f32,
    half_h: f32,
    radius: f32,
    smoothing: f32,
) -> f32 {
    let exponent = 2.0 + 3.0 * smoothing.clamp(0.0, 1.0);
    let inner_w = half_w - radius;
    let inner_h = half_h - radius;
    let qx = x.abs() - inner_w;
    let qy = y.abs() - inner_h;
    let outside = (qx.max(0.0).powf(exponent) + qy.max(0.0).powf(exponent)).powf(1.0 / exponent);
    outside + qx.max(qy).min(0.0) - radius
}

pub fn squircle_path(width: f32, height: f32, radius: f32, smoothing: f32) -> String {
    let shape = Squircle::new(width, height, radius, smoothing);
    let points = shape.sample(12);
    let mut path = String::with_capacity(points.len() * 14);
    for (index, (x, y)) in points.iter().enumerate() {
        let command = if index == 0 { 'M' } else { 'L' };
        path.push(command);
        path.push_str(&format!("{x:.2} {y:.2} "));
    }
    path.push('Z');
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_raises_the_exponent() {
        assert!((Squircle::new(100.0, 100.0, 20.0, 0.0).exponent() - 2.0).abs() < 1e-6);
        assert!((Squircle::new(100.0, 100.0, 20.0, 1.0).exponent() - 5.0).abs() < 1e-6);
    }

    #[test]
    fn radius_is_clamped_to_half_the_short_side() {
        let shape = Squircle::new(80.0, 40.0, 500.0, 0.5);
        assert!((shape.radius - 20.0).abs() < 1e-6);
    }

    #[test]
    fn centre_is_inside_and_corner_outside() {
        let shape = Squircle::new(120.0, 60.0, 14.0, 0.8);
        assert!(shape.contains(60.0, 30.0));
        assert!(!shape.contains(0.4, 0.4));
        assert!(shape.contains(60.0, 0.5));
        assert!(shape.contains(0.5, 30.0));
    }

    #[test]
    fn smoothing_pushes_the_corner_outwards() {
        let circular = Squircle::new(100.0, 100.0, 30.0, 0.0);
        let smoothed = Squircle::new(100.0, 100.0, 30.0, 1.0);
        assert!(!circular.contains(6.0, 6.0));
        assert!(smoothed.contains(6.0, 6.0));
    }

    #[test]
    fn path_is_closed_and_symmetric() {
        let shape = Squircle::new(200.0, 120.0, 20.0, 0.6);
        let points = shape.sample(8);
        assert!(points.len() >= 32);
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!((first.0 - last.0).abs() < 1e-3);
        for (x, y) in &points {
            assert!(*x >= -0.01 && *x <= 200.01 && *y >= -0.01 && *y <= 120.01);
        }
    }

    #[test]
    fn half_width_shrinks_towards_the_corner() {
        let shape = Squircle::new(200.0, 100.0, 20.0, 0.6);
        assert!((shape.half_width_at(50.0) - 100.0).abs() < 1e-3);
        let near_top = shape.half_width_at(2.0);
        assert!(near_top < 100.0 && near_top > 80.0);
        assert!(shape.half_width_at(0.0) >= 80.0);
    }

    #[test]
    fn half_width_matches_contains_on_every_row() {
        let shape = Squircle::new(160.0, 90.0, 18.0, 0.9);
        for row in 0..90 {
            let y = row as f32 + 0.5;
            let half = shape.half_width_at(y);
            assert!(shape.contains(80.0 - half + 0.5, y));
            assert!(!shape.contains(80.0 - half - 0.5, y));
        }
    }

    #[test]
    fn zero_radius_is_a_rectangle() {
        let points = Squircle::new(10.0, 10.0, 0.0, 0.5).sample(8);
        assert_eq!(points.len(), 4);
    }

    #[test]
    fn path_string_starts_with_move_and_ends_closed() {
        let path = squircle_path(50.0, 50.0, 10.0, 0.5);
        assert!(path.starts_with('M'));
        assert!(path.ends_with('Z'));
    }

    #[test]
    fn signed_distance_is_negative_inside() {
        assert!(squircle_signed_distance(0.0, 0.0, 50.0, 50.0, 14.0, 0.6) < 0.0);
        assert!(squircle_signed_distance(50.0, 50.0, 50.0, 50.0, 14.0, 0.6) > 0.0);
    }

    #[test]
    fn derived_smoothing_follows_the_radius() {
        assert!((Squircle::from_radius(14.0) - 1.0).abs() < 1e-6);
        assert!(Squircle::from_radius(6.0) < 0.5);
        assert_eq!(Squircle::from_radius(40.0), 1.0);
    }
}
