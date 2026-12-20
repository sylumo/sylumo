use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Centered empty-state message with an optional action child.
pub struct EmptyState {
    id: WidgetId,
    title: String,
    subtitle: String,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl EmptyState {
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            subtitle: subtitle.into(),
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn action(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Widget for EmptyState {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(320.0);
        let mut h = 80.0;
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            h += child
                .layout(&mut probe, Constraints::loose(Size::new(w, 40.0)))
                .height
                + 12.0;
            let mut child_cx = cx.child(Point::new(cx.origin.x, cx.origin.y + 72.0));
            child.layout(&mut child_cx, Constraints::loose(Size::new(w, 40.0)));
        }
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top() + 8.0),
            TextRun::new(&self.title, 1.1),
            theme.foreground,
        );
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top() + 32.0),
            TextRun::new(&self.subtitle, 0.95),
            theme.fg_muted,
        );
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
