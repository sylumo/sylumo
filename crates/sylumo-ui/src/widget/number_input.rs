use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::icon::{IconName, paint_icon};
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct NumberInput {
    id: WidgetId,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    bounds: Rect,
    minus_bounds: Rect,
    plus_bounds: Rect,
    text_bounds: Rect,
    on_change: Option<Box<dyn FnMut(f64, &mut EventCx<'_>)>>,
}

impl NumberInput {
    pub fn new(value: f64) -> Self {
        Self {
            id: next_id(),
            value,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            bounds: Rect::ZERO,
            minus_bounds: Rect::ZERO,
            plus_bounds: Rect::ZERO,
            text_bounds: Rect::ZERO,
            on_change: None,
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(f64, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(self.min, self.max);
    }

    fn bump(&mut self, delta: f64, cx: &mut EventCx<'_>) {
        self.value = (self.value + delta).clamp(self.min, self.max);
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.value, cx);
        }
        cx.request_redraw();
    }

    fn display_text(&self) -> String {
        if (self.value - self.value.round()).abs() < f64::EPSILON {
            format!("{}", self.value.round() as i64)
        } else {
            format!("{:.2}", self.value)
        }
    }
}

impl Widget for NumberInput {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let btn = cx.theme.spacing(3.0);
        let h = 32.0_f32;
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            140.0
        };
        let size = constraints.constrain(Size::new(w.max(btn * 2.0 + 40.0), h));
        self.bounds = Rect::new(cx.origin, size);
        self.minus_bounds = Rect::from_xywh(self.bounds.left(), self.bounds.top(), btn, h);
        self.plus_bounds = Rect::from_xywh(self.bounds.right() - btn, self.bounds.top(), btn, h);
        self.text_bounds = Rect::from_xywh(
            self.minus_bounds.right(),
            self.bounds.top(),
            self.bounds.width() - btn * 2.0,
            h,
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let radius = theme.radius.value;
        painter.fill_rounded_rect(self.bounds, radius, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        paint_icon(
            painter,
            IconName::Minus,
            self.minus_bounds,
            theme.foreground,
        );
        paint_icon(painter, IconName::Plus, self.plus_bounds, theme.foreground);
        let font = Font::new();
        let s = self.display_text();
        let text = font.measure_line(&s, 1.0);
        let tx = self.text_bounds.left() + (self.text_bounds.width() - text.width) / 2.0;
        let ty = self.text_bounds.top() + (self.text_bounds.height() - text.height) / 2.0;
        painter.text(Point::new(tx, ty), TextRun::new(&s, 1.0), theme.foreground);
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if self.bounds.contains(*pos) {
                    cx.cursor = Cursor::Pointer;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.minus_bounds.contains(*pos) {
                    self.bump(-self.step, cx);
                    return EventResult::Handled;
                }
                if self.plus_bounds.contains(*pos) {
                    self.bump(self.step, cx);
                    return EventResult::Handled;
                }
                if hit(self.bounds, cx, self.id, *pos) {
                    cx.set_focus(self.id);
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            Event::KeyDown { key, .. } if cx.is_focused(self.id) => match key {
                KeyCode::Up => {
                    self.bump(self.step, cx);
                    EventResult::Handled
                }
                KeyCode::Down => {
                    self.bump(-self.step, cx);
                    EventResult::Handled
                }
                _ => EventResult::Ignored,
            },
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::TextField, "number").with_value(self.display_text()))
    }
}
