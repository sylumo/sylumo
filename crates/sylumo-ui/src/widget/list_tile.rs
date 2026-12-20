use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Row with a title, a subtitle, and an optional trailing widget.
pub struct ListTile {
    id: WidgetId,
    title: String,
    subtitle: String,
    trailing: Option<BoxedWidget>,
    bounds: Rect,
    hover: bool,
    on_tap: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl ListTile {
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            subtitle: subtitle.into(),
            trailing: None,
            bounds: Rect::ZERO,
            hover: false,
            on_tap: None,
        }
    }

    pub fn trailing(mut self, child: impl Widget + 'static) -> Self {
        self.trailing = Some(Box::new(child));
        self
    }

    pub fn on_tap(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_tap = Some(Box::new(f));
        self
    }
}

impl Widget for ListTile {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(400.0);
        let h = 52.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(trailing) = self.trailing.as_mut() {
            let tw = 48.0;
            let mut child_cx = cx.child(Point::new(cx.origin.x + w - tw - 8.0, cx.origin.y + 10.0));
            trailing.layout(&mut child_cx, Constraints::loose(Size::new(tw, 32.0)));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if self.hover {
            painter.fill_rect(self.bounds, theme.control_hover);
        }
        painter.stroke_rect(
            Rect::from_xywh(
                self.bounds.left(),
                self.bounds.bottom() - 1.0,
                self.bounds.width(),
                1.0,
            ),
            theme.border,
            1.0,
        );
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 10.0),
            TextRun::new(&self.title, 1.0),
            theme.foreground,
        );
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 30.0),
            TextRun::new(&self.subtitle, 0.85),
            theme.fg_muted,
        );
        if let Some(trailing) = &self.trailing {
            trailing.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(trailing) = self.trailing.as_mut()
            && trailing.event(cx, event) == EventResult::Handled
        {
            return EventResult::Handled;
        }
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover = self.bounds.contains(*pos);
                if self.hover {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                if let Some(cb) = self.on_tap.as_mut() {
                    cb(cx);
                }
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
