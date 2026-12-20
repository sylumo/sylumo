//! Touch and pointer gesture recognition: tap, long-press, and pan / fling.

use sylumo_core::geometry::Point;

/// Movement in logical pixels before a press becomes a pan.
pub const PAN_SLOP: f32 = 10.0;
/// Hold duration that counts as a long-press.
pub const LONG_PRESS_SECS: f32 = 0.40;
/// Speed below which a fling stops, in logical pixels per second.
pub const FLING_STOP: f32 = 24.0;

/// High-level gesture produced from a pointer or touch stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Tap { pos: Point },
    LongPress { pos: Point },
    PanStart { pos: Point },
    PanMove { pos: Point, delta: Point },
    PanEnd { pos: Point, velocity: Point },
    Cancel,
}

/// Tracks one contact from press to release.
#[derive(Debug, Clone)]
pub struct GestureRecognizer {
    down: bool,
    panning: bool,
    long_fired: bool,
    start: Point,
    last: Point,
    held: f32,
    velocity: Point,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureRecognizer {
    pub fn new() -> Self {
        Self {
            down: false,
            panning: false,
            long_fired: false,
            start: Point::ZERO,
            last: Point::ZERO,
            held: 0.0,
            velocity: Point::ZERO,
        }
    }

    pub fn is_down(&self) -> bool {
        self.down
    }

    pub fn is_panning(&self) -> bool {
        self.panning
    }

    pub fn last_pos(&self) -> Point {
        self.last
    }

    pub fn pointer_down(&mut self, pos: Point) {
        self.down = true;
        self.panning = false;
        self.long_fired = false;
        self.start = pos;
        self.last = pos;
        self.held = 0.0;
        self.velocity = Point::ZERO;
    }

    pub fn pointer_move(&mut self, pos: Point, dt: f32) -> Option<Gesture> {
        if !self.down {
            return None;
        }
        let delta = Point::new(pos.x - self.last.x, pos.y - self.last.y);
        let step = dt.max(1.0 / 120.0);
        self.velocity = Point::new(delta.x / step, delta.y / step);
        self.last = pos;
        let dist = ((pos.x - self.start.x).powi(2) + (pos.y - self.start.y).powi(2)).sqrt();
        if !self.panning && dist >= PAN_SLOP {
            self.panning = true;
            return Some(Gesture::PanStart { pos });
        }
        if self.panning {
            return Some(Gesture::PanMove { pos, delta });
        }
        None
    }

    pub fn pointer_up(&mut self, pos: Point) -> Gesture {
        let was_pan = self.panning;
        let vel = self.velocity;
        self.down = false;
        self.panning = false;
        if was_pan {
            Gesture::PanEnd { pos, velocity: vel }
        } else if self.long_fired {
            Gesture::Cancel
        } else {
            Gesture::Tap { pos }
        }
    }

    pub fn cancel(&mut self) -> Gesture {
        self.down = false;
        self.panning = false;
        Gesture::Cancel
    }

    /// Advances the hold timer. Returns [`Gesture::LongPress`] once.
    pub fn tick(&mut self, dt: f32) -> Option<Gesture> {
        if !self.down || self.panning || self.long_fired {
            return None;
        }
        self.held += dt;
        if self.held >= LONG_PRESS_SECS {
            self.long_fired = true;
            return Some(Gesture::LongPress { pos: self.start });
        }
        None
    }
}

/// Vertical pan and fling helper used by scrollable widgets.
#[derive(Debug, Clone)]
pub struct ScrollPan {
    pub gesture: GestureRecognizer,
    pub fling_vy: f32,
    pub reduce_motion: bool,
}

impl Default for ScrollPan {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollPan {
    pub fn new() -> Self {
        Self {
            gesture: GestureRecognizer::new(),
            fling_vy: 0.0,
            reduce_motion: false,
        }
    }

    pub fn down(&mut self, pos: Point) {
        self.fling_vy = 0.0;
        self.gesture.pointer_down(pos);
    }

    /// Returns the content-scroll delta (`positive` means scroll down) while panning.
    pub fn moved(&mut self, pos: Point, dt: f32) -> Option<f32> {
        let before = self.gesture.last_pos();
        match self.gesture.pointer_move(pos, dt) {
            Some(Gesture::PanStart { .. }) | Some(Gesture::PanMove { .. }) => {
                Some(-(pos.y - before.y))
            }
            _ => None,
        }
    }

    /// Ends the contact. Starts a fling when the gesture was a pan.
    pub fn up(&mut self, pos: Point) -> bool {
        match self.gesture.pointer_up(pos) {
            Gesture::PanEnd { velocity, .. } => {
                if !self.reduce_motion {
                    self.fling_vy = -velocity.y;
                }
                true
            }
            _ => false,
        }
    }

    pub fn cancel(&mut self) {
        self.gesture.cancel();
        self.fling_vy = 0.0;
    }

    /// Applies inertia. Returns the scroll delta for this tick.
    pub fn tick_fling(&mut self, dt: f32) -> f32 {
        if self.reduce_motion || self.fling_vy.abs() < FLING_STOP {
            self.fling_vy = 0.0;
            return 0.0;
        }
        let delta = self.fling_vy * dt;
        let decay = (0.92_f32).powf((dt * 60.0).max(0.0));
        self.fling_vy *= decay;
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_without_slop() {
        let mut g = GestureRecognizer::new();
        g.pointer_down(Point::new(4.0, 4.0));
        assert!(g.pointer_move(Point::new(6.0, 5.0), 0.016).is_none());
        assert_eq!(
            g.pointer_up(Point::new(6.0, 5.0)),
            Gesture::Tap {
                pos: Point::new(6.0, 5.0)
            }
        );
    }

    #[test]
    fn pan_after_slop() {
        let mut g = GestureRecognizer::new();
        g.pointer_down(Point::new(0.0, 0.0));
        let ev = g.pointer_move(Point::new(0.0, 20.0), 0.016);
        assert!(matches!(ev, Some(Gesture::PanStart { .. })));
        assert!(g.is_panning());
    }

    #[test]
    fn long_press_after_hold() {
        let mut g = GestureRecognizer::new();
        g.pointer_down(Point::new(1.0, 1.0));
        assert!(g.tick(0.2).is_none());
        assert_eq!(
            g.tick(0.25),
            Some(Gesture::LongPress {
                pos: Point::new(1.0, 1.0)
            })
        );
    }
}
