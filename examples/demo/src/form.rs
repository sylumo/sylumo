//! Form example: text input, checkbox, submit.

use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(2000);

struct FormApp {
    id: WidgetId,
    name: TextInput,
    subscribe: Checkbox,
    status: String,
    submit: Button,
    column_bounds: Rect,
}

impl FormApp {
    fn new() -> Self {
        let mut form = Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            name: TextInput::new().placeholder("Your name"),
            subscribe: Checkbox::new("Subscribe to updates"),
            status: String::new(),
            submit: Button::new("Submit"),
            column_bounds: Rect::ZERO,
        };
        let _ = &mut form;
        form
    }
}

impl Widget for FormApp {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let width = constraints.max_width.clamp(240.0, 360.0);
        let pad = 16.0;
        let mut y = cx.origin.y + pad;
        let x = cx.origin.x + pad;

        y += 28.0;

        let mut name_cx = cx.child(Point::new(x, y));
        let ns = self.name.layout(
            &mut name_cx,
            Constraints::loose(Size::new(width - pad * 2.0, 40.0)),
        );
        y += ns.height + 12.0;

        let mut sub_cx = cx.child(Point::new(x, y));
        let ss = self.subscribe.layout(&mut sub_cx, Constraints::unbounded());
        y += ss.height + 16.0;

        let mut btn_cx = cx.child(Point::new(x, y));
        let bs = self.submit.layout(&mut btn_cx, Constraints::unbounded());
        y += bs.height + 16.0;

        if !self.status.is_empty() {
            y += 20.0;
        }

        let height = (y - cx.origin.y) + pad;
        let size = constraints.constrain(Size::new(width, height));
        self.column_bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        use sylumo::text::TextRun;
        painter.fill_rounded_rect(self.column_bounds, 8.0, cx.theme.bg_elevated);
        painter.text(
            Point::new(
                self.column_bounds.left() + 16.0,
                self.column_bounds.top() + 16.0,
            ),
            TextRun::new("Sign up", 2.0),
            cx.theme.foreground,
        );
        self.name.paint(cx, painter);
        self.subscribe.paint(cx, painter);
        self.submit.paint(cx, painter);
        if !self.status.is_empty() {
            painter.text(
                Point::new(
                    self.column_bounds.left() + 16.0,
                    self.submit.bounds().bottom() + 12.0,
                ),
                TextRun::new(&self.status, 1.0),
                cx.theme.accent,
            );
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Event::PointerDown {
            pos,
            button: MouseButton::Left,
            ..
        } = event
            && self.submit.bounds().contains(*pos)
        {
            let name = self.name.text().to_string();
            let sub = self.subscribe.is_checked();
            self.status = if name.is_empty() {
                "Please enter a name".into()
            } else {
                format!(
                    "Hello, {name}! subscribed={}",
                    if sub { "yes" } else { "no" }
                )
            };
            cx.request_redraw();
            return EventResult::Handled;
        }
        self.name
            .event(cx, event)
            .or(self.subscribe.event(cx, event))
            .or(self.submit.event(cx, event))
    }

    fn bounds(&self) -> Rect {
        self.column_bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .window(WindowOptions::new("sylumo - form").size(Size::new(420.0, 320.0)))
        .run(Center::new(FormApp::new()))
}
