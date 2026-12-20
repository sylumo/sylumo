//! Counter example with local state.

use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult, MouseButton};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::text::{Font, TextRun};
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(1000);

struct Counter {
    id: WidgetId,
    count: i32,
    bounds: Rect,
    btn_inc: Rect,
    btn_dec: Rect,
    hover_inc: bool,
    hover_dec: bool,
}

impl Counter {
    fn new() -> Self {
        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            count: 0,
            bounds: Rect::ZERO,
            btn_inc: Rect::ZERO,
            btn_dec: Rect::ZERO,
            hover_inc: false,
            hover_dec: false,
        }
    }
}

impl Widget for Counter {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size =
            constraints.constrain(Size::new(constraints.max_width.clamp(200.0, 400.0), 160.0));
        self.bounds = Rect::new(cx.origin, size);
        let bw = 100.0;
        let bh = 32.0;
        let cy = self.bounds.top() + 100.0;
        let cx0 = self.bounds.left() + (self.bounds.width() - (bw * 2.0 + 16.0)) / 2.0;
        self.btn_dec = Rect::from_xywh(cx0, cy, bw, bh);
        self.btn_inc = Rect::from_xywh(cx0 + bw + 16.0, cy, bw, bh);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let title = format!("Count: {}", self.count);
        let font = Font::new();
        let m = font.measure_line(&title, 2.0);
        let tx = self.bounds.left() + (self.bounds.width() - m.width) / 2.0;
        painter.text(
            Point::new(tx, self.bounds.top() + 40.0),
            TextRun::new(title, 2.0),
            theme.foreground,
        );

        let paint_btn = |painter: &mut Painter, r: Rect, label: &str, hover: bool| {
            let mut bg = theme.accent;
            if hover {
                bg = Color::from_rgb(
                    bg.r.saturating_add(25),
                    bg.g.saturating_add(25),
                    bg.b.saturating_add(25),
                );
            }
            painter.fill_rounded_rect(r, 4.0, bg);
            let tm = font.measure_line(label, 1.0);
            painter.text(
                Point::new(
                    r.left() + (r.width() - tm.width) / 2.0,
                    r.top() + (r.height() - tm.height) / 2.0,
                ),
                TextRun::new(label, 1.0),
                Color::WHITE,
            );
        };
        paint_btn(painter, self.btn_dec, "-1", self.hover_dec);
        paint_btn(painter, self.btn_inc, "+1", self.hover_inc);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        match event {
            Event::PointerMove { pos, .. } => {
                let hi = self.btn_inc.contains(*pos);
                let hd = self.btn_dec.contains(*pos);
                if hi || hd {
                    cx.cursor = sylumo::style::Cursor::Pointer;
                }
                if hi != self.hover_inc || hd != self.hover_dec {
                    self.hover_inc = hi;
                    self.hover_dec = hd;
                    cx.request_redraw();
                }
                EventResult::Handled
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if self.btn_inc.contains(*pos) {
                    self.count += 1;
                    cx.request_redraw();
                    EventResult::Handled
                } else if self.btn_dec.contains(*pos) {
                    self.count -= 1;
                    cx.request_redraw();
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .window(WindowOptions::new("sylumo - counter").size(Size::new(360.0, 220.0)))
        .run(Center::new(Counter::new()))
}
