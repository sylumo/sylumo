//! Headless mobile contract: synthetic touch, safe area, and background present.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use sylumo::Result;
use sylumo::event::{AppLifecycle, Event, MouseButton, TouchId};
use sylumo::geometry::{Insets, Point, Size};
use sylumo::prelude::*;
use sylumo::sys::NullPlatform;
use sylumo::sys::platform::{Platform, WindowHandle};
use sylumo::widget::Widget;
use sylumo::window::WindowOptions;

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
    fn poll_window_events(&mut self) -> Vec<(Option<WindowHandle>, Event)> {
        self.inner.borrow_mut().poll_window_events()
    }
    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.inner.borrow_mut().wait_window_events(timeout_ms)
    }
    fn set_title(&mut self, window: WindowHandle, title: &str) {
        self.inner.borrow_mut().set_title(window, title)
    }
    fn set_size(&mut self, window: WindowHandle, size: Size) {
        self.inner.borrow_mut().set_size(window, size)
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
    fn safe_insets(&self, window: WindowHandle) -> Insets {
        self.inner.borrow().safe_insets(window)
    }
    fn ime_insets(&self, window: WindowHandle) -> Insets {
        self.inner.borrow().ime_insets(window)
    }
}

#[test]
fn synthetic_touch_clicks_like_the_mouse() {
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    let plat = Rc::new(RefCell::new(NullPlatform::new()));
    plat.borrow_mut()
        .push_touch_start(TouchId(1), Point::new(100.0, 40.0), 1.0);
    plat.borrow_mut()
        .push_touch_end(TouchId(1), Point::new(100.0, 40.0));
    plat.borrow_mut().push_event(Event::WindowClose);

    let mut app = Application::with_platform(Box::new(Probe {
        inner: plat.clone(),
    }))
    .window(WindowOptions::new("touch").size(Size::new(200.0, 80.0)))
    .vsync(false);
    app.start(Center::new(
        Button::new("Go").on_click(move |_| flag.set(true)),
    ))
    .unwrap();
    while app.pump().unwrap() {}
    assert!(fired.get());
}

#[test]
fn background_skips_present() {
    let plat = Rc::new(RefCell::new(NullPlatform::new()));
    plat.borrow_mut().push_lifecycle(AppLifecycle::Background);
    plat.borrow_mut().push_event(Event::RedrawRequested);

    let mut app = Application::with_platform(Box::new(Probe {
        inner: plat.clone(),
    }))
    .window(WindowOptions::new("bg").size(Size::new(80.0, 40.0)))
    .vsync(false);
    app.start(Label::new("bg")).unwrap();
    // First pump may present the initial frame before the queued Background is the only event...
    // Drain the initial frame, then queue Background and ensure the next pump does not present.
    let _ = app.pump().unwrap();
    let presented_after_first = plat.borrow().presented.len();
    plat.borrow_mut().push_lifecycle(AppLifecycle::Background);
    plat.borrow_mut().push_event(Event::RedrawRequested);
    let _ = app.pump().unwrap();
    assert_eq!(plat.borrow().presented.len(), presented_after_first);
}

#[test]
fn safe_area_uses_platform_insets() {
    let mut root = SafeArea::new(Label::new("inset"));
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx::new(Point::ZERO, &theme, 1.0);
    lcx.safe_insets = Insets {
        top: 24.0,
        right: 0.0,
        bottom: 16.0,
        left: 0.0,
    };
    root.layout(
        &mut lcx,
        sylumo::layout::Constraints::tight(Size::new(120.0, 200.0)),
    );
    let child = root.child_widgets()[0].bounds();
    assert_eq!(child.top(), 24.0);
}

#[test]
fn pointer_click_still_works() {
    let fired = Rc::new(Cell::new(false));
    let flag = fired.clone();
    let mut btn = Button::new("Go").on_click(move |_| flag.set(true));
    let theme = Theme::util_light();
    let mut lcx = sylumo::layout::LayoutCx::new(Point::ZERO, &theme, 1.0);
    btn.layout(
        &mut lcx,
        sylumo::layout::Constraints::loose(Size::new(200.0, 40.0)),
    );
    let mut focus = None;
    let mut capture = None;
    let pos = Point::new(8.0, 8.0);
    Application::dispatch_event(
        &mut btn,
        &Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    Application::dispatch_event(
        &mut btn,
        &Event::PointerUp {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        &mut focus,
        &mut capture,
        pos,
    );
    assert!(fired.get());
}
