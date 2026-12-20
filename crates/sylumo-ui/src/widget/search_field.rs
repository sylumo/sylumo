use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Search text field with a clear control.
pub struct SearchField {
    id: WidgetId,
    query: String,
    placeholder: String,
    bounds: Rect,
    clear_btn: Rect,
    focused: bool,
    hover_clear: bool,
    on_change: Option<Box<dyn FnMut(&str, &mut EventCx<'_>)>>,
}

impl SearchField {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            query: String::new(),
            placeholder: "Search...".into(),
            bounds: Rect::ZERO,
            clear_btn: Rect::ZERO,
            focused: false,
            hover_clear: false,
            on_change: None,
        }
    }

    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&str, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if let Some(cb) = self.on_change.as_mut() {
            cb(&self.query, cx);
        }
        cx.request_redraw();
    }
}

impl Default for SearchField {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for SearchField {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(280.0);
        let size = constraints.constrain(Size::new(w, 32.0));
        self.bounds = Rect::new(cx.origin, size);
        self.clear_btn = Rect::from_xywh(
            self.bounds.right() - 28.0,
            self.bounds.top() + 6.0,
            20.0,
            20.0,
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let text = if self.query.is_empty() {
            &self.placeholder
        } else {
            &self.query
        };
        let color = if self.query.is_empty() {
            theme.fg_muted
        } else {
            theme.foreground
        };
        painter.text(
            Point::new(self.bounds.left() + 28.0, self.bounds.top() + 8.0),
            TextRun::new("⌕", 1.0),
            theme.fg_muted,
        );
        painter.text(
            Point::new(self.bounds.left() + 10.0, self.bounds.top() + 8.0),
            TextRun::new(text, 0.95),
            color,
        );
        if !self.query.is_empty() {
            let bg = if self.hover_clear {
                theme.control_hover
            } else {
                theme.control
            };
            painter.fill_rounded_rect(self.clear_btn, theme.radius.value, bg);
            painter.text(
                Point::new(self.clear_btn.left() + 5.0, self.clear_btn.top() + 2.0),
                TextRun::new("*", 1.0),
                theme.fg_muted,
            );
        }
        focus_ring(painter, self.bounds, theme, self.focused);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if !self.query.is_empty() && self.clear_btn.contains(*pos) {
                    self.query.clear();
                    self.notify(cx);
                    return EventResult::Handled;
                }
                if hit(self.bounds, cx, self.id, *pos) {
                    self.focused = true;
                    cx.focus = Some(self.id);
                    return EventResult::Handled;
                }
            }
            Event::PointerMove { pos, .. } => {
                self.hover_clear = self.clear_btn.contains(*pos);
                if self.hover_clear {
                    cx.cursor = Cursor::Pointer;
                }
            }
            Event::TextInput { ch } if self.focused && !ch.is_control() => {
                self.query.push(*ch);
                self.notify(cx);
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Backspace,
                ..
            } if self.focused => {
                self.query.pop();
                self.notify(cx);
                return EventResult::Handled;
            }
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } if self.focused => {
                self.focused = false;
                cx.focus = None;
                return EventResult::Handled;
            }
            _ => {}
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
