use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// Label that becomes a text field on click.
pub struct EditableLabel {
    id: WidgetId,
    text: String,
    editing: bool,
    bounds: Rect,
    on_commit: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

impl EditableLabel {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            editing: false,
            bounds: Rect::ZERO,
            on_commit: None,
        }
    }

    pub fn on_commit(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_commit = Some(Box::new(f));
        self
    }

    fn commit(&mut self, cx: &mut EventCx<'_>) {
        self.editing = false;
        if let Some(cb) = self.on_commit.as_mut() {
            cb(&self.text, cx);
        }
        cx.request_redraw();
    }
}

impl Widget for EditableLabel {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let m = font.measure_line(&self.text, 1.0);
        let w = m.width.max(80.0) + if self.editing { 16.0 } else { 0.0 };
        let size = constraints.constrain(Size::new(w, 28.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if self.editing {
            painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
            painter.stroke_rect(self.bounds, theme.border_strong, theme.border_width);
        }
        painter.text(
            Point::new(self.bounds.left() + 6.0, self.bounds.top() + 6.0),
            TextRun::new(&self.text, 1.0),
            theme.foreground,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) && !self.editing => {
                self.editing = true;
                cx.focus = Some(self.id);
                cx.request_redraw();
                EventResult::Handled
            }
            Event::TextInput { ch } if self.editing && !ch.is_control() => {
                self.text.push(*ch);
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Enter,
                ..
            } if self.editing => {
                self.commit(cx);
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } if self.editing => {
                self.editing = false;
                cx.request_redraw();
                EventResult::Handled
            }
            Event::KeyDown {
                key: KeyCode::Backspace,
                ..
            } if self.editing => {
                self.text.pop();
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if self.bounds.contains(*pos) && !self.editing => {
                cx.cursor = Cursor::Text;
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
