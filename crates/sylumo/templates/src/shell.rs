//! Desktop and mobile chrome around the shared screens.

use crate::screens;
use crate::state::{Route, Shared};
use sylumo::event::{Event, EventCx, EventResult};
use sylumo::geometry::{Point, Rect, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

const DESKTOP_NAV_H: f32 = 44.0;

struct DesktopShell {
    id: WidgetId,
    home: Button,
    settings: Button,
    router: Router,
    state: Shared,
    bounds: Rect,
}

struct MobileShell {
    id: WidgetId,
    bar: AppBar,
    router: Router,
    nav: BottomNav,
    state: Shared,
    bounds: Rect,
    bar_h: f32,
    nav_h: f32,
}

pub fn desktop(state: Shared) -> impl Widget {
    let home_state = state.clone();
    let settings_state = state.clone();
    DesktopShell {
        id: WidgetId(1),
        home: Button::new("Home").on_click(move |_| {
            home_state.borrow_mut().request(Route::Home);
        }),
        settings: Button::new("Settings").on_click(move |_| {
            settings_state.borrow_mut().request(Route::Settings);
        }),
        router: router(&state),
        state,
        bounds: Rect::ZERO,
    }
}

pub fn mobile(state: Shared) -> impl Widget {
    let nav_state = state.clone();
    SafeArea::new(KeyboardAvoiding::new(MobileShell {
        id: WidgetId(2),
        bar: AppBar::new("{{name}}"),
        router: router(&state),
        nav: BottomNav::from_items([
            BottomNavItem::new("Home").icon(IconName::Home),
            BottomNavItem::new("Settings").icon(IconName::Settings),
        ])
        .on_select(move |index, _| {
            nav_state.borrow_mut().request(Route::from_index(index));
        }),
        state,
        bounds: Rect::ZERO,
        bar_h: 56.0,
        nav_h: 56.0,
    }))
}

fn router(state: &Shared) -> Router {
    Router::new(Route::Home.as_str())
        .page(Route::Home.as_str(), screens::home::view(state.clone()))
        .page(
            Route::Settings.as_str(),
            screens::settings::view(state.clone()),
        )
}

fn apply_route(state: &Shared, router: &mut Router, cx: &mut EventCx<'_>) -> bool {
    let Some(route) = state.borrow_mut().take_route() else {
        return false;
    };
    router.navigate(route.as_str(), cx);
    true
}

impl Widget for DesktopShell {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.bounds = Rect::new(cx.origin, size);
        let mut home_cx = cx.child(Point::new(cx.origin.x + 12.0, cx.origin.y + 8.0));
        let home = self
            .home
            .layout(&mut home_cx, Constraints::loose(Size::new(120.0, 32.0)));
        let mut settings_cx = cx.child(Point::new(
            cx.origin.x + 20.0 + home.width,
            cx.origin.y + 8.0,
        ));
        self.settings
            .layout(&mut settings_cx, Constraints::loose(Size::new(140.0, 32.0)));
        let mut router_cx = cx.child(Point::new(cx.origin.x, cx.origin.y + DESKTOP_NAV_H));
        self.router.layout(
            &mut router_cx,
            Constraints::tight(Size::new(
                size.width,
                (size.height - DESKTOP_NAV_H).max(1.0),
            )),
        );
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        painter.fill_rect(
            Rect::from_xywh(
                self.bounds.left(),
                self.bounds.top(),
                self.bounds.width(),
                DESKTOP_NAV_H,
            ),
            cx.theme.bg_elevated,
        );
        self.home.paint(cx, painter);
        self.settings.paint(cx, painter);
        self.router.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let result = self
            .home
            .event(cx, event)
            .or(self.settings.event(cx, event))
            .or(self.router.event(cx, event));
        if apply_route(&self.state, &mut self.router, cx) {
            EventResult::Handled
        } else {
            result
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        vec![&self.home, &self.settings, &self.router]
    }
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
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        self.bar.paint(cx, painter);
        self.router.paint(cx, painter);
        self.nav.paint(cx, painter);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        let result = self
            .nav
            .event(cx, event)
            .or(self.bar.event(cx, event))
            .or(self.router.event(cx, event));
        if apply_route(&self.state, &mut self.router, cx) {
            self.nav.set_index(self.state.borrow().route.index());
            return EventResult::Handled;
        }
        self.nav
            .set_index(if self.router.active() == Route::Settings.as_str() {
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
        vec![&self.bar, &self.router, &self.nav]
    }
}
