//! Overlay host for popovers, menus, tooltips, and toasts above the root.
//!
//! `OverlayHost` is a normal [`Widget`]. Use it as the window root to stack extra widgets over the application tree. Overlays paint last and receive events first.
//! Built-in widgets such as `Select`, `MenuBar`, `Tooltip`, and `Dialog` still paint their popups inline by expanding their `bounds()`, so they do not require this host.
//! The host is for application-level layers and is not yet wired into `Application` pointer-capture or z-order tracking.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::{BoxedWidget, Widget, next_id};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

pub struct OverlayEntry {
    pub id: WidgetId,
    pub child: BoxedWidget,
    /// Optional anchor used for positioning hints.
    pub anchor: Option<Rect>,
}

/// Host that paints overlays after the main tree.
pub struct OverlayHost {
    id: WidgetId,
    root: Option<BoxedWidget>,
    overlays: Vec<OverlayEntry>,
    bounds: Rect,
}

impl OverlayHost {
    pub fn new(root: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            root: Some(Box::new(root)),
            overlays: Vec::new(),
            bounds: Rect::ZERO,
        }
    }

    pub fn push(&mut self, child: impl Widget + 'static, anchor: Option<Rect>) -> WidgetId {
        let id = next_id();
        self.overlays.push(OverlayEntry {
            id,
            child: Box::new(child),
            anchor,
        });
        id
    }

    pub fn remove(&mut self, id: WidgetId) {
        self.overlays.retain(|o| o.id != id);
    }

    pub fn clear_overlays(&mut self) {
        self.overlays.clear();
    }

    pub fn len(&self) -> usize {
        self.overlays.len()
    }

    pub fn is_empty(&self) -> bool {
        self.overlays.is_empty()
    }

    pub fn root_mut(&mut self) -> Option<&mut BoxedWidget> {
        self.root.as_mut()
    }
}

impl Widget for OverlayHost {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(root) = self.root.as_mut() {
            let mut child_cx = cx.child(cx.origin);
            let _ = root.layout(&mut child_cx, Constraints::tight(size));
        }
        for entry in &mut self.overlays {
            let origin = entry
                .anchor
                .map(|a| Point::new(a.left(), a.bottom()))
                .unwrap_or(cx.origin);
            let mut ocx = cx.child(origin);
            let _ = entry.child.layout(
                &mut ocx,
                Constraints::loose(Size::new(size.width, size.height)),
            );
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(root) = &self.root {
            root.paint(cx, painter);
        }
        for entry in &self.overlays {
            entry.child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        for entry in self.overlays.iter_mut().rev() {
            let r = entry.child.event(cx, event);
            if r == EventResult::Handled {
                return EventResult::Handled;
            }
        }
        if matches!(event, Event::Back) && !self.overlays.is_empty() {
            self.overlays.pop();
            cx.request_redraw();
            return EventResult::Handled;
        }
        if let Some(root) = self.root.as_mut() {
            return root.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        let mut out: Vec<&dyn Widget> = Vec::new();
        if let Some(root) = &self.root {
            out.push(root.as_ref());
        }
        out.extend(self.overlays.iter().map(|o| o.child.as_ref()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Event, EventCx, EventResult};
    use crate::widget::ColoredBox;
    use std::cell::Cell;
    use std::rc::Rc;
    use sylumo_core::color::Color;
    use sylumo_core::style::Theme;

    /// Overlay that records whether it received an event and can swallow it.
    struct Probe {
        id: WidgetId,
        seen: Rc<Cell<u32>>,
        swallow: bool,
        bounds: Rect,
    }

    impl Widget for Probe {
        fn id(&self) -> WidgetId {
            self.id
        }
        fn layout(&mut self, cx: &mut LayoutCx<'_>, c: Constraints) -> Size {
            let s = c.constrain(Size::new(10.0, 10.0));
            self.bounds = Rect::new(cx.origin, s);
            s
        }
        fn paint(&self, _cx: &PaintCx<'_>, p: &mut Painter) {
            p.fill_rect(self.bounds, Color::from_rgb(0, 255, 0));
        }
        fn event(&mut self, _cx: &mut EventCx<'_>, _e: &Event) -> EventResult {
            self.seen.set(self.seen.get() + 1);
            if self.swallow {
                EventResult::Handled
            } else {
                EventResult::Ignored
            }
        }
        fn bounds(&self) -> Rect {
            self.bounds
        }
    }

    #[test]
    fn overlays_paint_after_root_and_get_events_first() {
        let seen = Rc::new(Cell::new(0));
        let mut host = OverlayHost::new(ColoredBox::new(Color::from_rgb(255, 0, 0)));
        let id = host.push(
            Probe {
                id: next_id(),
                seen: seen.clone(),
                swallow: true,
                bounds: Rect::ZERO,
            },
            None,
        );
        assert_eq!(host.len(), 1);
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        host.layout(&mut lcx, Constraints::tight(Size::new(40.0, 40.0)));
        let mut painter = Painter::new();
        host.paint(
            &PaintCx {
                theme: &theme,
                focus: None,
                scale: 1.0,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            },
            &mut painter,
        );
        assert_eq!(painter.commands().len(), 2);
        assert_eq!(host.child_widgets().len(), 2);

        let mut f = Vec::new();
        let mut ecx = EventCx::new(&mut f);
        assert_eq!(
            host.event(&mut ecx, &Event::RedrawRequested),
            EventResult::Handled
        );
        assert_eq!(seen.get(), 1);
        host.remove(id);
        assert!(host.is_empty());
        assert_eq!(
            host.event(&mut ecx, &Event::RedrawRequested),
            EventResult::Ignored
        );
    }
}
