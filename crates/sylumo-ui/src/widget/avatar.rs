use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

pub struct Avatar {
    id: WidgetId,
    name: String,
    size: f32,
    bounds: Rect,
}

impl Avatar {
    pub fn new(name: impl Into<String>, size: f32) -> Self {
        Self {
            id: next_id(),
            name: name.into(),
            size,
            bounds: Rect::ZERO,
        }
    }

    fn initials(name: &str) -> String {
        let parts: Vec<&str> = name.split_whitespace().collect();
        if parts.is_empty() {
            return "?".into();
        }
        if parts.len() == 1 {
            return parts[0].chars().take(2).collect::<String>().to_uppercase();
        }
        let a = parts[0].chars().next().unwrap_or('?');
        let b = parts[1].chars().next().unwrap_or('?');
        format!("{}{}", a, b).to_uppercase()
    }
}

impl Widget for Avatar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let s = constraints.constrain(Size::new(self.size, self.size));
        self.bounds = Rect::new(_cx.origin, s);
        s
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let r = self.bounds.width() / 2.0;
        painter.fill_rounded_rect(self.bounds, r, theme.control_active);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let initials = Self::initials(&self.name);
        let font = Font::new();
        let scale = (self.size / font.cell_height() as f32) * 0.45;
        let text = font.measure_line(&initials, scale);
        let tx = self.bounds.left() + (self.bounds.width() - text.width) / 2.0;
        let ty = self.bounds.top() + (self.bounds.height() - text.height) / 2.0;
        painter.text(
            Point::new(tx, ty),
            TextRun::new(&initials, scale),
            theme.foreground,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Image, self.name.clone()))
    }
}
