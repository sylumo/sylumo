use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::control::Intent;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

fn intent_colors(
    intent: Intent,
    theme: &sylumo_core::style::Theme,
) -> (sylumo_core::color::Color, sylumo_core::color::Color) {
    match intent {
        Intent::Neutral => (theme.control, theme.foreground),
        Intent::Accent => (theme.accent.with_alpha(40), theme.foreground),
        Intent::Danger => (theme.danger.with_alpha(30), theme.danger),
        Intent::Success => (theme.success.with_alpha(30), theme.success),
        Intent::Warning => (theme.warning.with_alpha(30), theme.warning),
    }
}

pub struct Banner {
    id: WidgetId,
    message: String,
    intent: Intent,
    dismissible: bool,
    bounds: Rect,
    close: Rect,
    hover_close: bool,
    on_dismiss: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Banner {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            message: message.into(),
            intent: Intent::Neutral,
            dismissible: true,
            bounds: Rect::ZERO,
            close: Rect::ZERO,
            hover_close: false,
            on_dismiss: None,
        }
    }

    /// Semantic color intent.
    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }

    pub fn on_dismiss(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(f));
        self
    }
}

impl Widget for Banner {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(600.0);
        let size = constraints.constrain(Size::new(w, 36.0));
        self.bounds = Rect::new(cx.origin, size);
        self.close = Rect::from_xywh(
            self.bounds.right() - 28.0,
            self.bounds.top() + 6.0,
            20.0,
            20.0,
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let (bg, fg) = intent_colors(self.intent, theme);
        painter.fill_rect(self.bounds, bg);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 10.0),
            TextRun::new(&self.message, 0.95),
            fg,
        );
        if self.dismissible {
            painter.text(
                Point::new(self.close.left() + 5.0, self.close.top() + 2.0),
                TextRun::new("*", 1.1),
                theme.fg_muted,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover_close = self.close.contains(*pos);
                if self.hover_close {
                    cx.cursor = Cursor::Pointer;
                }
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.dismissible && self.close.contains(*pos) => {
                if let Some(cb) = self.on_dismiss.as_mut() {
                    cb(cx);
                }
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub struct Callout {
    id: WidgetId,
    title: String,
    body: String,
    intent: Intent,
    bounds: Rect,
}

impl Callout {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            body: body.into(),
            intent: Intent::Accent,
            bounds: Rect::ZERO,
        }
    }

    /// Semantic color intent.
    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }
}

impl Widget for Callout {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(320.0);
        let size = constraints.constrain(Size::new(w, 64.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let (bg, fg) = intent_colors(self.intent, theme);
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 8.0),
            TextRun::new(&self.title, 1.0),
            fg,
        );
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 28.0),
            TextRun::new(&self.body, 0.9),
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

/// Compact inline notification row.
pub struct InlineAlert {
    id: WidgetId,
    message: String,
    intent: Intent,
    bounds: Rect,
}

impl InlineAlert {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            message: message.into(),
            intent: Intent::Warning,
            bounds: Rect::ZERO,
        }
    }

    /// Semantic color intent.
    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }
}

impl Widget for InlineAlert {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width.min(400.0), 24.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let (_, fg) = intent_colors(self.intent, theme);
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top() + 4.0),
            TextRun::new(&self.message, 0.9),
            fg,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}
