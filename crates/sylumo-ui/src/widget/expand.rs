//! Expand and Flexible fill the remaining constraint space.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Lay out an expand/flexible child.
///
/// Finite axes fill the incoming maximum. An unbounded axis takes the child's
/// intrinsic size so a flex probe cannot inflate a scroll viewport and clamp
/// the offset back to zero.
fn expand_layout(
    child: &mut Option<BoxedWidget>,
    bounds: &mut Rect,
    cx: &mut LayoutCx<'_>,
    constraints: Constraints,
) -> Size {
    let child_constraints = Constraints {
        min_width: if constraints.max_width.is_finite() {
            constraints.max_width.max(constraints.min_width)
        } else {
            constraints.min_width
        },
        max_width: constraints.max_width,
        min_height: if constraints.max_height.is_finite() {
            constraints.max_height.max(constraints.min_height)
        } else {
            constraints.min_height
        },
        max_height: constraints.max_height,
    };
    let child_size = if let Some(child) = child.as_mut() {
        let mut child_cx = cx.child(cx.origin);
        child.layout(&mut child_cx, child_constraints)
    } else {
        Size::ZERO
    };
    let size = constraints.constrain(Size::new(
        if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            child_size.width
        },
        if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            child_size.height
        },
    ));
    *bounds = Rect::new(cx.origin, size);
    if size != child_size
        && let Some(child) = child.as_mut()
    {
        let mut child_cx = cx.child(cx.origin);
        child.layout(&mut child_cx, Constraints::tight(size));
    }
    size
}

/// Stretch a child to the maximum constraints on both axes.
pub struct Expand {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl Expand {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Expand {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        expand_layout(&mut self.child, &mut self.bounds, cx, constraints)
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }

    fn flex_factor(&self) -> Option<f32> {
        Some(1.0)
    }
}

/// Flexible wrapper. The flex factor is reserved; layout currently fills like [`Expand`].
pub struct Flexible {
    id: WidgetId,
    flex: f32,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl Flexible {
    /// Flex weight hint. Layout currently occupies all available space.
    pub fn new(flex: f32, child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            flex: flex.max(0.0),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
        }
    }

    pub fn flex(&self) -> f32 {
        self.flex
    }
}

impl Widget for Flexible {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        expand_layout(&mut self.child, &mut self.bounds, cx, constraints)
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }

    fn flex_factor(&self) -> Option<f32> {
        Some(self.flex.max(0.0))
    }
}
