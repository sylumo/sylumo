//! Simple animation helpers with no Cargo dependencies.

use std::time::Duration;

/// Easing functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Easing {
    #[default]
    Linear,
    EaseInOut,
    /// Ease out, which slows down toward the end.
    EaseOut,
    /// Ease in, which speeds up from the start.
    EaseIn,
}

impl Easing {
    /// Maps `t` from `[0, 1]` through the curve.
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
        }
    }
}

/// Returns `duration`, or [`Duration::ZERO`] when reduced motion is requested.
///
/// Animated widgets should pass durations through this function, [`Tween::for_theme`], or [`Spring::tick_motion`]. Infinite loops such as Spinner and Skeleton stop advancing entirely when `reduce_motion` is set.
pub fn motion_duration(duration: Duration, reduce_motion: bool) -> Duration {
    if reduce_motion {
        Duration::ZERO
    } else {
        duration
    }
}

/// Linearly interpolates between two float values.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// One-shot tween from `from` to `to` over `duration`.
#[derive(Debug, Clone)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub duration: Duration,
    pub easing: Easing,
    elapsed: Duration,
    finished: bool,
    interrupted: bool,
}

impl Tween {
    pub fn new(from: f32, to: f32, duration: Duration) -> Self {
        Self {
            from,
            to,
            duration,
            easing: Easing::EaseInOut,
            elapsed: Duration::ZERO,
            finished: false,
            interrupted: false,
        }
    }

    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Creates a tween that honors [`Theme::reduce_motion`](sylumo_core::style::Theme::reduce_motion).
    /// With reduced motion the duration is zero, so the first [`tick`](Tween::tick) or [`value`](Tween::value) jumps to `to`.
    pub fn for_theme(
        from: f32,
        to: f32,
        duration: Duration,
        theme: &sylumo_core::style::Theme,
    ) -> Self {
        Self::new(from, to, motion_duration(duration, theme.reduce_motion))
    }

    /// Advances by `dt` and returns the current value.
    pub fn tick(&mut self, dt: Duration) -> f32 {
        if self.finished {
            return self.to;
        }
        self.elapsed = self.elapsed.saturating_add(dt);
        let t = if self.duration.is_zero() {
            1.0
        } else {
            self.elapsed.as_secs_f32() / self.duration.as_secs_f32()
        };
        if t >= 1.0 {
            self.finished = true;
            self.to
        } else {
            lerp(self.from, self.to, self.easing.apply(t))
        }
    }

    /// Returns the current value without advancing time.
    pub fn value(&self) -> f32 {
        if self.finished || self.duration.is_zero() {
            return self.to;
        }
        let t = self.elapsed.as_secs_f32() / self.duration.as_secs_f32();
        lerp(self.from, self.to, self.easing.apply(t.clamp(0.0, 1.0)))
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn reset(&mut self) {
        self.elapsed = Duration::ZERO;
        self.finished = false;
        self.interrupted = false;
    }

    /// Freezes the tween at its current value and marks it finished.
    /// Later [`tick`](Tween::tick) calls do nothing. A tween that already finished is unchanged.
    pub fn interrupt(&mut self) -> f32 {
        let v = self.value();
        if !self.finished {
            self.from = v;
            self.to = v;
            self.finished = true;
            self.interrupted = true;
        }
        v
    }

    /// Returns whether [`interrupt`](Tween::interrupt) stopped this tween early.
    pub fn was_interrupted(&self) -> bool {
        self.interrupted
    }

    /// Interrupts and starts again from the current value toward `to` without a jump.
    pub fn retarget(&mut self, to: f32, duration: Duration) {
        let v = self.value();
        self.from = v;
        self.to = to;
        self.duration = duration;
        self.elapsed = Duration::ZERO;
        self.finished = false;
        self.interrupted = false;
    }
}

/// Spring toward a target with nearly critical damping.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            stiffness: 180.0,
            damping: 20.0,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Jumps to the target with zero velocity and no overshoot.
    pub fn snap(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }

    /// Like [`Spring::tick`], but snaps to the target when `reduce_motion` is set. See [`Theme::reduce_motion`](sylumo_core::style::Theme::reduce_motion).
    pub fn tick_motion(&mut self, dt: f32, reduce_motion: bool) -> f32 {
        if reduce_motion {
            self.snap();
            self.value
        } else {
            self.tick(dt)
        }
    }

    /// Integrates one step of `dt` seconds.
    pub fn tick(&mut self, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.05);
        let force = (self.target - self.value) * self.stiffness - self.velocity * self.damping;
        self.velocity += force * dt;
        self.value += self.velocity * dt;
        self.value
    }

    pub fn settled(&self) -> bool {
        (self.value - self.target).abs() < 0.01 && self.velocity.abs() < 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tween_reaches_end() {
        let mut tw = Tween::new(0.0, 10.0, Duration::from_millis(100));
        let mut v = 0.0;
        for _ in 0..20 {
            v = tw.tick(Duration::from_millis(10));
        }
        assert!(tw.is_finished());
        assert!((v - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn interrupt_freezes_mid_way() {
        let mut tw = Tween::new(0.0, 10.0, Duration::from_millis(100)).easing(Easing::Linear);
        tw.tick(Duration::from_millis(40));
        let v = tw.interrupt();
        assert!((v - 4.0).abs() < 0.01, "{v}");
        assert!(tw.is_finished() && tw.was_interrupted());
        assert!((tw.tick(Duration::from_millis(500)) - v).abs() < f32::EPSILON);
        assert!((tw.value() - v).abs() < f32::EPSILON);
        let mut done = Tween::new(0.0, 1.0, Duration::from_millis(10));
        done.tick(Duration::from_millis(20));
        assert_eq!(done.interrupt(), 1.0);
        assert!(!done.was_interrupted());
    }

    #[test]
    fn retarget_continues_from_current_value() {
        let mut tw = Tween::new(0.0, 10.0, Duration::from_millis(100)).easing(Easing::Linear);
        tw.tick(Duration::from_millis(50));
        tw.retarget(0.0, Duration::from_millis(100));
        assert!(!tw.is_finished());
        assert!((tw.value() - 5.0).abs() < 0.01);
        let v = tw.tick(Duration::from_millis(50));
        assert!((v - 2.5).abs() < 0.01, "{v}");
        tw.reset();
        assert!(!tw.was_interrupted());
    }

    #[test]
    fn reduce_motion_snaps() {
        let mut theme = sylumo_core::style::Theme::util_light();
        theme.reduce_motion = true;
        let mut tw = Tween::for_theme(0.0, 5.0, Duration::from_secs(10), &theme);
        assert!((tw.tick(Duration::from_millis(1)) - 5.0).abs() < f32::EPSILON);
        assert!(tw.is_finished());
        assert_eq!(
            motion_duration(Duration::from_secs(1), true),
            Duration::ZERO
        );
        assert_eq!(
            motion_duration(Duration::from_secs(1), false),
            Duration::from_secs(1)
        );
        let mut s = Spring::new(0.0);
        s.set_target(9.0);
        assert!((s.tick_motion(0.016, true) - 9.0).abs() < f32::EPSILON);
        assert!(s.settled());
        theme.reduce_motion = false;
        let mut tw = Tween::for_theme(0.0, 5.0, Duration::from_secs(10), &theme);
        assert!(tw.tick(Duration::from_millis(1)) < 1.0);
    }

    #[test]
    fn spring_moves_toward_target() {
        let mut s = Spring::new(0.0);
        s.set_target(100.0);
        for _ in 0..120 {
            s.tick(1.0 / 60.0);
        }
        assert!((s.value - 100.0).abs() < 1.0);
    }
}
