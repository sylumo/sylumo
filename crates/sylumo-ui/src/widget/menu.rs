use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

#[derive(Clone)]
pub struct MenuItem {
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
}

impl MenuItem {
    pub fn action(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            separator: false,
        }
    }

    pub fn sep() -> Self {
        Self {
            label: String::new(),
            enabled: false,
            separator: true,
        }
    }

    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

pub struct Menu {
    id: WidgetId,
    items: Vec<MenuItem>,
    open: bool,
    anchor: Point,
    bounds: Rect,
    item_rects: Vec<Rect>,
    hover: Option<usize>,
    on_select: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl Menu {
    pub fn new(items: Vec<MenuItem>) -> Self {
        Self {
            id: next_id(),
            items,
            open: false,
            anchor: Point::ZERO,
            bounds: Rect::ZERO,
            item_rects: Vec::new(),
            hover: None,
            on_select: None,
        }
    }

    pub fn open_at(&mut self, pos: Point) {
        self.open = true;
        self.anchor = pos;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.hover = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    fn select(&mut self, index: usize, cx: &mut EventCx<'_>) {
        if self
            .items
            .get(index)
            .is_some_and(|i| i.enabled && !i.separator)
        {
            if let Some(cb) = self.on_select.as_mut() {
                cb(index, cx);
            }
            self.close();
            cx.request_redraw();
        }
    }
}

impl Widget for Menu {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let pass = constraints.constrain(Size::new(
            constraints.max_width.min(10_000.0),
            constraints.max_height.min(10_000.0),
        ));
        if !self.open {
            self.bounds = Rect::ZERO;
            self.item_rects.clear();
            return pass;
        }
        let font = Font::new();
        let row_h = 22.0;
        let pad_x = 12.0;
        let mut width = 80.0_f32;
        for item in &self.items {
            if !item.separator {
                width = width.max(font.measure_line(&item.label, 1.0).width + pad_x * 2.0);
            }
        }
        let height = self.items.len() as f32 * row_h;
        let mut x = self.anchor.x;
        let mut y = self.anchor.y;
        if x + width > pass.width {
            x = (pass.width - width).max(0.0);
        }
        if y + height > pass.height {
            y = (pass.height - height).max(0.0);
        }
        self.bounds = Rect::from_xywh(x, y, width, height);
        self.item_rects.clear();
        for i in 0..self.items.len() {
            self.item_rects
                .push(Rect::from_xywh(x, y + i as f32 * row_h, width, row_h));
        }
        let _ = cx;
        pass
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if !self.open {
            return;
        }
        let theme = cx.theme;
        painter.fill_rounded_rect(self.bounds, 4.0, theme.bg_elevated);
        painter.stroke_rect(self.bounds, theme.fg_muted, 1.0);
        for (i, item) in self.items.iter().enumerate() {
            let r = self.item_rects[i];
            if item.separator {
                painter.fill_rect(
                    Rect::from_xywh(
                        r.left() + 4.0,
                        r.top() + r.height() / 2.0,
                        r.width() - 8.0,
                        1.0,
                    ),
                    theme.fg_muted.with_alpha(100),
                );
                continue;
            }
            if self.hover == Some(i) && item.enabled {
                painter.fill_rect(r, theme.accent.with_alpha(40));
            }
            let color = if item.enabled {
                theme.foreground
            } else {
                theme.fg_muted
            };
            painter.text(
                Point::new(r.left() + 12.0, r.top() + 6.0),
                TextRun::new(&item.label, 1.0),
                color,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.open {
            return EventResult::Ignored;
        }
        match event {
            Event::KeyDown {
                key: KeyCode::Escape,
                ..
            } => {
                self.close();
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                let mut h = None;
                for (i, r) in self.item_rects.iter().enumerate() {
                    if r.contains(*pos) && !self.items[i].separator {
                        h = Some(i);
                        cx.cursor = Cursor::Pointer;
                        break;
                    }
                }
                if h != self.hover {
                    self.hover = h;
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.item_rects.iter().position(|r| r.contains(*pos)) {
                    self.select(i, cx);
                } else {
                    self.close();
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::PointerDown {
                button: MouseButton::Right,
                ..
            } => {
                self.close();
                cx.request_redraw();
                EventResult::Handled
            }
            _ => EventResult::Handled,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Menu, "menu"))
    }
}

/// Context menu helper that opens on right-click over a child widget.
pub struct ContextMenu {
    id: WidgetId,
    child: Option<crate::widget::BoxedWidget>,
    menu: Menu,
    bounds: Rect,
}

impl ContextMenu {
    pub fn new(child: impl Widget + 'static, items: Vec<MenuItem>) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            menu: Menu::new(items),
            bounds: Rect::ZERO,
        }
    }

    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.menu = self.menu.on_select(f);
        self
    }

    pub fn menu_mut(&mut self) -> &mut Menu {
        &mut self.menu
    }
}

impl Widget for ContextMenu {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = if let Some(child) = self.child.as_mut() {
            child.layout(cx, constraints)
        } else {
            constraints.constrain(Size::ZERO)
        };
        self.bounds = Rect::new(cx.origin, size);
        let _ = self.menu.layout(
            cx,
            Constraints::tight(Size::new(
                constraints.max_width.min(10_000.0),
                constraints.max_height.min(10_000.0),
            )),
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
        self.menu.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.menu.is_open() {
            return self.menu.event(cx, event);
        }
        if let Event::PointerDown {
            pos,
            button: MouseButton::Right,
            ..
        } = event
            && self.bounds.contains(*pos)
        {
            self.menu.open_at(*pos);
            cx.request_redraw();
            return EventResult::Handled;
        }
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Menu, "context-menu"))
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}
