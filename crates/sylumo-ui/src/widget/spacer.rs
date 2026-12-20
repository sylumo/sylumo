//! Fixed or flex spacer.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Empty space with an optional fixed size; stretches in flex if unset.
pub struct Spacer {
    id: WidgetId,
    width: Option<f32>,
    height: Option<f32>,
    bounds: Rect,
}

impl Spacer {
    /// Stretching flex spacer with a minimum of zero.
    pub fn new() -> Self {
        Self {
            id: next_id(),
            width: None,
            height: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn w(width: f32) -> Self {
        Self {
            id: next_id(),
            width: Some(width),
            height: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn h(height: f32) -> Self {
        Self {
            id: next_id(),
            width: None,
            height: Some(height),
            bounds: Rect::ZERO,
        }
    }

    pub fn wh(width: f32, height: f32) -> Self {
        Self {
            id: next_id(),
            width: Some(width),
            height: Some(height),
            bounds: Rect::ZERO,
        }
    }
}

impl Default for Spacer {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Spacer {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = self
            .width
            .unwrap_or_else(|| constraints.max_width.min(1.0).max(constraints.min_width));
        let h = self
            .height
            .unwrap_or_else(|| constraints.max_height.min(1.0).max(constraints.min_height));
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, _cx: &PaintCx<'_>, _painter: &mut Painter) {}

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
