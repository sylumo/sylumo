//! Persistent notification center, as opposed to ephemeral toasts.

use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

#[derive(Clone)]
pub struct Notification {
    pub title: String,
    pub body: String,
    pub id: u64,
}

impl Notification {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            title: title.into(),
            body: body.into(),
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }
}

/// Notification stack shown at the top right.
pub struct NotificationCenter {
    id: WidgetId,
    items: Vec<Notification>,
    bounds: Rect,
    item_rects: Vec<(u64, Rect)>,
    open: bool,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            items: Vec::new(),
            bounds: Rect::ZERO,
            item_rects: Vec::new(),
            open: true,
        }
    }

    pub fn push(&mut self, n: Notification) {
        self.items.push(n);
        if self.items.len() > 20 {
            self.items.remove(0);
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|n| n.id != id);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
}

impl Default for NotificationCenter {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for NotificationCenter {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        self.item_rects.clear();
        if !self.open {
            return size;
        }
        let card_w = 280.0_f32.min(size.width - 16.0);
        let mut y = cx.origin.y + 12.0;
        for n in self.items.iter().rev().take(8) {
            let h = 56.0;
            let r = Rect::from_xywh(cx.origin.x + size.width - card_w - 12.0, y, card_w, h);
            self.item_rects.push((n.id, r));
            y += h + 8.0;
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if !self.open {
            return;
        }
        let theme = cx.theme;
        for (i, (id, r)) in self.item_rects.iter().enumerate() {
            let n = self
                .items
                .iter()
                .rev()
                .take(8)
                .nth(i)
                .filter(|n| n.id == *id);
            let Some(n) = n else { continue };
            painter.fill_rounded_rect(*r, theme.radius.value, theme.bg_elevated);
            painter.stroke_rect(*r, theme.border, theme.border_width);
            painter.text(
                Point::new(r.left() + 10.0, r.top() + 8.0),
                TextRun::new(&n.title, 1.0),
                theme.foreground,
            );
            painter.text(
                Point::new(r.left() + 10.0, r.top() + 28.0),
                TextRun::new(&n.body, 0.9),
                theme.fg_muted,
            );
            painter.text(
                Point::new(r.right() - 18.0, r.top() + 6.0),
                TextRun::new("*", 1.0),
                theme.fg_muted,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                if self.item_rects.iter().any(|(_, r)| r.contains(*pos)) {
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
            } => {
                for (id, r) in &self.item_rects {
                    if r.contains(*pos) && pos.x > r.right() - 24.0 {
                        let id = *id;
                        self.dismiss(id);
                        cx.request_redraw();
                        return EventResult::Handled;
                    }
                }
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Status, "notifications"))
    }
}
