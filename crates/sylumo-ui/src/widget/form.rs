//! Form container: Enter submits, optional error summary, and a disableable fieldset.

use crate::event::{Event, EventCx, EventResult, KeyCode};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Form that wraps fields, with an optional error summary and submit handling.
pub struct Form {
    id: WidgetId,
    children: Vec<BoxedWidget>,
    errors: Vec<String>,
    disabled: bool,
    bounds: Rect,
    on_submit: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Form {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            children: Vec::new(),
            errors: Vec::new(),
            disabled: false,
            bounds: Rect::ZERO,
            on_submit: None,
        }
    }

    pub fn child(mut self, w: impl Widget + 'static) -> Self {
        self.children.push(Box::new(w));
        self
    }

    pub fn errors(mut self, errors: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.errors = errors.into_iter().map(|e| e.into()).collect();
        self
    }

    pub fn set_errors(&mut self, errors: impl IntoIterator<Item = impl Into<String>>) {
        self.errors = errors.into_iter().map(|e| e.into()).collect();
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn on_submit(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Form {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let pad = Insets::all(cx.theme.spacing(1.0));
        let max_w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            360.0
        };
        let inner_w = (max_w - pad.horizontal()).max(80.0);
        let mut y = cx.origin.y + pad.top;
        if !self.errors.is_empty() {
            y += 8.0 + self.errors.len() as f32 * 18.0;
        }
        let gap = cx.theme.spacing(1.0);
        for child in &mut self.children {
            let mut ccx = cx.child(Point::new(cx.origin.x + pad.left, y));
            let sz = child.layout(
                &mut ccx,
                Constraints::loose(Size::new(inner_w, constraints.max_height)),
            );
            y += sz.height + gap;
        }
        let h = (y - cx.origin.y + pad.bottom).max(40.0);
        let size = constraints.constrain(Size::new(max_w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if self.disabled {
            painter.fill_rect(self.bounds, theme.control_disabled.with_alpha(80));
        }
        let mut y = self.bounds.top() + 8.0;
        for err in &self.errors {
            painter.text(
                Point::new(self.bounds.left() + 8.0, y),
                TextRun::new(err, 0.9),
                theme.danger,
            );
            y += 18.0;
        }
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.disabled {
            return EventResult::Ignored;
        }
        if let Event::KeyDown {
            key: KeyCode::Enter,
            ..
        } = event
            && let Some(cb) = self.on_submit.as_mut()
        {
            cb(cx);
            return EventResult::Handled;
        }
        let mut result = EventResult::Ignored;
        for child in &mut self.children {
            result = result.or(child.event(cx, event));
        }
        result
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}
