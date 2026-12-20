use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Horizontal or vertical rule.
pub struct Separator {
    id: WidgetId,
    vertical: bool,
    bounds: Rect,
}

impl Separator {
    pub fn horizontal() -> Self {
        Self {
            id: next_id(),
            vertical: false,
            bounds: Rect::ZERO,
        }
    }

    pub fn vertical() -> Self {
        Self {
            id: next_id(),
            vertical: true,
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Separator {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = if self.vertical {
            constraints.constrain(Size::new(1.0, constraints.max_height.min(1000.0)))
        } else {
            constraints.constrain(Size::new(constraints.max_width.min(1000.0), 1.0))
        };
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.fill_rect(self.bounds, cx.theme.fg_muted.with_alpha(120));
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
