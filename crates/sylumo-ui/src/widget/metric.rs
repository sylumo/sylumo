use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct Stat {
    id: WidgetId,
    label: String,
    value: String,
    bounds: Rect,
}

impl Stat {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            value: value.into(),
            bounds: Rect::ZERO,
        }
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = value.into();
    }
}

impl Widget for Stat {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(120.0, 56.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 10.0, self.bounds.top() + 8.0),
            TextRun::new(&self.value, 1.4),
            theme.foreground,
        );
        painter.text(
            Point::new(self.bounds.left() + 10.0, self.bounds.top() + 36.0),
            TextRun::new(&self.label, 0.85),
            theme.fg_muted,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
