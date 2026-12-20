use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::Intent;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

#[derive(Clone)]
pub struct Toast {
    pub message: String,
    pub intent: Intent,
}

impl Toast {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            intent: Intent::Neutral,
        }
    }

    /// Color intent for the toast.
    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }
}

pub struct ToastQueue {
    id: WidgetId,
    toasts: Vec<Toast>,
    bounds: Rect,
    toast_rects: Vec<Rect>,
}

impl ToastQueue {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            toasts: Vec::new(),
            bounds: Rect::ZERO,
            toast_rects: Vec::new(),
        }
    }

    pub fn push(&mut self, toast: Toast) {
        self.toasts.push(toast);
    }

    pub fn clear(&mut self) {
        self.toasts.clear();
    }

    pub fn len(&self) -> usize {
        self.toasts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }
}

impl Default for ToastQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ToastQueue {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = 280.0;
        let row_h = 40.0;
        let gap = 8.0;
        let h = self.toasts.len() as f32 * (row_h + gap);
        let size = constraints.constrain(Size::new(w, h.max(0.0)));
        self.bounds = Rect::new(cx.origin, size);
        self.toast_rects.clear();
        let mut y = cx.origin.y;
        for _ in &self.toasts {
            self.toast_rects
                .push(Rect::from_xywh(cx.origin.x, y, w, row_h));
            y += row_h + gap;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        for (i, toast) in self.toasts.iter().enumerate() {
            let r = self.toast_rects.get(i).copied().unwrap_or(Rect::ZERO);
            let bg = match toast.intent {
                Intent::Danger => theme.danger.with_alpha(220),
                Intent::Success => theme.success.with_alpha(220),
                Intent::Warning => theme.warning.with_alpha(220),
                _ => theme.bg_elevated,
            };
            painter.fill_rounded_rect(r, theme.radius.value, bg);
            painter.stroke_rect(r, theme.border, theme.border_width);
            painter.text(
                Point::new(r.left() + 12.0, r.top() + 12.0),
                TextRun::new(&toast.message, 0.9),
                theme.foreground,
            );
        }
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
