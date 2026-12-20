//! Side drawer overlay for phone and compact layouts.

use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Left-edge drawer with a dismissible scrim.
pub struct Drawer {
    id: WidgetId,
    open: bool,
    width: f32,
    panel: Option<BoxedWidget>,
    bounds: Rect,
    panel_rect: Rect,
    on_close: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl Drawer {
    pub fn new(panel: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            open: false,
            width: 280.0,
            panel: Some(Box::new(panel)),
            bounds: Rect::ZERO,
            panel_rect: Rect::ZERO,
            on_close: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(160.0);
        self
    }

    pub fn on_close(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    fn close(&mut self, cx: &mut EventCx<'_>) {
        if !self.open {
            return;
        }
        self.open = false;
        if let Some(cb) = self.on_close.as_mut() {
            cb(cx);
        }
        cx.request_redraw();
    }
}

impl Widget for Drawer {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            if constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                320.0
            },
            if constraints.max_height.is_finite() {
                constraints.max_height
            } else {
                480.0
            },
        ));
        self.bounds = Rect::new(cx.origin, size);
        let w = self.width.min(size.width);
        self.panel_rect = Rect::from_xywh(cx.origin.x, cx.origin.y, w, size.height);
        if let Some(panel) = self.panel.as_mut() {
            let mut child_cx = cx.child(Point::new(self.panel_rect.left(), self.panel_rect.top()));
            let _ = panel.layout(&mut child_cx, Constraints::tight(self.panel_rect.size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if !self.open {
            return;
        }
        painter.fill_rect(self.bounds, Color::from_rgba(0, 0, 0, 120));
        painter.fill_rect(self.panel_rect, cx.theme.bg_elevated);
        painter.line(
            Point::new(self.panel_rect.right(), self.panel_rect.top()),
            Point::new(self.panel_rect.right(), self.panel_rect.bottom()),
            cx.theme.border,
        );
        if let Some(panel) = &self.panel {
            panel.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.open {
            return EventResult::Ignored;
        }
        match event {
            Event::Back
            | Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } => {
                self.close(cx);
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.panel_rect.contains(*pos) {
                    if let Some(panel) = self.panel.as_mut() {
                        return panel.event(cx, event);
                    }
                    return EventResult::Handled;
                }
                if self.bounds.contains(*pos) {
                    self.close(cx);
                    return EventResult::Handled;
                }
                EventResult::Ignored
            }
            other => {
                if let Some(panel) = self.panel.as_mut() {
                    let result = panel.event(cx, other);
                    if result == EventResult::Handled {
                        return result;
                    }
                }
                match other {
                    Event::PointerMove { pos, .. } | Event::PointerUp { pos, .. }
                        if self.bounds.contains(*pos) =>
                    {
                        EventResult::Handled
                    }
                    _ => EventResult::Ignored,
                }
            }
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        self.open.then(|| Semantics::new(Role::Dialog, "drawer"))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        if self.open {
            self.panel.iter().map(|p| p.as_ref()).collect()
        } else {
            Vec::new()
        }
    }
}
