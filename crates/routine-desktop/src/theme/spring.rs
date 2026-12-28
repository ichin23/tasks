/// Material 3 Expressive spring physics tokens.
///
/// Exact values from M3 Expressive (`ExpressiveMotionTokens`):
/// - Default spatial: damping 0.8, stiffness 380
/// - Fast spatial:    damping 0.6, stiffness 800
/// - Slow spatial:    damping 0.8, stiffness 200
/// - Default effects: damping 1.0, stiffness 1600 (no overshoot)
/// - Fast effects:    damping 1.0, stiffness 3800 (no overshoot)
/// - Slow effects:    damping 1.0, stiffness 800  (no overshoot)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    pub damping_ratio: f32,
    pub stiffness: f32,
}

#[allow(dead_code)]
impl SpringSpec {
    pub const DEFAULT_SPATIAL: Self = Self {
        damping_ratio: 0.8,
        stiffness: 380.0,
    };
    pub const FAST_SPATIAL: Self = Self {
        damping_ratio: 0.6,
        stiffness: 800.0,
    };
    pub const SLOW_SPATIAL: Self = Self {
        damping_ratio: 0.8,
        stiffness: 200.0,
    };
    pub const DEFAULT_EFFECTS: Self = Self {
        damping_ratio: 1.0,
        stiffness: 1600.0,
    };
    pub const FAST_EFFECTS: Self = Self {
        damping_ratio: 1.0,
        stiffness: 3800.0,
    };
    pub const SLOW_EFFECTS: Self = Self {
        damping_ratio: 1.0,
        stiffness: 800.0,
    };
}

#[derive(Debug, Clone, Copy)]
pub struct SpringValue {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub spec: SpringSpec,
}

impl SpringValue {
    pub fn new(initial: f32, spec: SpringSpec) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            spec,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < 0.001 && self.velocity.abs() < 0.01
    }

    /// Advances the spring by `dt_secs` using sub-stepped semi-implicit Euler
    /// for unconditional stability even at high stiffness (3800).
    pub fn step(&mut self, dt_secs: f32) -> f32 {
        let clamped_dt = dt_secs.clamp(0.0, 0.05);
        let max_substep = 0.002_f32;
        let steps = ((clamped_dt / max_substep).ceil() as u32).max(1);
        let h = clamped_dt / steps as f32;

        // c = 2 * zeta * sqrt(k) for unit mass m = 1
        let k = self.spec.stiffness;
        let c = 2.0 * self.spec.damping_ratio * k.sqrt();

        for _ in 0..steps {
            let displacement = self.value - self.target;
            let accel = -k * displacement - c * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressive_spatial_overshoots_then_settles() {
        let mut s = SpringValue::new(0.0, SpringSpec::FAST_SPATIAL);
        s.set_target(1.0);
        let mut peak = 0.0_f32;
        for _ in 0..120 {
            let v = s.step(1.0 / 60.0);
            peak = peak.max(v);
        }
        assert!(peak > 1.01, "expected spatial spring bounce, peak={peak}");
        assert!(s.is_settled());
        assert!((s.value - 1.0).abs() < 0.002);
    }

    #[test]
    fn effects_spring_never_overshoots() {
        let mut s = SpringValue::new(0.0, SpringSpec::DEFAULT_EFFECTS);
        s.set_target(1.0);
        let mut peak = 0.0_f32;
        for _ in 0..90 {
            let v = s.step(1.0 / 60.0);
            peak = peak.max(v);
        }
        assert!(
            peak <= 1.001,
            "effects spring must not overshoot, peak={peak}"
        );
        assert!(s.is_settled());
    }
}
