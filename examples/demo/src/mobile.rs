//! Shared phone shell: AppBar, Router, BottomNav, Drawer, and RefreshView.

use std::cell::Cell;
use std::rc::Rc;
use sylumo::event::{Event, EventCx, EventResult};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::text::TextRun;
use sylumo::util::WidgetId;
use sylumo::widget::{
    AppBar, BottomNav, BottomNavItem, Drawer, Expand, IconButton, IconName, RefreshView, Router,
    Widget,
};

struct CountLabel {
    id: WidgetId,
    count: Rc<Cell<u32>>,
    bounds: Rect,
}

impl Widget for CountLabel {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = Size::new(constraints.max_width.min(400.0), 24.0);
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.text(
            self.bounds.origin,
            TextRun::new(format!("Count: {}", self.count.get()), 1.0),
            cx.theme.foreground,
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }
}

struct MobileShell {
    id: WidgetId,
    bar: AppBar,
    router: Router,
    nav: BottomNav,
    drawer: Drawer,
    open_drawer: Rc<Cell<bool>>,
    pending: Rc<Cell<Option<&'static str>>>,
    bounds: Rect,
    bar_h: f32,
    nav_h: f32,
}

impl Widget for MobileShell {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        let mut bar_cx = cx.child(cx.origin);
        self.bar_h = self
            .bar
            .layout(
                &mut bar_cx,
                Constraints::loose(Size::new(size.width, size.height)),
            )
            .height;
        let mut nav_probe = LayoutCx {
            origin: Point::ZERO,
            theme: cx.theme,
            scale: cx.scale,
            safe_insets: sylumo::geometry::Insets::ZERO,
            ime_insets: sylumo::geometry::Insets::ZERO,
        };
        self.nav_h = self
            .nav
            .layout(
                &mut nav_probe,
                Constraints::loose(Size::new(size.width, size.height)),
            )
            .height;
        let body_h = (size.height - self.bar_h - self.nav_h).max(1.0);
        let mut body_cx = cx.child(Point::new(cx.origin.x, cx.origin.y + self.bar_h));
        self.router.layout(
            &mut body_cx,
            Constraints::tight(Size::new(size.width, body_h)),
        );
        let mut nav_cx = cx.child(Point::new(
            cx.origin.x,
            cx.origin.y + size.height - self.nav_h,
        ));
        self.nav.layout(
            &mut nav_cx,
            Constraints::tight(Size::new(size.width, self.nav_h)),
        );
        let mut drawer_cx = cx.child(cx.origin);
        self.drawer.layout(
            &mut drawer_cx,
            Constraints::tight(Size::new(size.width, size.height)),
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        self.bar.paint(cx, painter);
        self.router.paint(cx, painter);
        self.nav.paint(cx, painter);
        self.drawer.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let drawer = self.drawer.event(cx, event);
        if drawer == EventResult::Handled {
            return drawer;
        }
        let result = self.nav.event(cx, event);
        if let Some(name) = self.pending.take() {
            self.router.navigate(name, cx);
            return EventResult::Handled;
        }
        if result == EventResult::Handled {
            return result;
        }
        let result = self.bar.event(cx, event);
        if self.open_drawer.replace(false) {
            self.drawer.set_open(true);
            cx.request_redraw();
            return EventResult::Handled;
        }
        if result == EventResult::Handled {
            return result;
        }
        let result = self.router.event(cx, event);
        self.nav.set_index(if self.router.active() == "about" {
            1
        } else {
            0
        });
        result
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        vec![&self.bar, &self.router, &self.nav, &self.drawer]
    }
}

pub fn root() -> impl Widget {
    let count = Rc::new(Cell::new(0));
    let mut list = Column::new().gap(8.0);
    for i in 0..48 {
        list = list.child(Label::new(format!("Строка / row {i}")));
    }
    let click_count = count.clone();
    let pending = Rc::new(Cell::new(None));
    let pending_nav = pending.clone();
    let open_drawer = Rc::new(Cell::new(false));
    let open_menu = open_drawer.clone();
    let home = Column::new()
        .gap(12.0)
        .child(Label::new("Hello / Привет / 你好"))
        .child(Button::new("Increment").on_click(move |_| {
            click_count.set(click_count.get() + 1);
        }))
        .child(CountLabel {
            id: WidgetId(9001),
            count,
            bounds: Rect::ZERO,
        })
        .child(Label::new("Tap Increment, type below, pan the list."))
        .child(TextInput::new().placeholder("Type here"))
        .child(Expand::new(RefreshView::new(ScrollView::new(list))));
    let about = Column::new()
        .gap(12.0)
        .child(Label::new("About"))
        .child(Label::new("Back returns to Home."))
        .child(TextInput::new().placeholder("Name"));
    SafeArea::new(KeyboardAvoiding::new(MobileShell {
        id: WidgetId(9002),
        bar: AppBar::new("mobile_hello").action(
            IconButton::new(IconName::Menu).on_click(move |_| open_menu.set(true)),
        ),
        router: Router::new("home").page("home", home).page("about", about),
        nav: BottomNav::from_items([
            BottomNavItem::new("Home").icon(IconName::Home),
            BottomNavItem::new("About").icon(IconName::Settings),
        ])
        .on_select(move |i, _| {
            pending_nav.set(Some(if i == 0 { "home" } else { "about" }));
        }),
        drawer: Drawer::new(
            Column::new()
                .gap(12.0)
                .child(Label::new("Menu"))
                .child(Label::new("Home and About stay on BottomNav."))
                .child(Label::new("Tap the scrim or press Back to close.")),
        ),
        open_drawer,
        pending,
        bounds: Rect::ZERO,
        bar_h: 56.0,
        nav_h: 56.0,
    }))
}
