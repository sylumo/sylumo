use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::{Cursor, Intent};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

fn intent_colors(intent: Intent, theme: &sylumo_core::style::Theme) -> (Color, Color) {
    match intent {
        Intent::Neutral => (theme.control, theme.foreground),
        Intent::Accent => (theme.accent, theme.accent_fg),
        Intent::Danger => (theme.danger, theme.danger_fg),
        Intent::Success => (theme.success, theme.foreground),
        Intent::Warning => (theme.warning, theme.foreground),
    }
}

pub struct Badge {
    id: WidgetId,
    text: String,
    intent: Intent,
    bounds: Rect,
}

impl Badge {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            intent: Intent::Neutral,
            bounds: Rect::ZERO,
        }
    }

    /// Semantic color intent.
    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }
}

impl Widget for Badge {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.85);
        let pad_x = cx.theme.spacing(0.75);
        let pad_y = cx.theme.spacing(0.35);
        let size = constraints.constrain(Size::new(
            text.width + pad_x * 2.0,
            text.height + pad_y * 2.0,
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let (bg, fg) = intent_colors(self.intent, theme);
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.85);
        let tx = self.bounds.left() + (self.bounds.width() - text.width) / 2.0;
        let ty = self.bounds.top() + (self.bounds.height() - text.height) / 2.0;
        painter.text(Point::new(tx, ty), TextRun::new(&self.text, 0.85), fg);
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Status, self.text.clone()))
    }
}

pub struct Tag {
    id: WidgetId,
    text: String,
    bounds: Rect,
}

impl Tag {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Tag {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.9);
        let pad_x = cx.theme.spacing(0.75);
        let size = constraints.constrain(Size::new(
            text.width + pad_x * 2.0,
            text.height + cx.theme.spacing(0.5),
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, theme.radius.value, theme.control);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.9);
        let tx = self.bounds.left() + (self.bounds.width() - text.width) / 2.0;
        let ty = self.bounds.top() + (self.bounds.height() - text.height) / 2.0;
        painter.text(
            Point::new(tx, ty),
            TextRun::new(&self.text, 0.9),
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
        Some(Semantics::new(Role::Status, self.text.clone()))
    }
}

pub struct Chip {
    id: WidgetId,
    text: String,
    bounds: Rect,
    hovered: bool,
    on_remove: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Chip {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            text: text.into(),
            bounds: Rect::ZERO,
            hovered: false,
            on_remove: None,
        }
    }

    pub fn on_remove(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_remove = Some(Box::new(f));
        self
    }
}

impl Widget for Chip {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.9);
        let pad_x = cx.theme.spacing(1.0);
        let close = 16.0;
        let size = constraints.constrain(Size::new(
            text.width + pad_x * 2.0 + close,
            text.height.max(close) + cx.theme.spacing(0.35),
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = if self.hovered {
            theme.control_hover
        } else {
            theme.control
        };
        painter.fill_rounded_rect(self.bounds, theme.radius.value, bg);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        let font = Font::new();
        let text = font.measure_line(&self.text, 0.9);
        let ty = self.bounds.top() + (self.bounds.height() - text.height) / 2.0;
        painter.text(
            Point::new(self.bounds.left() + theme.spacing(0.75), ty),
            TextRun::new(&self.text, 0.9),
            theme.foreground,
        );
        let close = Rect::from_xywh(
            self.bounds.right() - 18.0,
            self.bounds.top() + (self.bounds.height() - 12.0) / 2.0,
            12.0,
            12.0,
        );
        painter.line(close.top_left_pt(), close.bottom_right_pt(), theme.fg_muted);
        painter.line(close.top_right_pt(), close.bottom_left_pt(), theme.fg_muted);
        let _ = font;
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                let inside = hit(self.bounds, cx, self.id, *pos);
                if inside != self.hovered {
                    self.hovered = inside;
                    cx.request_redraw();
                }
                if inside {
                    cx.cursor = Cursor::Pointer;
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                if let Some(cb) = self.on_remove.as_mut() {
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

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Status, self.text.clone()))
    }
}

trait ChipRect {
    fn top_left_pt(self) -> Point;
    fn top_right_pt(self) -> Point;
    fn bottom_left_pt(self) -> Point;
    fn bottom_right_pt(self) -> Point;
}

impl ChipRect for Rect {
    fn top_left_pt(self) -> Point {
        Point::new(self.left(), self.top())
    }
    fn top_right_pt(self) -> Point {
        Point::new(self.right(), self.top())
    }
    fn bottom_left_pt(self) -> Point {
        Point::new(self.left(), self.bottom())
    }
    fn bottom_right_pt(self) -> Point {
        Point::new(self.right(), self.bottom())
    }
}
