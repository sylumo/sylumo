use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct Slider {
    id: WidgetId,
    value: f32,
    min: f32,
    max: f32,
    bounds: Rect,
    dragging: bool,
    on_change: Option<Box<dyn FnMut(f32, &mut EventCx<'_>)>>,
}

impl Slider {
    pub fn new(value: f32) -> Self {
        Self {
            id: next_id(),
            value: value.clamp(0.0, 1.0),
            min: 0.0,
            max: 1.0,
            bounds: Rect::ZERO,
            dragging: false,
            on_change: None,
        }
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max.max(min);
        self.value = self.value.clamp(self.min, self.max);
        self
    }

    pub fn on_change(mut self, f: impl FnMut(f32, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    fn set_from_x(&mut self, x: f32, cx: &mut EventCx<'_>) {
        let t = ((x - self.bounds.left()) / self.bounds.width().max(1.0)).clamp(0.0, 1.0);
        let v = self.min + t * (self.max - self.min);
        if (v - self.value).abs() > f32::EPSILON {
            self.value = v;
            if let Some(cb) = self.on_change.as_mut() {
                cb(self.value, cx);
            }
            cx.request_redraw();
        }
    }
}

impl Widget for Slider {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width.clamp(80.0, 200.0), 20.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let mid_y = self.bounds.top() + self.bounds.height() / 2.0;
        let track = Rect::from_xywh(self.bounds.left(), mid_y - 2.0, self.bounds.width(), 4.0);
        painter.fill_rounded_rect(track, 2.0, theme.fg_muted);
        let t = if self.max > self.min {
            (self.value - self.min) / (self.max - self.min)
        } else {
            0.0
        };
        let filled = Rect::from_xywh(
            self.bounds.left(),
            mid_y - 2.0,
            self.bounds.width() * t,
            4.0,
        );
        painter.fill_rounded_rect(filled, 2.0, theme.accent);
        let kx = self.bounds.left() + self.bounds.width() * t - 6.0;
        let knob = Rect::from_xywh(kx, mid_y - 6.0, 12.0, 12.0);
        painter.fill_rounded_rect(knob, 6.0, theme.bg_elevated);
        painter.stroke_rect(knob, theme.accent, 1.0);
        if cx.focus == Some(self.id) {
            painter.stroke_rect(self.bounds.inflate(1.0), theme.foreground, 1.0);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                if self.dragging || hit(self.bounds, cx, self.id, *pos) {
                    cx.cursor = Cursor::Pointer;
                }
                if self.dragging {
                    self.set_from_x(pos.x, cx);
                    EventResult::Handled
                } else if hit(self.bounds, cx, self.id, *pos) {
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                self.dragging = true;
                cx.set_capture(self.id);
                cx.set_focus(self.id);
                self.set_from_x(pos.x, cx);
                EventResult::Handled
            }
            Event::PointerUp {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                cx.clear_capture();
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Slider, "slider").with_value(format!("{:.3}", self.value)))
    }
}
