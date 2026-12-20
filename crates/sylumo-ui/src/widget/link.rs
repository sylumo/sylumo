use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct Link {
    id: WidgetId,
    label: String,
    bounds: Rect,
    hovered: bool,
    on_click: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Link {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            bounds: Rect::ZERO,
            hovered: false,
            on_click: None,
        }
    }

    pub fn on_click(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl Widget for Link {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let m = font.measure_line(&self.label, 1.0);
        let size = constraints.constrain(Size::new(m.width, m.height));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let mut color = theme.accent;
        if self.hovered {
            color = theme.border_strong;
        }
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top()),
            TextRun::new(&self.label, 1.0),
            color,
        );
        let m = Font::new().measure_line(&self.label, 1.0);
        painter.stroke_rect(
            Rect::from_xywh(self.bounds.left(), self.bounds.bottom() - 2.0, m.width, 1.0),
            color,
            1.0,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hovered = self.bounds.contains(*pos);
                if self.hovered {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => EventResult::Handled,
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                if let Some(cb) = self.on_click.as_mut() {
                    cb(cx);
                }
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Enter,
                ..
            } if cx.focus == Some(self.id) => {
                if let Some(cb) = self.on_click.as_mut() {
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
