//! Headless platform for tests (framebuffer only).
//!
//! Supports multiple windows: handles are allocated per instance starting at `WindowHandle(1)`, so tests can enqueue events tagged with a window via [`NullPlatform::push_window_event`].

use crate::platform::{Platform, WindowHandle};
use std::collections::VecDeque;
use sylumo_core::error::Result;
use sylumo_core::geometry::{Insets, Point, Size};
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_ui::event::Event;
use sylumo_ui::event::{AppLifecycle, TouchId};

pub struct NullPlatform {
    events: VecDeque<(Option<WindowHandle>, Event)>,
    windows: Vec<(WindowHandle, Size)>,
    next: u64,
    size: Size,
    title: String,
    /// Last presented framebuffer (for tests).
    pub last_fb: Option<Framebuffer>,
    /// Windows that have been destroyed (for tests).
    pub destroyed: Vec<WindowHandle>,
    /// Each `present` call in order (for tests).
    pub presented: Vec<WindowHandle>,
    closed: bool,
    /// Safe-area insets reported to the application.
    pub safe_insets: Insets,
    /// On-screen keyboard insets reported to the application.
    pub ime_insets: Insets,
    /// Last soft-keyboard visibility requested by the application.
    pub soft_keyboard: bool,
    dark: bool,
}

impl NullPlatform {
    pub fn new() -> Self {
        Self {
            events: VecDeque::new(),
            windows: Vec::new(),
            next: 1,
            size: Size::new(800.0, 600.0),
            title: String::new(),
            last_fb: None,
            destroyed: Vec::new(),
            presented: Vec::new(),
            closed: false,
            safe_insets: Insets::ZERO,
            ime_insets: Insets::ZERO,
            soft_keyboard: false,
            dark: false,
        }
    }

    /// Enqueues a synthetic event (untagged: delivered to the focused / primary window).
    pub fn push_event(&mut self, event: Event) {
        self.events.push_back((None, event));
    }

    /// Enqueues a synthetic event for a specific window.
    pub fn push_window_event(&mut self, window: WindowHandle, event: Event) {
        self.events.push_back((Some(window), event));
    }

    /// Whether any window has ever been destroyed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Queues a touch contact and synthesizes the matching primary pointer events.
    pub fn push_touch_start(&mut self, id: TouchId, pos: Point, pressure: f32) {
        self.push_event(Event::TouchStart { id, pos, pressure });
        self.push_event(Event::PointerMove {
            pos,
            modifiers: Default::default(),
        });
        self.push_event(Event::PointerDown {
            pos,
            button: sylumo_ui::event::MouseButton::Left,
            modifiers: Default::default(),
        });
    }

    pub fn push_touch_move(&mut self, id: TouchId, pos: Point, pressure: f32) {
        self.push_event(Event::TouchMove { id, pos, pressure });
        self.push_event(Event::PointerMove {
            pos,
            modifiers: Default::default(),
        });
    }

    pub fn push_touch_end(&mut self, id: TouchId, pos: Point) {
        self.push_event(Event::TouchEnd { id, pos });
        self.push_event(Event::PointerUp {
            pos,
            button: sylumo_ui::event::MouseButton::Left,
            modifiers: Default::default(),
        });
    }

    pub fn push_lifecycle(&mut self, state: AppLifecycle) {
        self.push_event(Event::AppLifecycle { state });
    }

    pub fn set_insets(&mut self, safe: Insets, ime: Insets) {
        self.safe_insets = safe;
        self.ime_insets = ime;
        self.push_event(Event::InsetsChanged { safe, ime });
    }

    pub fn set_prefers_dark(&mut self, dark: bool) {
        self.dark = dark;
    }
}

impl Default for NullPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for NullPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        self.size = opts.size;
        self.title = opts.title.clone();
        let h = WindowHandle(self.next);
        self.next += 1;
        self.windows.push((h, opts.size));
        Ok(h)
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        self.closed = true;
        self.windows.retain(|(h, _)| *h != window);
        self.destroyed.push(window);
    }

    fn poll_events(&mut self) -> Vec<Event> {
        self.events.drain(..).map(|(_, e)| e).collect()
    }

    fn wait_events(&mut self, _timeout_ms: Option<u64>) -> Vec<Event> {
        self.poll_events()
    }

    fn poll_window_events(&mut self) -> Vec<(Option<WindowHandle>, Event)> {
        self.events.drain(..).collect()
    }

    fn wait_window_events(
        &mut self,
        _timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.poll_window_events()
    }

    fn set_title(&mut self, _window: WindowHandle, title: &str) {
        self.title = title.to_string();
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        self.size = size;
        if let Some(w) = self.windows.iter_mut().find(|(h, _)| *h == window) {
            w.1 = size;
        }
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        self.last_fb = Some(fb.clone());
        self.presented.push(window);
        Ok(())
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        self.events
            .push_back((Some(window), Event::RedrawRequested));
    }

    fn size(&self, window: WindowHandle) -> Size {
        self.windows
            .iter()
            .find(|(h, _)| *h == window)
            .map(|(_, s)| *s)
            .unwrap_or(self.size)
    }

    fn prefers_dark(&self) -> bool {
        self.dark
    }

    fn safe_insets(&self, _window: WindowHandle) -> Insets {
        self.safe_insets
    }

    fn ime_insets(&self, _window: WindowHandle) -> Insets {
        self.ime_insets
    }

    fn show_soft_keyboard(&mut self, _window: WindowHandle) {
        self.soft_keyboard = true;
    }

    fn hide_soft_keyboard(&mut self, _window: WindowHandle) {
        self.soft_keyboard = false;
    }
}
