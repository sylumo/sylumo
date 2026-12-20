//! Constraint-based layout engine.

use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::style::Theme;

/// Layout constraints passed from parent to child.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    pub min_width: f32,
    pub max_width: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Constraints {
    /// Unbounded constraints that use infinite maxima.
    pub fn unbounded() -> Self {
        Self {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
        }
    }

    /// Tight constraints that require an exact size.
    pub fn tight(size: Size) -> Self {
        Self {
            min_width: size.width,
            max_width: size.width,
            min_height: size.height,
            max_height: size.height,
        }
    }

    /// Loose constraints with a maximum size.
    pub fn loose(size: Size) -> Self {
        Self {
            min_width: 0.0,
            max_width: size.width,
            min_height: 0.0,
            max_height: size.height,
        }
    }

    /// Returns a finite axis maximum, or `fallback` when the parent left the axis unbounded.
    pub fn finite_max(max: f32, fallback: f32) -> f32 {
        if max.is_finite() { max } else { fallback }
    }

    pub fn constrain(&self, size: Size) -> Size {
        Size {
            // Use `max(min).min(max)` instead of `clamp` so inverted constraints never panic. The maximum wins.
            width: size.width.max(self.min_width).min(self.max_width),
            height: size.height.max(self.min_height).min(self.max_height),
        }
    }

    pub fn deflate(&self, horizontal: f32, vertical: f32) -> Self {
        Self {
            min_width: (self.min_width - horizontal).max(0.0),
            max_width: (self.max_width - horizontal).max(0.0),
            min_height: (self.min_height - vertical).max(0.0),
            max_height: (self.max_height - vertical).max(0.0),
        }
    }

    pub fn with_tight_width(&self, width: f32) -> Self {
        Self {
            min_width: width,
            max_width: width,
            ..*self
        }
    }

    pub fn with_tight_height(&self, height: f32) -> Self {
        Self {
            min_height: height,
            max_height: height,
            ..*self
        }
    }
}

/// Cross-axis alignment for flex layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
}

pub struct LayoutCx<'a> {
    /// Absolute origin of the current widget.
    pub origin: Point,
    pub theme: &'a Theme,
    /// Physical pixels per logical pixel for the window being laid out. `1.0` is 96 DPI.
    /// Layout itself stays in logical units. Widgets that snap to the physical pixel grid use this value.
    pub scale: f32,
    /// Safe-area insets of the window, in logical pixels.
    pub safe_insets: Insets,
    /// On-screen keyboard insets of the window, in logical pixels.
    pub ime_insets: Insets,
}

impl<'a> LayoutCx<'a> {
    pub fn new(origin: Point, theme: &'a Theme, scale: f32) -> Self {
        Self {
            origin,
            theme,
            scale,
            safe_insets: Insets::ZERO,
            ime_insets: Insets::ZERO,
        }
    }

    /// Returns whether layout is right-to-left according to `Theme::rtl`.
    pub fn is_rtl(&self) -> bool {
        self.theme.rtl
    }

    /// Child context with a new origin.
    pub fn child(&self, origin: Point) -> LayoutCx<'_> {
        LayoutCx {
            origin,
            theme: self.theme,
            scale: self.scale,
            safe_insets: self.safe_insets,
            ime_insets: self.ime_insets,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutOutput {
    pub bounds: Rect,
}

pub fn flex_main_offsets(
    main_sizes: &[f32],
    gap: f32,
    total_main: f32,
    justify: Justify,
) -> Vec<f32> {
    let n = main_sizes.len();
    if n == 0 {
        return Vec::new();
    }
    let content: f32 = main_sizes.iter().sum::<f32>() + gap * (n.saturating_sub(1) as f32);
    let free = (total_main - content).max(0.0);
    let mut offsets = Vec::with_capacity(n);
    let (mut cursor, between_extra, around_pad) = match justify {
        Justify::Start => (0.0, 0.0, 0.0),
        Justify::Center => (free / 2.0, 0.0, 0.0),
        Justify::End => (free, 0.0, 0.0),
        Justify::SpaceBetween => {
            if n > 1 {
                (0.0, free / (n - 1) as f32, 0.0)
            } else {
                (0.0, 0.0, 0.0)
            }
        }
        Justify::SpaceAround => {
            let pad = free / n as f32;
            (pad / 2.0, pad, pad / 2.0)
        }
    };
    let _ = around_pad;
    for (i, size) in main_sizes.iter().enumerate() {
        offsets.push(cursor);
        cursor += size + gap;
        if i + 1 < n {
            cursor += between_extra;
        }
    }
    offsets
}

/// Cross-axis origin of a child for the given alignment.
pub fn align_cross(align: Align, child: f32, parent: f32) -> f32 {
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => ((parent - child) / 2.0).max(0.0),
        Align::End => (parent - child).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constrain_clamps() {
        let c = Constraints {
            min_width: 10.0,
            max_width: 100.0,
            min_height: 5.0,
            max_height: 50.0,
        };
        assert_eq!(c.constrain(Size::new(200.0, 1.0)), Size::new(100.0, 5.0));
    }

    #[test]
    fn flex_start_offsets() {
        let o = flex_main_offsets(&[10.0, 20.0], 4.0, 100.0, Justify::Start);
        assert_eq!(o, vec![0.0, 14.0]);
    }
}

#[cfg(test)]
mod constrain_tests {
    use super::*;

    #[test]
    fn inverted_constraints_do_not_panic_and_max_wins() {
        let c = Constraints {
            min_width: 0.0,
            max_width: 100.0,
            min_height: 46.0,
            max_height: 24.0,
        };
        let s = c.constrain(Size::new(50.0, 30.0));
        assert_eq!((s.width, s.height), (50.0, 24.0));
    }
}
