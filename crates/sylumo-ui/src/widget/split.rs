use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget, hit};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Split pane with a draggable divider.
pub struct SplitPane {
    id: WidgetId,
    ratio: f32,
    min_ratio: f32,
    max_ratio: f32,
    divider: f32,
    vertical: bool,
    first: Option<BoxedWidget>,
    second: Option<BoxedWidget>,
    bounds: Rect,
    drag: Option<f32>,
    div_rect: Rect,
    on_ratio_change: Option<Box<dyn FnMut(f32, &mut EventCx<'_>)>>,
}

impl SplitPane {
    /// Horizontal split (left | right).
    pub fn horizontal(first: impl Widget + 'static, second: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            ratio: 0.5,
            min_ratio: 0.15,
            max_ratio: 0.85,
            divider: 5.0,
            vertical: false,
            first: Some(Box::new(first)),
            second: Some(Box::new(second)),
            bounds: Rect::ZERO,
            drag: None,
            div_rect: Rect::ZERO,
            on_ratio_change: None,
        }
    }

    /// Vertical split (top / bottom).
    pub fn vertical(first: impl Widget + 'static, second: impl Widget + 'static) -> Self {
        let mut s = Self::horizontal(first, second);
        s.vertical = true;
        s
    }

    /// Initial ratio of the first pane in `0-1`.
    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio.clamp(self.min_ratio, self.max_ratio);
        self
    }

    /// Restore a previously saved ratio.
    /// `None` leaves the current ratio, so `restore_ratio(load_from_settings())` is safe.
    pub fn restore_ratio(self, saved: Option<f32>) -> Self {
        match saved {
            Some(r) if r.is_finite() => self.ratio(r),
            _ => self,
        }
    }

    /// Current ratio of the first pane, already clamped to the allowed range. Read this to persist the user's layout.
    pub fn persisted_ratio(&self) -> f32 {
        self.ratio
    }

    /// Set the ratio programmatically. The value is clamped; non-finite values are ignored.
    pub fn set_persisted_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.ratio = ratio.clamp(self.min_ratio, self.max_ratio);
        }
    }

    pub fn ratio_limits(mut self, min: f32, max: f32) -> Self {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        self.min_ratio = lo.clamp(0.0, 1.0);
        self.max_ratio = hi.clamp(0.0, 1.0);
        self.ratio = self.ratio.clamp(self.min_ratio, self.max_ratio);
        self
    }

    /// Called with the new ratio when a divider drag finishes. Use this to persist the ratio in settings.
    pub fn on_ratio_change(mut self, f: impl FnMut(f32, &mut EventCx<'_>) + 'static) -> Self {
        self.on_ratio_change = Some(Box::new(f));
        self
    }
}

impl Widget for SplitPane {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            Constraints::finite_max(constraints.max_width, 800.0),
            Constraints::finite_max(constraints.max_height, 600.0),
        ));
        self.bounds = Rect::new(cx.origin, size);
        let r = self.ratio.clamp(self.min_ratio, self.max_ratio);
        if self.vertical {
            let h1 = (size.height - self.divider) * r;
            let y2 = cx.origin.y + h1 + self.divider;
            self.div_rect =
                Rect::from_xywh(cx.origin.x, cx.origin.y + h1, size.width, self.divider);
            if let Some(c) = self.first.as_mut() {
                let mut ccx = cx.child(cx.origin);
                c.layout(&mut ccx, Constraints::tight(Size::new(size.width, h1)));
            }
            if let Some(c) = self.second.as_mut() {
                let mut ccx = cx.child(Point::new(cx.origin.x, y2));
                c.layout(
                    &mut ccx,
                    Constraints::tight(Size::new(size.width, size.height - h1 - self.divider)),
                );
            }
        } else {
            let w1 = (size.width - self.divider) * r;
            let x2 = cx.origin.x + w1 + self.divider;
            self.div_rect =
                Rect::from_xywh(cx.origin.x + w1, cx.origin.y, self.divider, size.height);
            if let Some(c) = self.first.as_mut() {
                let mut ccx = cx.child(cx.origin);
                c.layout(&mut ccx, Constraints::tight(Size::new(w1, size.height)));
            }
            if let Some(c) = self.second.as_mut() {
                let mut ccx = cx.child(Point::new(x2, cx.origin.y));
                c.layout(
                    &mut ccx,
                    Constraints::tight(Size::new(size.width - w1 - self.divider, size.height)),
                );
            }
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if let Some(c) = &self.first {
            c.paint(cx, painter);
        }
        if let Some(c) = &self.second {
            c.paint(cx, painter);
        }
        painter.fill_rect(self.div_rect, theme.background);
        if self.vertical {
            let y = self.div_rect.top() + self.div_rect.height() / 2.0;
            painter.line(
                Point::new(self.div_rect.left(), y),
                Point::new(self.div_rect.right(), y),
                theme.border,
            );
        } else {
            let x = self.div_rect.left() + self.div_rect.width() / 2.0;
            painter.line(
                Point::new(x, self.div_rect.top()),
                Point::new(x, self.div_rect.bottom()),
                theme.border,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.div_rect.contains(*pos) || hit(self.div_rect, cx, self.id, *pos) => {
                self.drag = Some(if self.vertical { pos.y } else { pos.x });
                cx.capture = Some(self.id);
                EventResult::Handled
            }
            Event::PointerUp { .. } if cx.capture == Some(self.id) => {
                let dragged = self.drag.take().is_some();
                cx.capture = None;
                if dragged {
                    let r = self.ratio;
                    if let Some(cb) = self.on_ratio_change.as_mut() {
                        cb(r, cx);
                    }
                }
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } if cx.capture == Some(self.id) => {
                if self.vertical {
                    let rel = (pos.y - self.bounds.top()) / self.bounds.height();
                    self.ratio = rel.clamp(self.min_ratio, self.max_ratio);
                } else {
                    let rel = (pos.x - self.bounds.left()) / self.bounds.width();
                    self.ratio = rel.clamp(self.min_ratio, self.max_ratio);
                }
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerMove { pos, .. } => {
                if self.div_rect.contains(*pos) {
                    cx.cursor = if self.vertical {
                        Cursor::ResizeNs
                    } else {
                        Cursor::ResizeEw
                    };
                }
                if let Some(c) = self.second.as_mut()
                    && c.event(cx, event) == EventResult::Handled
                {
                    return EventResult::Handled;
                }
                if let Some(c) = self.first.as_mut() {
                    return c.event(cx, event);
                }
                EventResult::Ignored
            }
            _ => {
                if let Some(c) = self.second.as_mut()
                    && c.event(cx, event) == EventResult::Handled
                {
                    return EventResult::Handled;
                }
                if let Some(c) = self.first.as_mut() {
                    return c.event(cx, event);
                }
                EventResult::Ignored
            }
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.first
            .iter()
            .chain(self.second.iter())
            .map(|c| c.as_ref())
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use crate::widget::Empty;
    use std::cell::Cell;
    use std::rc::Rc;
    use sylumo_core::style::Theme;

    fn pane() -> SplitPane {
        SplitPane::horizontal(Empty::new(), Empty::new())
    }

    fn layout(s: &mut SplitPane) {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        s.layout(&mut lcx, Constraints::tight(Size::new(606.0, 100.0)));
    }

    #[test]
    fn get_set_is_clamped() {
        let mut s = pane();
        assert_eq!(s.persisted_ratio(), 0.5);
        s.set_persisted_ratio(0.3);
        assert_eq!(s.persisted_ratio(), 0.3);
        s.set_persisted_ratio(5.0);
        assert_eq!(s.persisted_ratio(), 0.85);
        s.set_persisted_ratio(f32::NAN);
        assert_eq!(s.persisted_ratio(), 0.85);
        s.set_persisted_ratio(-1.0);
        assert_eq!(s.persisted_ratio(), 0.15);
    }

    #[test]
    fn restore_ratio_applies_saved_value() {
        assert_eq!(pane().restore_ratio(Some(0.25)).persisted_ratio(), 0.25);
        assert_eq!(pane().restore_ratio(None).persisted_ratio(), 0.5);
        assert_eq!(
            pane().restore_ratio(Some(f32::INFINITY)).persisted_ratio(),
            0.5
        );
    }

    #[test]
    fn restored_ratio_drives_layout() {
        let mut s = pane().restore_ratio(Some(0.25));
        layout(&mut s);
        assert_eq!(s.div_rect.left(), 150.25);
    }

    #[test]
    fn drag_updates_ratio_and_fires_callback_on_release() {
        let seen = Rc::new(Cell::new(None));
        let s2 = seen.clone();
        let mut s = pane().on_ratio_change(move |r, _| s2.set(Some(r)));
        layout(&mut s);
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        let m = Modifiers::default();
        let grab = Point::new(s.div_rect.left() + 2.0, 10.0);
        s.event(
            &mut cx,
            &Event::PointerDown {
                pos: grab,
                button: MouseButton::Left,
                modifiers: m,
            },
        );
        assert_eq!(cx.capture, Some(s.id()));
        s.event(
            &mut cx,
            &Event::PointerMove {
                pos: Point::new(404.0, 10.0),
                modifiers: m,
            },
        );
        assert!((s.persisted_ratio() - 404.0 / 606.0).abs() < 1e-4);
        assert_eq!(seen.get(), None, "no callback mid-drag");
        s.event(
            &mut cx,
            &Event::PointerUp {
                pos: Point::new(404.0, 10.0),
                button: MouseButton::Left,
                modifiers: m,
            },
        );
        assert_eq!(seen.get(), Some(s.persisted_ratio()));
    }

    #[test]
    fn ratio_limits_clamp_current() {
        let s = pane().ratio_limits(0.6, 0.9);
        assert_eq!(s.persisted_ratio(), 0.6);
    }
}
