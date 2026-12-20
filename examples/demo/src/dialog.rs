//! Modal dialog example.

use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult, MouseButton};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::text::TextRun;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(9000);

struct App {
    id: WidgetId,
    dialog: Dialog,
    open_btn: Rect,
    bounds: Rect,
    message: String,
}

impl App {
    fn new() -> Self {
        let dialog = Dialog::new("Confirm")
            .body(Label::new("Delete this item?"))
            .open(false);
        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            dialog,
            open_btn: Rect::ZERO,
            bounds: Rect::ZERO,
            message: "Click Open Dialog".into(),
        }
    }
}

impl Widget for App {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        self.open_btn = Rect::from_xywh(cx.origin.x + 40.0, cx.origin.y + 40.0, 140.0, 32.0);
        let _ = self.dialog.layout(cx, Constraints::tight(size));
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.fill_rounded_rect(self.open_btn, 4.0, cx.theme.accent);
        painter.text(
            Point::new(self.open_btn.left() + 16.0, self.open_btn.top() + 10.0),
            TextRun::new("Open Dialog", 1.0),
            Color::WHITE,
        );
        painter.text(
            Point::new(self.bounds.left() + 40.0, self.bounds.top() + 90.0),
            TextRun::new(&self.message, 1.0),
            cx.theme.foreground,
        );
        self.dialog.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if self.dialog.is_open() {
            let before = self.dialog.is_open();
            let r = self.dialog.event(cx, event);
            if before && !self.dialog.is_open() {
                self.message = "Dialog closed".into();
            }
            return r;
        }
        if let Event::PointerDown {
            pos,
            button: MouseButton::Left,
            ..
        } = event
            && self.open_btn.contains(*pos)
        {
            self.dialog.set_open(true);
            self.message = "Dialog open...".into();
            cx.request_redraw();
            return EventResult::Handled;
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .window(WindowOptions::new("sylumo - dialog").size(Size::new(480.0, 360.0)))
        .run(App::new())
}
