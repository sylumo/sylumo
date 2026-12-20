//! Safe-area and keyboard-avoiding layout wrappers for mobile windows.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Insets, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Pads the child by the window safe-area insets from [`LayoutCx::safe_insets`].
pub struct SafeArea {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
    extra: Insets,
}

impl SafeArea {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
            extra: Insets::ZERO,
        }
    }

    /// Additional padding applied on top of the platform safe area.
    pub fn extra(mut self, extra: Insets) -> Self {
        self.extra = extra;
        self
    }
}

impl Widget for SafeArea {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        let insets = Insets {
            top: cx.safe_insets.top + self.extra.top,
            right: cx.safe_insets.right + self.extra.right,
            bottom: cx.safe_insets.bottom + self.extra.bottom,
            left: cx.safe_insets.left + self.extra.left,
        };
        if let Some(child) = self.child.as_mut() {
            let inner = Size::new(
                (size.width - insets.horizontal()).max(0.0),
                (size.height - insets.vertical()).max(0.0),
            );
            let origin = cx.origin.translate(insets.left, insets.top);
            let mut child_cx = cx.child(origin);
            let _ = child.layout(&mut child_cx, Constraints::tight(inner));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            child.event(cx, event)
        } else {
            EventResult::Ignored
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

/// Shrinks the child from the bottom by the on-screen keyboard inset.
pub struct KeyboardAvoiding {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl KeyboardAvoiding {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for KeyboardAvoiding {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let inner_h = (size.height - cx.ime_insets.bottom).max(0.0);
            let mut child_cx = cx.child(cx.origin);
            let _ = child.layout(
                &mut child_cx,
                Constraints::tight(Size::new(size.width, inner_h)),
            );
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            child.event(cx, event)
        } else {
            EventResult::Ignored
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::ColoredBox;
    use sylumo_core::color::Color;
    use sylumo_core::geometry::Point;
    use sylumo_core::style::Theme;

    #[test]
    fn safe_area_offsets_child() {
        let mut root = SafeArea::new(ColoredBox::new(Color::from_rgb(1, 2, 3)));
        let theme = Theme::util_light();
        let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
        lcx.safe_insets = Insets {
            top: 20.0,
            right: 0.0,
            bottom: 10.0,
            left: 8.0,
        };
        root.layout(&mut lcx, Constraints::tight(Size::new(100.0, 200.0)));
        let child = root.child_widgets()[0].bounds();
        assert_eq!(child.origin, Point::new(8.0, 20.0));
        assert_eq!(child.size, Size::new(92.0, 170.0));
    }
}
