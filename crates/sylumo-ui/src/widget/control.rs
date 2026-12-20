//! Shared control helpers and style re-exports.

use crate::paint::Painter;
use sylumo_core::geometry::Rect;
use sylumo_core::style::{ControlSize, Theme};

pub use sylumo_core::style::Intent;

/// Draw a focus ring when the widget has keyboard focus.
pub fn focus_ring(painter: &mut Painter, bounds: Rect, theme: &Theme, focused: bool) {
    if !focused {
        return;
    }
    let inset = theme.focus_ring;
    let ring = bounds.inflate(inset);
    painter.stroke_rect(ring, theme.border_strong, theme.focus_ring.max(1.0));
}

/// Horizontal padding for a control size and theme density.
pub fn control_pad_x(size: ControlSize, theme: &Theme) -> f32 {
    size.pad_x(theme.density)
}

pub fn control_font_scale(size: ControlSize) -> f32 {
    match size {
        ControlSize::Sm => 0.9,
        ControlSize::Md => 1.0,
        ControlSize::Lg => 1.1,
    }
}
