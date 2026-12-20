use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{Widget, hit};
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Subrange selection within `[min, max]`.
pub struct RangeSlider {
    id: WidgetId,
    low: f32,
    high: f32,
    min: f32,
    max: f32,
    bounds: Rect,
    drag: Option<u8>,
    on_change: Option<Box<dyn FnMut(f32, f32, &mut EventCx<'_>)>>,
}

impl RangeSlider {
    pub fn new(low: f32, high: f32) -> Self {
        Self {
            id: next_id(),
            low,
            high,
            min: 0.0,
            max: 1.0,
            bounds: Rect::ZERO,
            drag: None,
            on_change: None,
        }
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max.max(min);
        self.low = self.low.clamp(self.min, self.max);
        self.high = self.high.clamp(self.min, self.max);
        self
    }

    /// Called with `(low, high)` when the range changes.
    pub fn on_change(mut self, f: impl FnMut(f32, f32, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn t(&self, v: f32) -> f32 {
        if self.max > self.min {
            (v - self.min) / (self.max - self.min)
        } else {
            0.0
        }
    }

    fn value_from_x(&self, x: f32) -> f32 {
        let t = ((x - self.bounds.left()) / self.bounds.width().max(1.0)).clamp(0.0, 1.0);
        self.min + t * (self.max - self.min)
    }

    fn knob(&self, v: f32) -> Rect {
        let mid_y = self.bounds.top() + self.bounds.height() / 2.0;
        let kx = self.bounds.left() + self.bounds.width() * self.t(v) - 6.0;
        Rect::from_xywh(kx, mid_y - 6.0, 12.0, 12.0)
    }

    fn notify(&mut self, cx: &mut EventCx<'_>) {
        if self.low > self.high {
            std::mem::swap(&mut self.low, &mut self.high);
        }
        if let Some(cb) = self.on_change.as_mut() {
            cb(self.low, self.high, cx);
        }
        cx.request_redraw();
    }
}

impl Widget for RangeSlider {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width.clamp(80.0, 240.0), 24.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let mid_y = self.bounds.top() + self.bounds.height() / 2.0;
        let track = Rect::from_xywh(self.bounds.left(), mid_y - 2.0, self.bounds.width(), 4.0);
        painter.fill_rounded_rect(track, 2.0, theme.control_active);
        let x0 = self.bounds.left() + self.bounds.width() * self.t(self.low);
        let x1 = self.bounds.left() + self.bounds.width() * self.t(self.high);
        let sel = Rect::from_xywh(x0, mid_y - 2.0, (x1 - x0).max(0.0), 4.0);
        painter.fill_rounded_rect(sel, 2.0, theme.accent);
        for v in [self.low, self.high] {
            let knob = self.knob(v);
            painter.fill_rounded_rect(knob, 6.0, theme.bg_elevated);
            painter.stroke_rect(knob, theme.border_strong, theme.border_width);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                let kl = self.knob(self.low);
                let kh = self.knob(self.high);
                self.drag = Some(if kl.contains(*pos) {
                    0
                } else if kh.contains(*pos) {
                    1
                } else if (pos.x - kl.left() - 6.0).abs() < (pos.x - kh.left() - 6.0).abs() {
                    0
                } else {
                    1
                });
                cx.capture = Some(self.id);
                EventResult::Handled
            }
            Event::PointerUp { .. } if cx.capture == Some(self.id) => {
                self.drag = None;
                cx.capture = None;
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if cx.capture == Some(self.id) => {
                let v = self.value_from_x(pos.x);
                match self.drag {
                    Some(0) => self.low = v.min(self.high),
                    Some(1) => self.high = v.max(self.low),
                    _ => {}
                }
                self.notify(cx);
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                if self.knob(self.low).contains(*pos) || self.knob(self.high).contains(*pos) {
                    cx.cursor = Cursor::Pointer;
                }
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
