#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub response: f32,
    pub damping: f32,
}

impl SpringConfig {
    pub const MOVE: Self = Self {
        response: 0.4,
        damping: 1.0,
    };
    pub const DRAWER: Self = Self {
        response: 0.3,
        damping: 0.8,
    };

    pub fn new(response: f32, damping: f32) -> Self {
        Self {
            response: response.max(0.05),
            damping: damping.max(0.05),
        }
    }

    pub fn stiffness(self) -> f32 {
        let angular = std::f32::consts::TAU / self.response;
        angular * angular
    }

    pub fn damping_coefficient(self) -> f32 {
        2.0 * self.damping * (self.stiffness().sqrt())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
}

impl SpringState {
    pub fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    pub fn step(&mut self, target: f32, config: SpringConfig, dt: f32) -> bool {
        let dt = dt.clamp(0.0005, 1.0 / 30.0);
        let stiffness = config.stiffness();
        let damping = config.damping_coefficient();
        let displacement = self.value - target;
        let acceleration = -stiffness * displacement - damping * self.velocity;
        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
        let band = 0.001 * target.abs().max(1.0);
        let settled = displacement.abs() < band && self.velocity.abs() < band;
        if settled {
            self.value = target;
            self.velocity = 0.0;
        }
        settled
    }

    pub fn retarget(&mut self, target: f32) {
        self.value = target;
        self.velocity = 0.0;
    }

    pub fn carried(target: f32, velocity: f32) -> Self {
        Self {
            value: target,
            velocity,
        }
    }
}

pub fn project(velocity: f32, deceleration: f32) -> f32 {
    let rate = deceleration.clamp(0.9, 0.9999);
    (velocity / 1000.0) * rate / (1.0 - rate)
}

pub fn projected_target(position: f32, velocity: f32, stops: &[f32], deceleration: f32) -> f32 {
    if stops.is_empty() {
        return position;
    }
    let landing = position + project(velocity, deceleration);
    let mut best = stops[0];
    for stop in stops {
        if (stop - landing).abs() < (best - landing).abs() {
            best = *stop;
        }
    }
    best
}

pub fn rubberband(overshoot: f32, dimension: f32, constant: f32) -> f32 {
    if dimension <= 0.0 {
        return 0.0;
    }
    (overshoot * dimension * constant) / (dimension + constant * overshoot.abs())
}

pub fn relative_velocity(velocity: f32, target: f32, current: f32) -> f32 {
    let distance = target - current;
    if distance.abs() < 1e-6 {
        0.0
    } else {
        velocity / distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(config: SpringConfig, target: f32, dt: f32) -> (f32, usize, f32) {
        let mut state = SpringState::at(0.0);
        let mut frames = 0;
        let mut peak = 0.0f32;
        while !state.step(target, config, dt) && frames < 10_000 {
            frames += 1;
            peak = peak.max(state.value);
        }
        (state.value, frames, peak)
    }

    #[test]
    fn critically_damped_spring_does_not_overshoot() {
        let (value, _frames, peak) = settle(SpringConfig::MOVE, 100.0, 1.0 / 120.0);
        assert!((value - 100.0).abs() < 0.01);
        assert!(peak <= 100.5, "peak {peak} should stay near the target");
    }

    #[test]
    fn underdamped_spring_overshoots() {
        let (_value, _frames, peak) = settle(SpringConfig::DRAWER, 100.0, 1.0 / 120.0);
        assert!(peak > 100.0, "peak {peak} should pass the target");
    }

    #[test]
    fn spring_settles_inside_a_second() {
        let (_value, frames, _peak) = settle(SpringConfig::MOVE, 100.0, 1.0 / 120.0);
        assert!(frames < 120, "took {frames} frames at 120 Hz");
    }

    #[test]
    fn retarget_keeps_velocity() {
        let mut state = SpringState::at(0.0);
        state.velocity = 250.0;
        state.retarget(10.0);
        assert_eq!(state.value, 10.0);
        assert_eq!(state.velocity, 0.0);
        let carried = SpringState::carried(10.0, 250.0);
        assert_eq!(carried.velocity, 250.0);
    }

    #[test]
    fn projection_grows_with_velocity() {
        let slow = project(200.0, 0.998);
        let fast = project(1200.0, 0.998);
        assert!(fast > slow);
        assert!((slow - 99.8).abs() < 1.0);
    }

    #[test]
    fn projection_chooses_the_nearest_stop() {
        let stops = [0.0, 120.0, 240.0, 360.0];
        assert_eq!(projected_target(0.0, 300.0, &stops, 0.998), 120.0);
        assert_eq!(projected_target(0.0, 10.0, &stops, 0.998), 0.0);
        assert_eq!(projected_target(0.0, 1200.0, &stops, 0.998), 360.0);
    }

    #[test]
    fn rubberband_resists_more_the_further_it_goes() {
        let near = rubberband(10.0, 400.0, 0.55);
        let far = rubberband(200.0, 400.0, 0.55);
        assert!(near < 10.0);
        assert!(far < 200.0);
        assert!(near / 10.0 > far / 200.0);
    }

    #[test]
    fn rubberband_is_symmetric() {
        assert!((rubberband(50.0, 300.0, 0.55) + rubberband(-50.0, 300.0, 0.55)).abs() < 0.001);
    }

    #[test]
    fn relative_velocity_normalises_by_distance() {
        assert!((relative_velocity(100.0, 150.0, 50.0) - 1.0).abs() < 1e-6);
        assert_eq!(relative_velocity(100.0, 50.0, 50.0), 0.0);
    }

    #[test]
    fn draw_spring_starts_at_its_config() {
        assert_eq!(SpringConfig::DRAWER.response, 0.3);
        assert_eq!(SpringConfig::MOVE.damping, 1.0);
    }
}
