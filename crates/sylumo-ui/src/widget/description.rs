//! Description list of key-value pairs.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct DescriptionList {
    id: WidgetId,
    pairs: Vec<(String, String)>,
    key_width: f32,
    row_h: f32,
    bounds: Rect,
}

impl DescriptionList {
    pub fn new(pairs: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        Self {
            id: next_id(),
            pairs: pairs
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            key_width: 120.0,
            row_h: 24.0,
            bounds: Rect::ZERO,
        }
    }

    pub fn key_width(mut self, w: f32) -> Self {
        self.key_width = w;
        self
    }
}

impl Widget for DescriptionList {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(400.0);
        let h = self.pairs.len() as f32 * self.row_h;
        let size = constraints.constrain(Size::new(w, h.max(self.row_h)));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        for (i, (k, v)) in self.pairs.iter().enumerate() {
            let y = self.bounds.top() + i as f32 * self.row_h;
            painter.text(
                sylumo_core::geometry::Point::new(self.bounds.left(), y + 4.0),
                TextRun::new(k, 0.9),
                theme.fg_muted,
            );
            painter.text(
                sylumo_core::geometry::Point::new(self.bounds.left() + self.key_width, y + 4.0),
                TextRun::new(v, 0.9),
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
