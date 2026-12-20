//! Mobile navigation, Back, a11y dump, and dirty present.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use sylumo::Result;
use sylumo::a11y::{A11yTree, write_snapshot_to};
use sylumo::event::{Event, EventCx, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::overlay::OverlayHost;
use sylumo::prelude::*;
use sylumo::sys::NullPlatform;
use sylumo::sys::platform::{Platform, WindowHandle};
use sylumo::widget::{
    AppBar, BottomNav, BottomNavItem, Dialog, Drawer, IconName, Label, RefreshView, Role, Router,
    Widget,
};
use sylumo::window::WindowOptions;

fn layout(w: &mut dyn Widget, size: Size) {
    let theme = Theme::touch();
    let mut lcx = LayoutCx::new(Point::ZERO, &theme, 1.0);
    w.layout(&mut lcx, Constraints::tight(size));
}

fn dispatch(w: &mut dyn Widget, event: &Event, pointer: Point) {
    let mut focus = None;
    let mut capture = None;
    Application::dispatch_event(w, event, &mut focus, &mut capture, pointer);
}

#[test]
fn bottom_nav_selects_on_tap() {
    let picked = Rc::new(Cell::new(0usize));
    let flag = picked.clone();
    let mut nav = BottomNav::new(["Home", "List", "About"]).on_select(move |i, _| flag.set(i));
    layout(&mut nav, Size::new(360.0, 56.0));
    assert!(nav.bounds().height() >= 44.0);
    dispatch(
        &mut nav,
        &Event::PointerDown {
            pos: Point::new(200.0, 20.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        Point::new(200.0, 20.0),
    );
    assert_eq!(picked.get(), 1);
    assert_eq!(nav.index(), 1);
}

#[test]
fn bottom_nav_accepts_icons() {
    let mut nav = BottomNav::from_items([
        BottomNavItem::new("Home").icon(IconName::Home),
        BottomNavItem::new("About").icon(IconName::Settings),
    ]);
    layout(&mut nav, Size::new(360.0, 56.0));
    assert!(nav.bounds().height() >= 44.0);
}

#[test]
fn drawer_closes_on_back_and_scrim() {
    let mut drawer = Drawer::new(Label::new("menu")).open(true);
    layout(&mut drawer, Size::new(360.0, 640.0));
    assert!(drawer.is_open());
    assert!(
        A11yTree::from_root(&drawer)
            .find_role(Role::Dialog)
            .is_some()
    );
    dispatch(&mut drawer, &Event::Back, Point::ZERO);
    assert!(!drawer.is_open());

    drawer.set_open(true);
    dispatch(
        &mut drawer,
        &Event::PointerDown {
            pos: Point::new(340.0, 20.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        Point::new(340.0, 20.0),
    );
    assert!(!drawer.is_open());
}

#[test]
fn refresh_view_fires_after_pull() {
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    let mut view = RefreshView::new(Label::new("list")).on_refresh(move |_| flag.set(true));
    layout(&mut view, Size::new(320.0, 240.0));
    dispatch(
        &mut view,
        &Event::PointerDown {
            pos: Point::new(20.0, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        Point::new(20.0, 10.0),
    );
    dispatch(
        &mut view,
        &Event::PointerMove {
            pos: Point::new(20.0, 90.0),
            modifiers: Default::default(),
        },
        Point::new(20.0, 90.0),
    );
    dispatch(
        &mut view,
        &Event::PointerUp {
            pos: Point::new(20.0, 90.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        Point::new(20.0, 90.0),
    );
    assert!(fired.get());
    assert!(view.is_refreshing());
}

#[test]
fn app_bar_touch_height_and_back_button() {
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    let mut bar = AppBar::new("Title").on_back(move |_| flag.set(true));
    layout(&mut bar, Size::new(360.0, 80.0));
    assert!(bar.bounds().height() >= 44.0);
    dispatch(
        &mut bar,
        &Event::PointerDown {
            pos: Point::new(12.0, 20.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        Point::new(12.0, 20.0),
    );
    assert!(fired.get());
}

#[test]
fn router_back_pops_history() {
    let mut router = Router::new("home")
        .page("home", Label::new("home"))
        .page("detail", Label::new("detail"));
    layout(&mut router, Size::new(200.0, 200.0));
    let mut focusables = Vec::new();
    let mut cx = EventCx::new(&mut focusables);
    router.navigate("detail", &mut cx);
    assert_eq!(router.active(), "detail");
    dispatch(&mut router, &Event::Back, Point::ZERO);
    assert_eq!(router.active(), "home");
}

#[test]
fn dialog_and_overlay_consume_back() {
    let mut dlg = Dialog::new("Confirm").body(Label::new("Sure?")).open(true);
    layout(&mut dlg, Size::new(320.0, 480.0));
    assert!(dlg.is_open());
    dispatch(&mut dlg, &Event::Back, Point::ZERO);
    assert!(!dlg.is_open());

    let mut host = OverlayHost::new(Label::new("root"));
    host.push(Label::new("sheet"), None);
    layout(&mut host, Size::new(200.0, 200.0));
    assert_eq!(host.len(), 1);
    dispatch(&mut host, &Event::Back, Point::ZERO);
    assert!(host.is_empty());
}

#[test]
fn a11y_json_dump_matches_headless_tree() {
    let mut root = Column::new()
        .child(AppBar::new("mobile_hello"))
        .child(BottomNav::new(["Home", "About"]));
    layout(&mut root, Size::new(360.0, 200.0));
    let tree = A11yTree::from_root(&root);
    assert!(tree.find_role(Role::Heading).is_some());
    assert!(tree.find_role(Role::Navigation).is_some());
    let json = tree.to_json(None);
    assert!(json.contains("mobile_hello"));
    assert!(json.contains("Home"));
    let path = std::env::temp_dir().join("sylumo-a11y-headless.json");
    write_snapshot_to(&path, &tree, None).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, json);
    let _ = std::fs::remove_file(path);
}

struct Probe {
    inner: Rc<RefCell<NullPlatform>>,
}

impl Platform for Probe {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        self.inner.borrow_mut().create_window(opts)
    }
    fn destroy_window(&mut self, window: WindowHandle) {
        self.inner.borrow_mut().destroy_window(window)
    }
    fn poll_events(&mut self) -> Vec<Event> {
        self.inner.borrow_mut().poll_events()
    }
    fn wait_events(&mut self, timeout_ms: Option<u64>) -> Vec<Event> {
        self.inner.borrow_mut().wait_events(timeout_ms)
    }
    fn present(&mut self, window: WindowHandle, fb: &sylumo::gfx::Framebuffer) -> Result<()> {
        self.inner.borrow_mut().present(window, fb)
    }
    fn request_redraw(&mut self, window: WindowHandle) {
        self.inner.borrow_mut().request_redraw(window)
    }
    fn size(&self, window: WindowHandle) -> Size {
        self.inner.borrow().size(window)
    }
    fn set_title(&mut self, window: WindowHandle, title: &str) {
        self.inner.borrow_mut().set_title(window, title)
    }
    fn set_size(&mut self, window: WindowHandle, size: Size) {
        self.inner.borrow_mut().set_size(window, size)
    }
}

#[test]
fn first_present_marks_framebuffer_dirty() {
    let plat = Rc::new(RefCell::new(NullPlatform::new()));
    let mut app = Application::with_platform(Box::new(Probe {
        inner: plat.clone(),
    }))
    .window(WindowOptions::new("dirty").size(Size::new(80.0, 40.0)))
    .vsync(false);
    app.start(Label::new("dirty")).unwrap();
    let _ = app.pump().unwrap();
    let fb = plat.borrow().last_fb.clone().expect("presented");
    assert!(fb.dirty().is_some(), "present should keep the dirty union");
    assert!(fb.width() > 0);
}
