use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Determinate progress indicator in `0.0..=1.0`.
pub struct ProgressBar {
    id: WidgetId,
    value: f32,
    bounds: Rect,
}

impl ProgressBar {
    pub fn new(value: f32) -> Self {
        Self {
            id: next_id(),
            value: value.clamp(0.0, 1.0),
            bounds: Rect::ZERO,
        }
    }

    pub fn set_value(&mut self, value: f32) {
        self.value = value.clamp(0.0, 1.0);
    }

    pub fn value(&self) -> f32 {
        self.value
    }
}

impl Widget for ProgressBar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width.clamp(40.0, 240.0), 10.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, 4.0, theme.fg_muted.with_alpha(80));
        let filled = Rect::from_xywh(
            self.bounds.left(),
            self.bounds.top(),
            self.bounds.width() * self.value,
            self.bounds.height(),
        );
        painter.fill_rounded_rect(filled, 4.0, theme.accent);
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
