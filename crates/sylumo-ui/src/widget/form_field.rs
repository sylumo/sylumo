//! Form-field wrapper: label, help, and error.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Wrap a control with a label, help text, and error text.
pub struct FormField {
    id: WidgetId,
    label: String,
    help: String,
    error: String,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl FormField {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            help: String::new(),
            error: String::new(),
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn help(mut self, text: impl Into<String>) -> Self {
        self.help = text.into();
        self
    }

    pub fn error(mut self, text: impl Into<String>) -> Self {
        self.error = text.into();
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }

    pub fn set_error(&mut self, text: impl Into<String>) {
        self.error = text.into();
    }
}

impl Widget for FormField {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let label_h = 18.0;
        let gap = 4.0;
        let mut meta_h = 0.0;
        if !self.help.is_empty() {
            meta_h += 14.0;
        }
        if !self.error.is_empty() {
            meta_h += 14.0;
        }
        let inner_max = (constraints.max_height - label_h - gap - meta_h).max(0.0);
        let inner_c = Constraints {
            max_height: inner_max,
            // Parent minimum (tight) heights include our label and meta; do not pass them down.
            min_height: constraints.min_height.min(inner_max),
            ..constraints
        };
        let mut child_h = 32.0;
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            child_h = child.layout(&mut probe, inner_c).height;
        }
        let w = constraints.max_width.min(400.0);
        let total = label_h + gap + child_h + if meta_h > 0.0 { gap + meta_h } else { 0.0 };
        let size = constraints.constrain(Size::new(w, total));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let oy = cx.origin.y + label_h + gap;
            let mut child_cx = cx.child(Point::new(cx.origin.x, oy));
            child.layout(&mut child_cx, Constraints::loose(Size::new(w, child_h)));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.text(
            Point::new(self.bounds.left(), self.bounds.top()),
            TextRun::new(&self.label, 0.95),
            theme.foreground,
        );
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
        let mut y = self.bounds.bottom() - 14.0;
        if !self.error.is_empty() {
            painter.text(
                Point::new(self.bounds.left(), y),
                TextRun::new(&self.error, 0.85),
                theme.danger,
            );
            y -= 14.0;
        }
        if !self.help.is_empty() {
            painter.text(
                Point::new(self.bounds.left(), y),
                TextRun::new(&self.help, 0.85),
                theme.fg_muted,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
