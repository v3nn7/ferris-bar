//! Frame-rate-independent micro-animation helpers (zero external crates, pure math).
//!
//! All functions operate on `f32` with zero heap allocations and guard against
//! non-finite or negative `dt` values so animations remain stable across frame
//! drops, hitches, and platform clock quirks.

/// Frame-rate-independent exponential smoothing toward `target`.
///
/// Uses `1.0 - exp(-speed * dt)` so convergence rate is independent of frame rate.
/// Non-finite or non-positive `dt` / `speed` leaves `cur` unchanged.
#[inline]
pub fn exp_lerp(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    if !cur.is_finite() || !target.is_finite() {
        return if target.is_finite() { target } else { cur };
    }
    if !speed.is_finite() || !dt.is_finite() || speed <= 0.0 || dt <= 0.0 {
        return cur;
    }
    let alpha = 1.0 - (-speed * dt).exp();
    if alpha >= 1.0 {
        target
    } else {
        cur + (target - cur) * alpha
    }
}

/// Linearly clamp `t` into `[0.0, 1.0]`, treating `NaN` as `0.0`.
#[inline]
pub fn clamp01(t: f32) -> f32 {
    if t.is_nan() {
        0.0
    } else if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t
    }
}

/// Cubic ease-out curve on `[0.0, 1.0]` (input is clamped).
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = clamp01(t);
    let inv = 1.0 - x;
    1.0 - inv * inv * inv
}

/// Quadratic ease-in-out curve on `[0.0, 1.0]` (input is clamped).
#[inline]
pub fn ease_in_out_quad(t: f32) -> f32 {
    let x = clamp01(t);
    if x < 0.5 {
        2.0 * x * x
    } else {
        let inv = -2.0 * x + 2.0;
        1.0 - (inv * inv) * 0.5
    }
}

/// Exponentially smoothed scalar value with snapping once settled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimValue {
    pub current: f32,
    pub target: f32,
    pub speed: f32,
    pub epsilon: f32,
}

impl AnimValue {
    /// Creates an already-settled `AnimValue` at `initial`.
    #[inline]
    pub const fn new(initial: f32, speed: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            speed,
            epsilon: 1e-4,
        }
    }

    /// Sets a custom settling threshold (ignored if negative or non-finite).
    #[inline]
    pub fn with_epsilon(mut self, epsilon: f32) -> Self {
        if epsilon.is_finite() && epsilon >= 0.0 {
            self.epsilon = epsilon;
        }
        self
    }

    /// Updates the desired target without changing `current`.
    #[inline]
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// Immediately jumps both `current` and `target` to `value`.
    #[inline]
    pub fn snap(&mut self, value: f32) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    /// Advances the animation by `dt` seconds and returns the updated `current` value.
    #[inline]
    pub fn step(&mut self, dt: f32) -> f32 {
        let next = exp_lerp(self.current, self.target, self.speed, dt);
        if (next - self.target).abs() <= self.epsilon {
            self.current = self.target;
        } else {
            self.current = next;
        }
        self.current
    }

    /// Returns `true` when `current` is within `epsilon` of `target`.
    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.current - self.target).abs() <= self.epsilon
    }
}

/// Critically- or under-/over-damped 1D harmonic spring using semi-implicit Euler
/// with substepping for stability on large frame deltas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring1D {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub epsilon: f32,
}

impl Spring1D {
    /// Default max substep size in seconds for numerical stability.
    const MAX_SUBSTEP: f32 = 1.0 / 240.0;
    /// Cap on total simulated step time per call to prevent hitch explosions.
    const MAX_DT: f32 = 0.25;
    /// Velocity threshold multiplier relative to `epsilon`.
    const VEL_EPS_FACTOR: f32 = 10.0;

    /// Creates a spring resting at `initial` with the given `stiffness` and `damping`.
    #[inline]
    pub const fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
            epsilon: 1e-4,
        }
    }

    /// Creates a critically damped spring (`damping = 2 * sqrt(stiffness)`).
    #[inline]
    pub fn critically_damped(initial: f32, stiffness: f32) -> Self {
        let k = if stiffness.is_finite() && stiffness > 0.0 {
            stiffness
        } else {
            1.0
        };
        Self::new(initial, k, 2.0 * k.sqrt())
    }

    /// Sets a custom settling threshold (ignored if negative or non-finite).
    #[inline]
    pub fn with_epsilon(mut self, epsilon: f32) -> Self {
        if epsilon.is_finite() && epsilon >= 0.0 {
            self.epsilon = epsilon;
        }
        self
    }

    /// Updates the spring's target value without altering velocity.
    #[inline]
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// Immediately jumps to `value` with zero velocity.
    #[inline]
    pub fn snap(&mut self, value: f32) {
        if value.is_finite() {
            self.value = value;
            self.target = value;
            self.velocity = 0.0;
        }
    }

    /// Advances the spring by `dt` seconds and returns the updated `value`.
    pub fn step(&mut self, dt: f32) -> f32 {
        if !dt.is_finite() || dt <= 0.0 || !self.stiffness.is_finite() || !self.damping.is_finite()
        {
            return self.value;
        }
        let clamped_dt = dt.min(Self::MAX_DT);
        let steps = ((clamped_dt / Self::MAX_SUBSTEP).ceil() as u32).max(1);
        let h = clamped_dt / (steps as f32);

        for _ in 0..steps {
            let displacement = self.value - self.target;
            let accel = -self.stiffness * displacement - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.value
    }

    /// Returns `true` when both position and velocity are within settling thresholds.
    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() <= self.epsilon
            && self.velocity.abs() <= self.epsilon * Self::VEL_EPS_FACTOR
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_lerp_frame_rate_independent() {
        let speed = 10.0;
        let target = 1.0;

        // One 60ms step vs six 10ms steps should match closely.
        let single = exp_lerp(0.0, target, speed, 0.06);
        let mut stepped = 0.0;
        for _ in 0..6 {
            stepped = exp_lerp(stepped, target, speed, 0.01);
        }
        assert!(
            (single - stepped).abs() < 1e-5,
            "single={single}, stepped={stepped}"
        );
    }

    #[test]
    fn exp_lerp_guards_invalid_inputs() {
        assert_eq!(exp_lerp(2.0, 5.0, 10.0, 0.0), 2.0);
        assert_eq!(exp_lerp(2.0, 5.0, 10.0, -0.1), 2.0);
        assert_eq!(exp_lerp(2.0, 5.0, 0.0, 0.1), 2.0);
        assert_eq!(exp_lerp(2.0, 5.0, f32::NAN, 0.1), 2.0);
        assert_eq!(exp_lerp(2.0, 5.0, 10.0, f32::NAN), 2.0);
        assert_eq!(exp_lerp(2.0, 5.0, 10.0, f32::INFINITY), 2.0);
        assert_eq!(exp_lerp(f32::NAN, 5.0, 10.0, 0.1), 5.0);
        assert_eq!(exp_lerp(0.0, 1.0, 1000.0, 1.0), 1.0);
    }

    #[test]
    fn ease_out_cubic_bounds_and_monotonic() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
        assert_eq!(ease_out_cubic(f32::NAN), 0.0);
        // Fast start: at t = 0.5, progress is 0.875.
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-6);

        let mut prev = 0.0;
        for i in 1..=20 {
            let v = ease_out_cubic(i as f32 / 20.0);
            assert!(v >= prev);
            prev = v;
        }
    }

    #[test]
    fn ease_in_out_quad_symmetry_and_bounds() {
        assert_eq!(ease_in_out_quad(-0.5), 0.0);
        assert_eq!(ease_in_out_quad(0.0), 0.0);
        assert!((ease_in_out_quad(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(ease_in_out_quad(1.0), 1.0);
        assert_eq!(ease_in_out_quad(1.5), 1.0);
        assert_eq!(ease_in_out_quad(f32::NAN), 0.0);

        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let sum = ease_in_out_quad(t) + ease_in_out_quad(1.0 - t);
            assert!((sum - 1.0).abs() < 1e-6, "t={t}, sum={sum}");
        }
    }

    #[test]
    fn anim_value_converges_and_snaps() {
        let mut anim = AnimValue::new(0.0, 12.0).with_epsilon(1e-3);
        assert!(anim.is_settled());

        anim.set_target(100.0);
        assert!(!anim.is_settled());

        for _ in 0..120 {
            anim.step(1.0 / 60.0);
        }
        assert!(anim.is_settled());
        assert_eq!(anim.current, 100.0);

        anim.snap(42.0);
        assert_eq!(anim.current, 42.0);
        assert_eq!(anim.target, 42.0);
        assert!(anim.is_settled());
    }

    #[test]
    fn anim_value_frame_rate_independence() {
        let mut a60 = AnimValue::new(0.0, 8.0);
        let mut a120 = AnimValue::new(0.0, 8.0);
        a60.set_target(1.0);
        a120.set_target(1.0);

        for _ in 0..30 {
            a60.step(1.0 / 60.0);
        }
        for _ in 0..60 {
            a120.step(1.0 / 120.0);
        }
        assert!((a60.current - a120.current).abs() < 1e-5);
    }

    #[test]
    fn spring_critically_damped_settles_without_overshoot() {
        let mut spring = Spring1D::critically_damped(0.0, 180.0).with_epsilon(1e-3);
        assert!(spring.is_settled());

        spring.set_target(10.0);
        assert!(!spring.is_settled());

        let mut max_val = 0.0_f32;
        for _ in 0..180 {
            let v = spring.step(1.0 / 60.0);
            if v > max_val {
                max_val = v;
            }
        }
        assert!(max_val <= 10.01, "unexpected overshoot: {max_val}");
        assert!(spring.is_settled());
        assert_eq!(spring.value, 10.0);
        assert_eq!(spring.velocity, 0.0);
    }

    #[test]
    fn spring_underdamped_overshoots_then_settles() {
        let mut spring = Spring1D::new(0.0, 200.0, 6.0).with_epsilon(1e-2);
        spring.set_target(1.0);

        let mut max_val = 0.0_f32;
        for _ in 0..300 {
            let v = spring.step(1.0 / 60.0);
            if v > max_val {
                max_val = v;
            }
        }
        assert!(max_val > 1.05, "expected overshoot, got {max_val}");
        assert!(spring.is_settled());
        assert_eq!(spring.value, 1.0);
    }

    #[test]
    fn spring_handles_large_and_invalid_dt() {
        let mut spring = Spring1D::critically_damped(0.0, 200.0);
        spring.set_target(5.0);

        assert_eq!(spring.step(0.0), 0.0);
        assert_eq!(spring.step(-1.0), 0.0);
        assert_eq!(spring.step(f32::NAN), 0.0);

        // Large hitch should remain finite and make progress toward target.
        let v = spring.step(2.0);
        assert!(v.is_finite());
        assert!(v > 0.0 && v <= 5.01);

        spring.snap(3.0);
        assert_eq!(spring.value, 3.0);
        assert_eq!(spring.target, 3.0);
        assert_eq!(spring.velocity, 0.0);
        assert!(spring.is_settled());
    }
}
