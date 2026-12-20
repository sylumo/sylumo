//! Bottom navigation bar for phone-width layouts.

use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use crate::widget::icon::{IconName, paint_icon};
use crate::widget::semantics::{Role, Semantics};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

/// One destination in a [`BottomNav`].
#[derive(Clone)]
pub struct BottomNavItem {
    pub label: String,
    pub icon: IconName,
}

impl BottomNavItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: IconName::None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }
}

/// Three to five destinations along the bottom edge.
pub struct BottomNav {
    id: WidgetId,
    items: Vec<BottomNavItem>,
    selected: usize,
    bounds: Rect,
    item_rects: Vec<Rect>,
    on_select: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl BottomNav {
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::from_items(items.into_iter().map(BottomNavItem::new))
    }

    pub fn from_items(items: impl IntoIterator<Item = BottomNavItem>) -> Self {
        Self {
            id: next_id(),
            items: items.into_iter().collect(),
            selected: 0,
            bounds: Rect::ZERO,
            item_rects: Vec::new(),
            on_select: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn on_select(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn index(&self) -> usize {
        self.selected
    }

    /// Sets the highlighted destination without firing [`BottomNav::on_select`].
    pub fn set_index(&mut self, index: usize) {
        if index < self.items.len() {
            self.selected = index;
        }
    }

    fn select(&mut self, index: usize, cx: &mut EventCx<'_>) {
        if index < self.items.len() && index != self.selected {
            self.selected = index;
            if let Some(cb) = self.on_select.as_mut() {
                cb(index, cx);
            }
            cx.request_redraw();
        }
    }
}

impl Widget for BottomNav {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = cx
            .theme
            .control_height(sylumo_core::style::ControlSize::Lg)
            .max(56.0);
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            320.0
        };
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.item_rects.clear();
        let n = self.items.len().max(1) as f32;
        let iw = size.width / n;
        for i in 0..self.items.len() {
            self.item_rects.push(Rect::from_xywh(
                cx.origin.x + i as f32 * iw,
                cx.origin.y,
                iw,
                size.height,
            ));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        painter.fill_rect(self.bounds, theme.bg_elevated);
        painter.line(
            Point::new(self.bounds.left(), self.bounds.top()),
            Point::new(self.bounds.right(), self.bounds.top()),
            theme.border,
        );
        let font = Font::new();
        for (i, item) in self.items.iter().enumerate() {
            let Some(rect) = self.item_rects.get(i) else {
                continue;
            };
            let color = if i == self.selected {
                theme.accent
            } else {
                theme.fg_muted
            };
            let metrics = font.measure_line(&item.label, 0.9);
            let has_icon = item.icon != IconName::None;
            let icon_size = 20.0;
            let block_h = if has_icon {
                icon_size + 4.0 + metrics.height
            } else {
                metrics.height
            };
            let top = rect.top() + ((rect.height() - block_h) / 2.0).max(4.0);
            if has_icon {
                let ix = rect.left() + ((rect.width() - icon_size) / 2.0).max(4.0);
                paint_icon(
                    painter,
                    item.icon,
                    Rect::from_xywh(ix, top, icon_size, icon_size),
                    color,
                );
            }
            let x = rect.left() + ((rect.width() - metrics.width) / 2.0).max(4.0);
            let y = if has_icon { top + icon_size + 4.0 } else { top };
            painter.text(Point::new(x, y), TextRun::new(&item.label, 0.9), color);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.item_rects.iter().position(|r| r.contains(*pos)) {
                    self.select(i, cx);
                    return EventResult::Handled;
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
        let label = self
            .items
            .get(self.selected)
            .map(|i| i.label.clone())
            .unwrap_or_else(|| "nav".into());
        Some(Semantics::new(Role::Navigation, label))
    }
}
