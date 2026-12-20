use crate::event::{Event, EventCx, EventResult, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::Widget;
use crate::widget::basics::next_id;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::Cursor;
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};
use sylumo_draw::text::TextRun;

/// Previous and next page controls with a page number display.
pub struct Pagination {
    id: WidgetId,
    page: usize,
    total_pages: usize,
    bounds: Rect,
    prev: Rect,
    next: Rect,
    hover_prev: bool,
    hover_next: bool,
    on_change: Option<Box<dyn FnMut(usize, &mut EventCx<'_>)>>,
}

impl Pagination {
    pub fn new(page: usize, total_pages: usize) -> Self {
        Self {
            id: next_id(),
            page,
            total_pages: total_pages.max(1),
            bounds: Rect::ZERO,
            prev: Rect::ZERO,
            next: Rect::ZERO,
            hover_prev: false,
            hover_next: false,
            on_change: None,
        }
    }

    pub fn on_change(mut self, f: impl FnMut(usize, &mut EventCx<'_>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn set_page(&mut self, page: usize) {
        self.page = page.min(self.total_pages.saturating_sub(1));
    }
}

impl Widget for Pagination {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let w = 140.0;
        let h = 28.0;
        let size = constraints.constrain(Size::new(w, h));
        self.bounds = Rect::new(cx.origin, size);
        self.prev = Rect::from_xywh(cx.origin.x, cx.origin.y, 32.0, h);
        self.next = Rect::from_xywh(cx.origin.x + w - 32.0, cx.origin.y, 32.0, h);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let mut paint_btn = |r: Rect, label: &str, hover: bool, disabled: bool| {
            let bg = if disabled {
                theme.control_disabled
            } else if hover {
                theme.control_hover
            } else {
                theme.control
            };
            painter.fill_rounded_rect(r, theme.radius.value, bg);
            painter.stroke_rect(r, theme.border, theme.border_width);
            painter.text(
                Point::new(r.left() + 10.0, r.top() + 7.0),
                TextRun::new(label, 0.95),
                if disabled {
                    theme.fg_muted
                } else {
                    theme.foreground
                },
            );
        };
        paint_btn(self.prev, "<", self.hover_prev, self.page == 0);
        paint_btn(
            self.next,
            ">",
            self.hover_next,
            self.page + 1 >= self.total_pages,
        );
        let label = format!("{} / {}", self.page + 1, self.total_pages);
        painter.text(
            Point::new(self.bounds.left() + 48.0, self.bounds.top() + 7.0),
            TextRun::new(&label, 0.95),
            theme.foreground,
        );
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                self.hover_prev = self.prev.contains(*pos);
                self.hover_next = self.next.contains(*pos);
                if self.hover_prev || self.hover_next {
                    cx.cursor = Cursor::Pointer;
                }
                cx.request_redraw();
                EventResult::Ignored
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.prev.contains(*pos) && self.page > 0 {
                    self.page -= 1;
                    if let Some(cb) = self.on_change.as_mut() {
                        cb(self.page, cx);
                    }
                    cx.request_redraw();
                    return EventResult::Handled;
                }
                if self.next.contains(*pos) && self.page + 1 < self.total_pages {
                    self.page += 1;
                    if let Some(cb) = self.on_change.as_mut() {
                        cb(self.page, cx);
                    }
                    cx.request_redraw();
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
}
