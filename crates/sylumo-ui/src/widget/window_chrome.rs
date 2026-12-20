//! Window chrome helper: a title bar with trailing actions and an optional close button above one content slot, for undecorated windows or in-window panels.

use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::{Font, TextRun};

const BAR_H: f32 = 40.0;
const CLOSE_W: f32 = 28.0;

/// Title bar plus a content slot.
///
/// Content fills the area below the bar.
/// Actions sit on the trailing edge; with [`WindowChrome::closable`], `*` closes the window that received the click (`EventCx::close_window`).
/// In RTL (`Theme::rtl`) the bar is mirrored.
pub struct WindowChrome {
    id: WidgetId,
    title: String,
    content: Option<BoxedWidget>,
    actions: Vec<BoxedWidget>,
    closable: bool,
    bounds: Rect,
    bar: Rect,
    content_bounds: Rect,
    close_rect: Rect,
    title_pos: Point,
    hover_close: bool,
    on_close: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl WindowChrome {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            title: title.into(),
            content: None,
            actions: Vec::new(),
            closable: false,
            bounds: Rect::ZERO,
            bar: Rect::ZERO,
            content_bounds: Rect::ZERO,
            close_rect: Rect::ZERO,
            title_pos: Point::ZERO,
            hover_close: false,
            on_close: None,
        }
    }

    pub fn content(mut self, child: impl Widget + 'static) -> Self {
        self.content = Some(Box::new(child));
        self
    }

    /// Trailing action widget (for example `IconButton`).
    pub fn action(mut self, child: impl Widget + 'static) -> Self {
        self.actions.push(Box::new(child));
        self
    }

    /// Show a close button (`*`) that closes the window.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Called when the close button is pressed, before the window closes.
    pub fn on_close(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn bar_bounds(&self) -> Rect {
        self.bar
    }

    pub fn content_bounds(&self) -> Rect {
        self.content_bounds
    }

    /// Close-button rectangle after layout (`Rect::ZERO` if not closable).
    pub fn close_bounds(&self) -> Rect {
        self.close_rect
    }
}

impl Widget for WindowChrome {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let rtl = cx.is_rtl();
        let w = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            constraints.min_width.max(400.0)
        };
        let h = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            constraints.min_height.max(300.0)
        };
        let size = constraints.constrain(Size::new(w, h));
        let (w, h) = (size.width, size.height);
        let bar_h = BAR_H.min(h);
        self.bounds = Rect::new(cx.origin, size);
        self.bar = Rect::from_xywh(cx.origin.x, cx.origin.y, w, bar_h);
        self.content_bounds =
            Rect::from_xywh(cx.origin.x, cx.origin.y + bar_h, w, (h - bar_h).max(0.0));

        let pad = 8.0;
        let mut edge = if rtl {
            self.bar.left() + pad
        } else {
            self.bar.right() - pad
        };
        self.close_rect = Rect::ZERO;
        if self.closable {
            let x = if rtl { edge } else { edge - CLOSE_W };
            self.close_rect = Rect::from_xywh(
                x,
                self.bar.top() + (bar_h - CLOSE_W) / 2.0,
                CLOSE_W,
                CLOSE_W,
            );
            edge = if rtl {
                edge + CLOSE_W + pad
            } else {
                edge - CLOSE_W - pad
            };
        }
        let mut probe = LayoutCx {
            origin: Point::ZERO,
            theme: cx.theme,
            scale: cx.scale,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        let loose = Constraints::loose(Size::new((w * 0.5).max(0.0), bar_h));
        for action in self.actions.iter_mut().rev() {
            let s = action.layout(&mut probe, loose);
            let x = if rtl { edge } else { edge - s.width };
            let mut ccx = cx.child(Point::new(x, self.bar.top() + (bar_h - s.height) / 2.0));
            action.layout(&mut ccx, Constraints::tight(s));
            edge = if rtl {
                edge + s.width + pad
            } else {
                edge - s.width - pad
            };
        }

        let font = Font::new();
        let tw = font.measure_line(&self.title, 1.1);
        let ty = self.bar.top() + (bar_h - tw.height) / 2.0;
        self.title_pos = if rtl {
            Point::new(self.bar.right() - 12.0 - tw.width, ty)
        } else {
            Point::new(self.bar.left() + 12.0, ty)
        };

        if let Some(content) = self.content.as_mut() {
            let mut ccx = cx.child(self.content_bounds.origin);
            content.layout(&mut ccx, Constraints::tight(self.content_bounds.size));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        if let Some(content) = &self.content {
            content.paint(cx, painter);
        }
        painter.fill_rect(self.bar, theme.bg_elevated);
        painter.line(
            Point::new(self.bar.left(), self.bar.bottom()),
            Point::new(self.bar.right(), self.bar.bottom()),
            theme.border,
        );
        painter.text(
            self.title_pos,
            TextRun::new(&self.title, 1.1),
            theme.foreground,
        );
        for a in &self.actions {
            a.paint(cx, painter);
        }
        if self.closable {
            if self.hover_close {
                painter.fill_rounded_rect(self.close_rect, theme.radius.value, theme.danger);
            }
            painter.text(
                Point::new(self.close_rect.left() + 9.0, self.close_rect.top() + 4.0),
                TextRun::new("*", 1.2),
                if self.hover_close {
                    theme.danger_fg
                } else {
                    theme.fg_muted
                },
            );
        }
        painter.stroke_rect(self.bounds, theme.border, theme.border_width);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                let hover = self.closable && self.close_rect.contains(*pos);
                if hover != self.hover_close {
                    self.hover_close = hover;
                    cx.request_redraw();
                }
                if hover {
                    cx.cursor = Cursor::Pointer;
                    return EventResult::Handled;
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if self.closable && self.close_rect.contains(*pos) => {
                return EventResult::Handled;
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } if self.closable && self.close_rect.contains(*pos) => {
                if let Some(cb) = self.on_close.as_mut() {
                    cb(cx);
                }
                cx.close_window();
                return EventResult::Handled;
            }
            _ => {}
        }
        for a in self.actions.iter_mut().rev() {
            if a.event(cx, event) == EventResult::Handled {
                return EventResult::Handled;
            }
        }
        match self.content.as_mut() {
            Some(c) => c.event(cx, event),
            None => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.content
            .iter()
            .chain(self.actions.iter())
            .map(|c| c.as_ref())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Modifiers;
    use crate::widget::{Button, SizedBox};
    use sylumo_core::style::Theme;

    fn layout(w: &mut WindowChrome, theme: &Theme) {
        let mut lcx = LayoutCx {
            origin: Point::new(10.0, 20.0),
            theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        w.layout(&mut lcx, Constraints::tight(Size::new(400.0, 300.0)));
    }

    #[test]
    fn content_fills_area_below_bar() {
        let mut w = WindowChrome::new("Settings").content(SizedBox::exact(5.0, 5.0));
        layout(&mut w, &Theme::util_light());
        assert_eq!(w.bar_bounds(), Rect::from_xywh(10.0, 20.0, 400.0, 40.0));
        assert_eq!(
            w.content_bounds(),
            Rect::from_xywh(10.0, 60.0, 400.0, 260.0)
        );
        let child = w.child_widgets()[0].bounds();
        assert_eq!(child.top(), 60.0);
        assert_eq!(child.left(), 10.0);
    }

    #[test]
    fn actions_and_close_sit_at_trailing_edge_and_mirror_in_rtl() {
        let build = || {
            WindowChrome::new("t")
                .closable(true)
                .action(Button::new("A"))
                .action(Button::new("B"))
        };
        let mut ltr = build();
        layout(&mut ltr, &Theme::util_light());
        assert_eq!(ltr.close_bounds().right(), 10.0 + 400.0 - 8.0);
        let kids = ltr.child_widgets();
        assert!(kids[0].bounds().right() <= kids[1].bounds().left());
        assert!(kids[1].bounds().right() <= ltr.close_bounds().left());

        let mut rtl = build();
        layout(&mut rtl, &Theme::util_light().with_rtl(true));
        assert_eq!(rtl.close_bounds().left(), 10.0 + 8.0);
        let kids = rtl.child_widgets();
        assert!(rtl.close_bounds().right() <= kids[1].bounds().left());
        assert!(
            kids[1].bounds().right() <= kids[0].bounds().left(),
            "order reversed"
        );
        assert!(rtl.title_pos.x > 200.0, "title on the right");
        assert!(ltr.title_pos.x < 100.0, "title on the left");
    }

    #[test]
    fn close_button_closes_window() {
        use std::cell::Cell;
        use std::rc::Rc;
        let fired = Rc::new(Cell::new(false));
        let f2 = fired.clone();
        let mut w = WindowChrome::new("t")
            .closable(true)
            .on_close(move |_| f2.set(true));
        layout(&mut w, &Theme::util_light());
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        let pos = w.close_bounds().center();
        let m = Modifiers::default();
        w.event(
            &mut cx,
            &Event::PointerDown {
                pos,
                button: MouseButton::Left,
                modifiers: m,
            },
        );
        assert!(!cx.close_window);
        w.event(
            &mut cx,
            &Event::PointerUp {
                pos,
                button: MouseButton::Left,
                modifiers: m,
            },
        );
        assert!(cx.close_window);
        assert!(fired.get());
    }

    #[test]
    fn not_closable_has_no_close_button() {
        let mut w = WindowChrome::new("t");
        layout(&mut w, &Theme::util_light());
        assert_eq!(w.close_bounds(), Rect::ZERO);
        let mut f = Vec::new();
        let mut cx = EventCx::new(&mut f);
        let pos = Point::new(400.0, 30.0);
        w.event(
            &mut cx,
            &Event::PointerUp {
                pos,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
            },
        );
        assert!(!cx.close_window);
    }
}
