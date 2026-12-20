//! Card: raised surface with a border and padding.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Card panel using the theme elevation style.
pub struct Card {
    id: WidgetId,
    padding: Insets,
    child: Option<BoxedWidget>,
    bounds: Rect,
    inner: Rect,
}

impl Card {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            padding: Insets::all(12.0),
            child: None,
            bounds: Rect::ZERO,
            inner: Rect::ZERO,
        }
    }

    pub fn padding(mut self, insets: Insets) -> Self {
        self.padding = insets;
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Card {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let pad = self.padding;
        let inner_c = constraints.deflate(pad.horizontal(), pad.vertical());
        let mut child_size = Size::ZERO;
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            child_size = child.layout(&mut probe, inner_c);
        }
        let size = constraints.constrain(Size::new(
            child_size.width + pad.horizontal(),
            child_size.height + pad.vertical(),
        ));
        self.bounds = Rect::new(cx.origin, size);
        self.inner = Rect::from_xywh(
            cx.origin.x + pad.left,
            cx.origin.y + pad.top,
            size.width - pad.horizontal(),
            size.height - pad.vertical(),
        );
        if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(self.inner.origin);
            child.layout(&mut child_cx, Constraints::tight(self.inner.size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let r = theme.radius.value;
        painter.fill_rounded_rect(self.bounds, r, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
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
}
