use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

pub struct NavItem {
    id: WidgetId,
    label: String,
    selected: bool,
    bounds: Rect,
    hover: bool,
    on_activate: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl NavItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            label: label.into(),
            selected: false,
            bounds: Rect::ZERO,
            hover: false,
            on_activate: None,
        }
    }

    pub fn selected(mut self, sel: bool) -> Self {
        self.selected = sel;
        self
    }

    pub fn on_activate(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    pub fn set_selected(&mut self, sel: bool) {
        self.selected = sel;
    }
}

impl Widget for NavItem {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width.min(240.0), 32.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if self.selected {
            painter.fill_rect(self.bounds, theme.control_active);
        } else if self.hover {
            painter.fill_rect(self.bounds, theme.control_hover);
        }
        if self.selected {
            painter.fill_rect(
                Rect::from_xywh(
                    self.bounds.left(),
                    self.bounds.top(),
                    3.0,
                    self.bounds.height(),
                ),
                theme.accent,
            );
        }
        painter.text(
            Point::new(self.bounds.left() + 12.0, self.bounds.top() + 8.0),
            TextRun::new(&self.label, 0.95),
            if self.selected {
                theme.foreground
            } else {
                theme.fg_muted
            },
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover = self.bounds.contains(*pos);
                if self.hover {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.bounds.contains(*pos) => {
                if let Some(cb) = self.on_activate.as_mut() {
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

/// Vertical list of navigation items. Labels only; compose other child widgets through layout elsewhere.
pub struct NavList {
    id: WidgetId,
    items: Vec<NavItem>,
    bounds: Rect,
    gap: f32,
}

impl NavList {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            items: Vec::new(),
            bounds: Rect::ZERO,
            gap: 2.0,
        }
    }

    pub fn item(mut self, item: NavItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn add(&mut self, item: NavItem) {
        self.items.push(item);
    }
}

impl Default for NavList {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for NavList {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = constraints.max_width.min(220.0);
        let mut y = cx.origin.y;
        for item in self.items.iter_mut() {
            let mut child_cx = cx.child(Point::new(cx.origin.x, y));
            let s = item.layout(&mut child_cx, Constraints::loose(Size::new(w, 32.0)));
            y += s.height + self.gap;
        }
        let h = (y - cx.origin.y).max(32.0);
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        for item in &self.items {
            item.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        for item in self.items.iter_mut().rev() {
            if item.event(cx, event) == EventResult::Handled {
                return EventResult::Handled;
            }
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

/// Sidebar chrome around a navigation-list widget.
pub struct Sidebar {
    id: WidgetId,
    width: f32,
    child: Option<Box<dyn Widget>>,
    bounds: Rect,
}

impl Sidebar {
    pub fn new(width: f32) -> Self {
        Self {
            id: next_id(),
            width,
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Widget for Sidebar {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = Constraints::finite_max(constraints.max_height, 600.0);
        let size = constraints.constrain(Size::new(self.width, h));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(Point::new(cx.origin.x + 4.0, cx.origin.y + 8.0));
            child.layout(
                &mut child_cx,
                Constraints::loose(Size::new(self.width - 8.0, h - 16.0)),
            );
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        if let Some(child) = &self.child {
            child.paint(cx, painter);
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
}
