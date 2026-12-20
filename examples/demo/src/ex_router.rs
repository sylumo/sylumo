//! Router - named pages switched by buttons.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use sylumo::event::{Event, EventCx, EventResult};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::style::TypeScale;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

static NEXT: AtomicU64 = AtomicU64::new(40_000);

struct App {
    id: WidgetId,
    home_btn: Button,
    docs_btn: Button,
    about_btn: Button,
    router: Router,
    pending: Rc<RefCell<Option<&'static str>>>,
    bounds: Rect,
}

impl App {
    fn new() -> Self {
        let pending: Rc<RefCell<Option<&'static str>>> = Rc::default();

        let go_home = pending.clone();
        let go_docs = pending.clone();
        let go_about = pending.clone();

        Self {
            id: WidgetId(NEXT.fetch_add(1, Ordering::Relaxed)),
            home_btn: Button::new("Home").on_click(move |_cx| {
                *go_home.borrow_mut() = Some("home");
            }),
            docs_btn: Button::new("Docs").on_click(move |_cx| {
                *go_docs.borrow_mut() = Some("docs");
            }),
            about_btn: Button::new("About").on_click(move |_cx| {
                *go_about.borrow_mut() = Some("about");
            }),
            router: Router::new("home")
                .page(
                    "home",
                    Column::new()
                        .gap(8.0)
                        .child(Heading::new("Home").scale(TypeScale::Title))
                        .child(Label::new("Welcome - pick a page on the left.")),
                )
                .page(
                    "docs",
                    Column::new()
                        .gap(8.0)
                        .child(Heading::new("Docs").scale(TypeScale::Title))
                        .child(Label::new("Documentation page.")),
                )
                .page(
                    "about",
                    Column::new()
                        .gap(8.0)
                        .child(Heading::new("About").scale(TypeScale::Title))
                        .child(Label::new("sylumo 0.1 - utilitarian UI.")),
                ),
            pending,
            bounds: Rect::ZERO,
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
        let side = 120.0;
        let pad = 12.0;
        let mut y = cx.origin.y + pad;
        for btn in [&mut self.home_btn, &mut self.docs_btn, &mut self.about_btn] {
            let mut bcx = cx.child(Point::new(cx.origin.x + pad, y));
            let s = btn.layout(
                &mut bcx,
                Constraints::loose(Size::new(side - pad * 2.0, 36.0)),
            );
            y += s.height + 8.0;
        }
        let mut rcx = cx.child(Point::new(cx.origin.x + side, cx.origin.y + pad));
        let _ = self.router.layout(
            &mut rcx,
            Constraints::tight(Size::new(
                (size.width - side - pad).max(0.0),
                (size.height - pad * 2.0).max(0.0),
            )),
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.fill_rect(
            Rect::from_xywh(
                self.bounds.left(),
                self.bounds.top(),
                120.0,
                self.bounds.height(),
            ),
            cx.theme.bg_elevated,
        );
        self.home_btn.paint(cx, painter);
        self.docs_btn.paint(cx, painter);
        self.about_btn.paint(cx, painter);
        self.router.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let r = self
            .home_btn
            .event(cx, event)
            .or(self.docs_btn.event(cx, event))
            .or(self.about_btn.event(cx, event))
            .or(self.router.event(cx, event));
        if let Some(page) = self.pending.borrow_mut().take() {
            self.router.navigate(page, cx);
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
        .window(WindowOptions::new("sylumo - router").size(Size::new(640.0, 400.0)))
        .run(App::new())
}
