//! CommandPalette - Ctrl+K / button to open, fuzzy filter.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult, KeyCode};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::text::TextRun;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(30_000);

struct App {
    id: WidgetId,
    palette: CommandPalette,
    open_btn: Rect,
    bounds: Rect,
    status: String,
    ran: Rc<RefCell<Option<usize>>>,
}

impl App {
    fn new() -> Self {
        let ran: Rc<RefCell<Option<usize>>> = Rc::default();
        let sink = ran.clone();
        let palette = CommandPalette::new([
            "Open file",
            "Save",
            "Toggle theme",
            "Go to settings",
            "Run tests",
            "Quit",
        ])
        .open(false)
        .on_run(move |idx, cx| {
            *sink.borrow_mut() = Some(idx);
            cx.request_redraw();
        });
        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            palette,
            open_btn: Rect::ZERO,
            bounds: Rect::ZERO,
            status: "Press Ctrl+K or click Open palette".into(),
            ran,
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
        self.open_btn = Rect::from_xywh(cx.origin.x + 24.0, cx.origin.y + 64.0, 140.0, 32.0);
        let _ = self.palette.layout(cx, Constraints::tight(size));
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.text(
            Point::new(self.bounds.left() + 24.0, self.bounds.top() + 24.0),
            TextRun::new("Command palette", 1.6),
            cx.theme.foreground,
        );
        painter.fill_rounded_rect(self.open_btn, 4.0, cx.theme.accent);
        painter.text(
            Point::new(self.open_btn.left() + 16.0, self.open_btn.top() + 10.0),
            TextRun::new("Open palette", 1.0),
            Color::WHITE,
        );
        painter.text(
            Point::new(self.bounds.left() + 24.0, self.bounds.top() + 120.0),
            TextRun::new(&self.status, 1.0),
            cx.theme.fg_muted,
        );
        self.palette.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Event::KeyDown {
            key: KeyCode::Char('k'),
            modifiers,
            ..
        } = event
            && modifiers.ctrl
        {
            self.palette.set_open(true);
            self.status = "Palette open - type to filter, Enter to run".into();
            cx.request_redraw();
            return EventResult::Handled;
        }
        if let Event::PointerDown {
            pos,
            button: MouseButton::Left,
            ..
        } = event
            && self.open_btn.contains(*pos)
        {
            self.palette.set_open(true);
            self.status = "Palette open".into();
            cx.request_redraw();
            return EventResult::Handled;
        }
        let r = self.palette.event(cx, event);
        if let Some(idx) = self.ran.borrow_mut().take() {
            self.status = format!("Ran command #{idx}");
            cx.request_redraw();
        }
        r
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

pub fn run() -> sylumo::Result<()> {
    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - command palette").size(Size::new(560.0, 360.0)))
        .run(App::new())
}
