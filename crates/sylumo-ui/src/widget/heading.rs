//! Heading text using type-scale tokens.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::TypeScale;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct Heading {
    id: WidgetId,
    text: String,
    scale: TypeScale,
    bounds: Rect,
}

impl Heading {
    /// Create a heading using the default title type scale.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            scale: TypeScale::Title,
            bounds: Rect::ZERO,
        }
    }

    pub fn scale(mut self, scale: TypeScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

impl Widget for Heading {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let px = self.scale.size();
        let font = Font::new();
        let max_w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            10_000.0
        };
        let metrics = font.measure_wrapped(&self.text, px / font.cell_height() as f32, max_w);
        let lh = self.scale.line_height();
        let size = constraints.constrain(Size::new(metrics.width, metrics.height.max(lh)));
        self.bounds = Rect::new(cx.origin, size);
        let _ = cx;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let font = Font::new();
        let px = self.scale.size();
        let scale = px / font.cell_height() as f32;
        let lines = font.wrap(&self.text, scale, self.bounds.width().max(1.0));
        let line_h = self.scale.line_height();
        for (i, line) in lines.iter().enumerate() {
            painter.text(
                Point::new(self.bounds.left(), self.bounds.top() + i as f32 * line_h),
                TextRun::new(line, scale),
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

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Heading, self.text.clone()))
    }
}
