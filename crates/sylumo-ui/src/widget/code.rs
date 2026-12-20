use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct CodeBlock {
    id: WidgetId,
    code: String,
    bounds: Rect,
}

impl CodeBlock {
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            code: code.into(),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for CodeBlock {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let lines = self.code.lines().count().max(1) as f32;
        let w = Constraints::finite_max(constraints.max_width, 480.0);
        let h = lines * 16.0 + 16.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let mut y = self.bounds.top() + 8.0;
        for line in self.code.lines() {
            painter.text(
                Point::new(self.bounds.left() + 8.0, y),
                TextRun::new(line, 0.85),
                theme.foreground,
            );
            y += 16.0;
        }
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct InlineCode {
    id: WidgetId,
    text: String,
    bounds: Rect,
}

impl InlineCode {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for InlineCode {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = sylumo_draw::text::Font::new()
            .measure_line(&self.text, 0.9)
            .width
            + 12.0;
        let size = constraints.constrain(Size::new(w, 20.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control_hover);
        painter.text(
            Point::new(self.bounds.left() + 6.0, self.bounds.top() + 3.0),
            TextRun::new(&self.text, 0.85),
            theme.foreground,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct Kbd {
    id: WidgetId,
    label: String,
    bounds: Rect,
}

impl Kbd {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Kbd {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = sylumo_draw::text::Font::new()
            .measure_line(&self.label, 0.8)
            .width
            + 14.0;
        let size = constraints.constrain(Size::new(w, 22.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border_strong, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 7.0, self.bounds.top() + 4.0),
            TextRun::new(&self.label, 0.8),
            theme.foreground,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
