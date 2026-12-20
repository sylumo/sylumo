use crate::error::Result;
use crate::event::{Event, EventCx, KeyCode};
use crate::focus::FocusManager;
use crate::geometry::{Insets, Point, Rect, Size};
use crate::gfx::Framebuffer;
use crate::layout::{Constraints, LayoutCx};
use crate::paint::{PaintCx, Painter};
use crate::style::{Cursor, Theme};
use crate::sys::platform::{Platform, WindowHandle};
use crate::sys::{NullPlatform, default_platform};
use crate::text::Font;
use crate::util::WidgetId;
use crate::widget::{BoxedWidget, Widget};
use crate::window::WindowOptions;
use std::time::{Duration, Instant};

/// Target frame interval when [`Application::vsync`] is enabled (60 Hz).
pub const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

/// Sleep remainder after a frame that took `elapsed` so frames stay at least `target` apart. Returns zero if the frame was already slow enough.
pub fn pace_remainder(elapsed: Duration, target: Duration) -> Duration {
    target.saturating_sub(elapsed)
}

#[cfg(feature = "a11y")]
use crate::a11y::A11yBridge;
use crate::a11y::A11yTree;

/// Runs a retained widget tree in a native or null window.
pub struct Application {
    platform: Box<dyn Platform>,
    theme: Theme,
    options: WindowOptions,
    /// Draw widget-bound outlines after painting.
    /// The initial value is `cfg!(feature = "debug-layout")`. `Ctrl+Shift+D` toggles it at runtime with or without that feature.
    debug_layout: bool,
    /// Frame pacing after present. See [`Application::vsync`].
    vsync: bool,
    #[cfg(feature = "a11y")]
    a11y: Box<dyn A11yBridge>,
    /// Focus last reported to the a11y bridge.
    #[cfg(feature = "a11y")]
    a11y_focus: Option<WidgetId>,
    runtime: Option<Runtime>,
    backgrounded: bool,
    keyboard_shown: bool,
}

impl Application {
    fn with_parts(platform: Box<dyn Platform>) -> Self {
        Self {
            platform,
            theme: Theme::util_dark(),
            options: WindowOptions::default(),
            debug_layout: cfg!(feature = "debug-layout"),
            vsync: true,
            #[cfg(feature = "a11y")]
            a11y: crate::a11y::default_bridge(),
            #[cfg(feature = "a11y")]
            a11y_focus: None,
            runtime: None,
            backgrounded: false,
            keyboard_shown: false,
        }
    }

    /// Creates an application with the default platform for this OS.
    pub fn new() -> Result<Self> {
        Ok(Self::with_parts(default_platform()?))
    }

    /// Headless application for tests.
    pub fn null() -> Self {
        Self::with_parts(Box::new(NullPlatform::new()))
    }

    /// Uses an explicit platform backend.
    pub fn with_platform(platform: Box<dyn Platform>) -> Self {
        Self::with_parts(platform)
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn window(mut self, options: WindowOptions) -> Self {
        self.options = options;
        self
    }

    /// Starts with the debug-layout overlay on or off. `Ctrl+Shift+D` still toggles it at runtime.
    pub fn debug_layout(mut self, on: bool) -> Self {
        self.debug_layout = on;
        self
    }

    /// Frame pacing, enabled by default.
    ///
    /// Backends present with a plain blit (X11 `XPutImage`, shm, GDI, CoreGraphics) that does not wait for vertical blank, so a busy UI could otherwise flood the CPU.
    /// With `vsync(true)` the loop sleeps the remainder of a 60 Hz frame ([`FRAME_INTERVAL`]) after present. This is software pacing, not a real vblank wait. Idle windows are unaffected because they block on events. Pass `false` to render as fast as possible, for example in benchmarks.
    pub fn vsync(mut self, on: bool) -> Self {
        self.vsync = on;
        self
    }

    /// Returns whether frame pacing is enabled. See [`Application::vsync`].
    pub fn vsync_enabled(&self) -> bool {
        self.vsync
    }

    /// Replaces the accessibility bridge (`a11y` feature).
    ///
    /// The bridge receives a fresh [`A11yTree`] after each paint and [`A11yBridge::focus_changed`] when keyboard focus moves. Independently, a JSON snapshot with the focused widget id is written to `$SYLUMO_A11Y_DUMP` or `$XDG_RUNTIME_DIR/sylumo-a11y-<pid>.json` for external tools. Android TalkBack and iOS VoiceOver read that snapshot. Desktop AT-SPI, UI Automation, and NSAccessibility IPC are not connected yet.
    #[cfg(feature = "a11y")]
    pub fn a11y_bridge(mut self, bridge: Box<dyn A11yBridge>) -> Self {
        self.a11y = bridge;
        self
    }

    /// Follows the OS dark-theme preference. If the platform reports [`Platform::prefers_dark`], switches to [`Theme::util_dark`] at startup.
    pub fn follow_system_theme(mut self) -> Self {
        if self.platform.prefers_dark() {
            self.theme = Theme::util_dark();
        }
        if self.platform.prefers_reduced_motion() {
            self.theme.reduce_motion = true;
        }
        self
    }

    /// Runs one root widget in one window until it closes. This blocks.
    ///
    /// Thin wrapper over [`Application::run_with`].
    pub fn run(self, root: impl Widget + 'static) -> Result<()> {
        let opts = self.options.clone();
        self.run_with(vec![(opts, Box::new(root) as BoxedWidget)])
    }

    /// Runs several top-level windows, each with its own root widget.
    ///
    /// Each window keeps independent layout, paint, focus, and pointer-capture state. Closing a window removes only that window. The loop ends when the last window closes or any widget calls [`EventCx::quit_app`].
    /// Widgets may open new windows during the run through [`EventCx::open_window`] and close their own window through [`EventCx::close_window`]. Backends that do not tag events with a window (see [`Platform::poll_window_events`]) deliver untagged events to the last window that had focus.
    pub fn run_with(mut self, roots: Vec<(WindowOptions, BoxedWidget)>) -> Result<()> {
        self.start_with(roots)?;
        while self.pump()? {}
        self.finish_runtime();
        Ok(())
    }

    /// Opens windows for `root` without entering a blocking loop. Pair with [`Application::pump`].
    pub fn start(&mut self, root: impl Widget + 'static) -> Result<()> {
        let opts = self.options.clone();
        self.start_with(vec![(opts, Box::new(root) as BoxedWidget)])
    }

    /// Opens one or more windows. See [`Application::start`].
    pub fn start_with(&mut self, roots: Vec<(WindowOptions, BoxedWidget)>) -> Result<()> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if roots.len() > 1 {
            return Err(crate::error::SylumoError::Platform(
                "mobile backends support a single fullscreen surface".into(),
            ));
        }
        install_debug_panic_hook();
        let mut slots: Vec<WindowSlot> = Vec::new();
        for (opts, root) in roots {
            let slot = self.open_slot(&opts, root)?;
            slots.push(slot);
        }
        self.runtime = Some(Runtime {
            slots,
            focused_idx: 0,
            running: true,
            last_tick: Instant::now(),
        });
        Ok(())
    }

    /// Runs one frame: wait or poll events, layout, paint, and present.
    ///
    /// Returns `false` when the application should exit. Desktop [`Application::run`] calls this in a loop.
    /// Mobile hosts that own the process (`CADisplayLink`, Android looper) call `pump` themselves.
    pub fn pump(&mut self) -> Result<bool> {
        let Some(rt) = self.runtime.as_ref() else {
            return Ok(false);
        };
        if !rt.running || rt.slots.is_empty() {
            return Ok(false);
        }

        let busy = rt.slots.iter().any(|s| s.needs_layout || s.needs_paint);
        let wait_ms = if self.backgrounded {
            Some(250)
        } else if busy {
            Some(0)
        } else {
            Some(16)
        };
        let mut tagged = self.platform.wait_window_events(wait_ms);
        let frame_start = Instant::now();
        let mut presented = false;

        let now = Instant::now();
        let dt = {
            let rt = self.runtime.as_mut().unwrap();
            let dt = now.duration_since(rt.last_tick).as_secs_f32().min(0.25);
            rt.last_tick = now;
            dt
        };

        coalesce_resizes_tagged(&mut tagged);

        // Layout before hit-testing so the first pointer/touch frame sees valid bounds.
        if !self.backgrounded {
            let slot_count = self.runtime.as_ref().unwrap().slots.len();
            for i in 0..slot_count {
                let handle = self.runtime.as_ref().unwrap().slots[i].handle;
                let dpi = render_dpi(self.platform.as_ref(), handle);
                let safe = self.platform.safe_insets(handle);
                let ime = self.platform.ime_insets(handle);
                let slot = &mut self.runtime.as_mut().unwrap().slots[i];
                if (dpi - slot.dpi).abs() > f32::EPSILON {
                    slot.dpi = dpi;
                    slot.needs_layout = true;
                }
                if slot.needs_layout {
                    let mut lcx = LayoutCx {
                        origin: Point::ZERO,
                        theme: &self.theme,
                        scale: dpi,
                        safe_insets: safe,
                        ime_insets: ime,
                    };
                    let _ = slot.root.layout(&mut lcx, Constraints::tight(slot.size));
                    slot.needs_layout = false;
                    slot.invalidate_all();
                }
            }
        }

        let slot_len = self.runtime.as_ref().unwrap().slots.len();
        let mut focused_idx = self.runtime.as_ref().unwrap().focused_idx;
        let mut per_slot: Vec<Vec<Event>> = (0..slot_len).map(|_| Vec::new()).collect();
        for (h, ev) in tagged {
            let idx = h
                .and_then(|h| {
                    self.runtime
                        .as_ref()
                        .unwrap()
                        .slots
                        .iter()
                        .position(|s| s.handle == h)
                })
                .unwrap_or(focused_idx.min(slot_len.saturating_sub(1)));
            if matches!(ev, Event::WindowFocus { focused: true }) {
                focused_idx = idx;
            }
            match &ev {
                Event::AppLifecycle { state } => {
                    use crate::event::AppLifecycle;
                    match state {
                        AppLifecycle::Background | AppLifecycle::Inactive => {
                            self.backgrounded = true;
                        }
                        AppLifecycle::Foreground | AppLifecycle::Active => {
                            self.backgrounded = false;
                            if let Some(rt) = self.runtime.as_mut() {
                                for slot in rt.slots.iter_mut() {
                                    slot.invalidate_all();
                                }
                            }
                        }
                    }
                }
                Event::InsetsChanged { .. } | Event::Orientation { .. } => {
                    if let Some(rt) = self.runtime.as_mut()
                        && let Some(slot) = rt.slots.get_mut(idx)
                    {
                        slot.needs_layout = true;
                        slot.invalidate_all();
                    }
                }
                _ => {}
            }
            per_slot[idx].push(ev);
        }
        if !self.backgrounded {
            for evs in per_slot.iter_mut() {
                evs.push(Event::Tick { dt });
            }
        }
        self.runtime.as_mut().unwrap().focused_idx = focused_idx;

        let mut spawn: Vec<(WindowOptions, BoxedWidget)> = Vec::new();
        let mut closed: Vec<usize> = Vec::new();
        let mut toggle_debug = false;
        let mut running = true;
        for (idx, evs) in per_slot.into_iter().enumerate() {
            let handle = self.runtime.as_ref().unwrap().slots[idx].handle;
            let scale = self.platform.scale(handle).dpi;
            for event in evs {
                let mut out = SlotOutcome::default();
                let is_back = matches!(event, Event::Back);
                process_event(
                    self.platform.as_mut(),
                    &mut self.runtime.as_mut().unwrap().slots[idx],
                    event,
                    dt,
                    scale,
                    &mut self.keyboard_shown,
                    &mut out,
                );
                if is_back && !out.handled {
                    out.quit = true;
                }
                spawn.append(&mut out.spawn);
                if out.toggle_debug_layout {
                    toggle_debug = true;
                }
                if out.close {
                    closed.push(idx);
                    break;
                }
                if out.quit {
                    running = false;
                    break;
                }
            }
            if !running {
                break;
            }
        }
        self.runtime.as_mut().unwrap().running = running;

        if toggle_debug {
            self.debug_layout = !self.debug_layout;
            for slot in self.runtime.as_mut().unwrap().slots.iter_mut() {
                slot.invalidate_all();
            }
        }

        closed.sort_unstable();
        closed.dedup();
        for idx in closed.into_iter().rev() {
            let slot = self.runtime.as_mut().unwrap().slots.remove(idx);
            self.platform.destroy_window(slot.handle);
            let rt = self.runtime.as_mut().unwrap();
            if rt.focused_idx > idx || rt.focused_idx >= rt.slots.len() {
                rt.focused_idx = rt.focused_idx.saturating_sub(1);
            }
        }
        if self.runtime.as_ref().unwrap().slots.is_empty() {
            self.runtime.as_mut().unwrap().running = false;
            return Ok(false);
        }

        for (opts, root) in spawn {
            let slot = self.open_slot(&opts, root)?;
            self.runtime.as_mut().unwrap().slots.push(slot);
        }

        if !running {
            return Ok(false);
        }

        if self.backgrounded {
            return Ok(true);
        }

        let slot_count = self.runtime.as_ref().unwrap().slots.len();
        for i in 0..slot_count {
            let handle = self.runtime.as_ref().unwrap().slots[i].handle;
            let dpi = render_dpi(self.platform.as_ref(), handle);
            let safe = self.platform.safe_insets(handle);
            let ime = self.platform.ime_insets(handle);
            {
                let slot = &mut self.runtime.as_mut().unwrap().slots[i];
                if (dpi - slot.dpi).abs() > f32::EPSILON {
                    slot.dpi = dpi;
                    slot.needs_layout = true;
                }
                if slot.needs_layout {
                    let mut lcx = LayoutCx {
                        origin: Point::ZERO,
                        theme: &self.theme,
                        scale: dpi,
                        safe_insets: safe,
                        ime_insets: ime,
                    };
                    let _ = slot.root.layout(&mut lcx, Constraints::tight(slot.size));
                    slot.needs_layout = false;
                    slot.invalidate_all();
                }
            }

            if self.runtime.as_ref().unwrap().slots[i].needs_paint {
                let slot = &mut self.runtime.as_mut().unwrap().slots[i];
                let (pw, ph) = physical_size(slot.size, dpi);
                slot.fb.resize(pw, ph);
                slot.fb.clear(self.theme.background);
                slot.painter.clear();
                let pcx = PaintCx {
                    theme: &self.theme,
                    focus: slot.fm.focus,
                    scale: dpi,
                    safe_insets: safe,
                    ime_insets: ime,
                };
                slot.root.paint(&pcx, &mut slot.painter);
                if self.debug_layout {
                    sylumo_ui::debug_outlines(&mut slot.painter, slot.root.as_ref(), &self.theme);
                }
                slot.painter
                    .rasterize_scaled(&mut slot.fb, &Font::new(), dpi);
                let damage = slot.damage.take();
                let narrowed = if self.debug_layout {
                    None
                } else {
                    damage.partial()
                };
                if let Some(r) = narrowed {
                    slot.fb.set_dirty(Some(physical_damage(r, dpi)));
                } else {
                    slot.fb.mark_full_dirty();
                }
                self.platform.present(handle, &slot.fb)?;
                presented = true;
                slot.needs_paint = false;
            }
            if i == 0 {
                let slot_ptr = &self.runtime.as_ref().unwrap().slots[0] as *const WindowSlot;
                // Safety: dump and bridge publish only read the slot and mutate Application a11y state.
                self.publish_a11y(unsafe { &*slot_ptr }, presented);
            }
        }

        if self.vsync && presented {
            let rest = pace_remainder(frame_start.elapsed(), FRAME_INTERVAL);
            if !rest.is_zero() {
                std::thread::sleep(rest);
            }
        }
        Ok(self
            .runtime
            .as_ref()
            .is_some_and(|rt| rt.running && !rt.slots.is_empty()))
    }

    fn finish_runtime(&mut self) {
        #[cfg(feature = "a11y")]
        {
            self.a11y.shutdown();
            if std::env::var("SYLUMO_A11Y_DUMP").map_or(true, |v| v.is_empty()) {
                if let Some(p) = crate::a11y::snapshot_path() {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        if let Some(mut rt) = self.runtime.take() {
            for slot in rt.slots.drain(..) {
                self.platform.destroy_window(slot.handle);
            }
        }
    }

    /// Writes the JSON accessibility snapshot after a presented frame and, with feature `a11y`, updates the in-process bridge.
    ///
    /// `repainted` is true when a frame was just presented. Focus changes are reported even without a repaint when the bridge is enabled.
    fn publish_a11y(&mut self, slot: &WindowSlot, repainted: bool) {
        let focus = slot.fm.focus;
        #[cfg(feature = "a11y")]
        let focus_changed = focus != self.a11y_focus;
        #[cfg(not(feature = "a11y"))]
        let focus_changed = false;
        if !repainted && !focus_changed {
            return;
        }
        let tree = A11yTree::from_root_with_focus(slot.root.as_ref(), focus);
        #[cfg(feature = "a11y")]
        if repainted {
            self.a11y.update(&tree);
        }
        #[cfg(feature = "a11y")]
        if focus_changed {
            self.a11y_focus = focus;
            self.a11y.focus_changed(focus);
        }
        if repainted {
            // Best-effort: an unwritable runtime directory must never break the UI.
            let _ = crate::a11y::write_snapshot(&tree, focus);
            if let Some(path) = self.platform.a11y_dump_path() {
                let _ = crate::a11y::write_snapshot_to(&path, &tree, focus);
            }
            if let Some(node) = tree.nodes.first() {
                self.platform.publish_a11y_label(&node.semantics.label);
            }
        }
    }

    fn open_slot(&mut self, opts: &WindowOptions, root: BoxedWidget) -> Result<WindowSlot> {
        let handle = self.platform.create_window(opts)?;
        let mut size = self.platform.size(handle);
        if size.width < 1.0 || size.height < 1.0 {
            size = opts.size;
        }
        let dpi = render_dpi(self.platform.as_ref(), handle);
        let (pw, ph) = physical_size(size, dpi);
        Ok(WindowSlot {
            handle,
            root,
            size,
            dpi,
            fb: Framebuffer::new(pw, ph),
            painter: Painter::new(),
            fm: FocusManager::new(),
            capture: None,
            hover: None,
            pointer: Point::ZERO,
            cursor: Cursor::Default,
            from_touch: false,
            needs_layout: true,
            needs_paint: true,
            damage: Damage::Full,
            focusables: Vec::new(),
        })
    }

    /// Renders one headless frame into a framebuffer for tests.
    pub fn render_once(theme: &Theme, size: Size, root: &mut dyn Widget) -> Result<Framebuffer> {
        Self::render_once_scaled(theme, size, 1.0, root)
    }

    /// Like [`Application::render_once`] at HiDPI factor `dpi`. `size` is logical, and the returned framebuffer is `size * dpi` physical pixels.
    pub fn render_once_scaled(
        theme: &Theme,
        size: Size,
        dpi: f32,
        root: &mut dyn Widget,
    ) -> Result<Framebuffer> {
        let dpi = sanitize_dpi(dpi);
        let (pw, ph) = physical_size(size, dpi);
        let mut fb = Framebuffer::new(pw, ph);
        fb.clear(theme.background);
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme,
            scale: dpi,
            safe_insets: Insets::ZERO,
            ime_insets: Insets::ZERO,
        };
        let _ = root.layout(&mut lcx, Constraints::tight(size));
        let mut painter = Painter::new();
        let pcx = PaintCx {
            theme,
            focus: None,
            scale: dpi,
            safe_insets: Insets::ZERO,
            ime_insets: Insets::ZERO,
        };
        root.paint(&pcx, &mut painter);
        #[cfg(feature = "debug-layout")]
        sylumo_ui::debug_outlines(&mut painter, &*root, theme);
        painter.rasterize_scaled(&mut fb, &Font::new(), dpi);
        Ok(fb)
    }

    /// Dispatches one synthetic event for tests or the null platform.
    pub fn dispatch_event(
        root: &mut dyn Widget,
        event: &Event,
        focus: &mut Option<WidgetId>,
        capture: &mut Option<WidgetId>,
        pointer: Point,
    ) -> bool {
        let mut focusables = Vec::new();
        let mut ecx = EventCx::new(&mut focusables);
        ecx.pointer = pointer;
        ecx.focus = *focus;
        ecx.capture = *capture;
        if let Event::Tick { dt } = event {
            ecx.dt = *dt;
        }
        let _ = root.event(&mut ecx, event);
        *focus = ecx.focus;
        *capture = ecx.capture;
        ecx.needs_redraw || ecx.quit
    }

    /// Like [`Application::dispatch_event`], but returns everything the widget tree requested, including clipboard text, redraw, quit, focus traps, and collected focusables.
    pub fn dispatch_event_outcome(
        root: &mut dyn Widget,
        event: &Event,
        focus: &mut Option<WidgetId>,
        capture: &mut Option<WidgetId>,
        pointer: Point,
    ) -> DispatchOutcome {
        let mut focusables = Vec::new();
        let mut ecx = EventCx::new(&mut focusables);
        ecx.pointer = pointer;
        ecx.focus = *focus;
        ecx.capture = *capture;
        if let Event::Tick { dt } = event {
            ecx.dt = *dt;
        }
        let result = root.event(&mut ecx, event);
        *focus = ecx.focus;
        *capture = ecx.capture;
        let out = DispatchOutcome {
            handled: result == crate::event::EventResult::Handled,
            needs_redraw: ecx.needs_redraw,
            quit: ecx.quit,
            clipboard_set: ecx.clipboard_set.take(),
            push_focus_trap: ecx.push_focus_trap,
            pop_focus_trap: ecx.pop_focus_trap,
            cursor: ecx.cursor,
            ime_position: ecx.ime_position,
            focusables: Vec::new(),
        };
        DispatchOutcome {
            focusables: std::mem::take(&mut focusables),
            ..out
        }
    }
}

/// Guard against zero or NaN scale factors from a backend.
fn sanitize_dpi(dpi: f32) -> f32 {
    if dpi.is_finite() && dpi > 0.0 {
        dpi
    } else {
        1.0
    }
}

/// DPI used to size the framebuffer. Uses the platform scale when it supports a physical-pixel framebuffer ([`Platform::physical_framebuffer`]), otherwise 1.0.
fn render_dpi(platform: &dyn Platform, handle: WindowHandle) -> f32 {
    if platform.physical_framebuffer() {
        sanitize_dpi(platform.scale(handle).dpi)
    } else {
        1.0
    }
}

/// Physical framebuffer size for logical `size` at `dpi`, rounded and at least 1.
fn physical_size(size: Size, dpi: f32) -> (u32, u32) {
    (
        (size.width * dpi).round().max(1.0) as u32,
        (size.height * dpi).round().max(1.0) as u32,
    )
}

/// Result of one headless event dispatch.
#[derive(Debug, Clone, PartialEq)]
pub struct DispatchOutcome {
    /// Whether the root returned `Handled`.
    pub handled: bool,
    pub needs_redraw: bool,
    pub quit: bool,
    /// Text that widgets asked to place on the clipboard.
    pub clipboard_set: Option<String>,
    /// Modal focus trap pushed by this event.
    pub push_focus_trap: Option<WidgetId>,
    /// Modal focus trap popped by this event.
    pub pop_focus_trap: Option<WidgetId>,
    pub cursor: crate::style::Cursor,
    /// IME candidate-window anchor requested by the focused text widget.
    pub ime_position: Option<Point>,
    /// Focusable widgets registered during dispatch, in Tab order.
    pub focusables: Vec<WidgetId>,
}

struct Runtime {
    slots: Vec<WindowSlot>,
    focused_idx: usize,
    running: bool,
    last_tick: Instant,
}

/// One live top-level window: native handle, root widget, and per-window UI state.
struct WindowSlot {
    handle: WindowHandle,
    root: BoxedWidget,
    size: Size,
    /// Physical pixels per logical pixel used for the last frame.
    dpi: f32,
    /// Framebuffer in physical pixels (`size * dpi`).
    fb: Framebuffer,
    painter: Painter,
    fm: FocusManager,
    capture: Option<WidgetId>,
    hover: Option<WidgetId>,
    pointer: Point,
    cursor: Cursor,
    from_touch: bool,
    needs_layout: bool,
    needs_paint: bool,
    /// Pending damage since the last present.
    damage: Damage,
    focusables: Vec<WidgetId>,
}

impl WindowSlot {
    fn invalidate_all(&mut self) {
        self.needs_paint = true;
        self.damage = Damage::Full;
    }

    /// Repaint and report only `rect` as changed, in logical pixels.
    fn invalidate_rect(&mut self, rect: Rect) {
        self.needs_paint = true;
        self.damage.add(rect);
    }
}

/// Pending window damage: none, a union of reported rects, or the full window.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Damage {
    None,
    Rect(Rect),
    Full,
}

impl Damage {
    fn add(&mut self, r: Rect) {
        *self = match *self {
            Damage::Full => Damage::Full,
            Damage::None => Damage::Rect(r),
            Damage::Rect(d) => Damage::Rect(d.union(r)),
        };
    }

    fn take(&mut self) -> Damage {
        std::mem::replace(self, Damage::None)
    }

    /// Reported rect when damage is partial, neither full nor empty.
    fn partial(self) -> Option<Rect> {
        match self {
            Damage::Rect(r) => Some(r),
            _ => None,
        }
    }
}

/// Converts a logical damage rect to physical framebuffer pixels, rounding outward and adding a 1px antialiasing margin.
fn physical_damage(r: Rect, dpi: f32) -> Rect {
    let x0 = (r.left() * dpi).floor() - 1.0;
    let y0 = (r.top() * dpi).floor() - 1.0;
    let x1 = (r.right() * dpi).ceil() + 1.0;
    let y1 = (r.bottom() * dpi).ceil() + 1.0;
    Rect::from_xywh(x0.max(0.0), y0.max(0.0), x1 - x0.max(0.0), y1 - y0.max(0.0))
}

/// In debug builds, prints panics to stderr with a `sylumo:` prefix and location, then runs the previous hook so test harnesses and user hooks still work. Installed at most once per process.
fn install_debug_panic_hook() {
    if !cfg!(debug_assertions) {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let loc = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "<unknown>".into());
            let msg = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "<non-string payload>".into());
            eprintln!("sylumo: panic at {loc}: {msg}");
            prev(info);
        }));
    });
}

/// Actions requested of the application loop while handling one event.
#[derive(Default)]
struct SlotOutcome {
    close: bool,
    quit: bool,
    /// `Ctrl+Shift+D` toggles the debug-layout overlay.
    toggle_debug_layout: bool,
    spawn: Vec<(WindowOptions, BoxedWidget)>,
    handled: bool,
}

/// Dispatches one event into a window's widget tree and applies side effects such as cursor, clipboard, IME position, focus traps, and redraw flags.
fn process_event(
    platform: &mut dyn Platform,
    slot: &mut WindowSlot,
    event: Event,
    dt: f32,
    scale: f32,
    keyboard_shown: &mut bool,
    out: &mut SlotOutcome,
) {
    match &event {
        Event::WindowClose => {
            out.close = true;
            return;
        }
        Event::WindowResize { size: s } => {
            slot.size = *s;
            slot.needs_layout = true;
            slot.needs_paint = true;
            slot.damage = Damage::Full;
            return;
        }
        Event::RedrawRequested => {
            slot.needs_paint = true;
            slot.damage = Damage::Full;
            return;
        }
        Event::Back if *keyboard_shown => {
            platform.hide_soft_keyboard(slot.handle);
            *keyboard_shown = false;
            slot.fm.focus = None;
            slot.needs_layout = true;
            slot.needs_paint = true;
            slot.damage = Damage::Full;
            out.handled = true;
            return;
        }
        Event::KeyDown {
            key: KeyCode::Char(c),
            modifiers,
            ..
        } if c.eq_ignore_ascii_case(&'d') && modifiers.ctrl && modifiers.shift => {
            out.toggle_debug_layout = true;
            return;
        }
        Event::WindowFocus { focused } => {
            if *focused {
                slot.fm.restore_window(slot.handle.0);
            } else {
                slot.fm.store_window(slot.handle.0);
            }
        }
        Event::PointerMove { pos, .. }
        | Event::PointerDown { pos, .. }
        | Event::PointerUp { pos, .. }
        | Event::PointerScroll { pos, .. } => {
            slot.pointer = *pos;
        }
        Event::TouchStart { pos, .. }
        | Event::TouchMove { pos, .. }
        | Event::TouchEnd { pos, .. } => {
            slot.pointer = *pos;
            slot.from_touch = true;
        }
        Event::TouchCancel { .. } => {
            slot.from_touch = true;
        }
        _ => {}
    }
    if matches!(event, Event::PointerUp { .. }) && slot.from_touch {
        slot.hover = None;
        slot.from_touch = false;
    }

    // Read the OS clipboard only on a paste shortcut, because a read may query another process.
    let wants_paste = matches!(
        &event,
        Event::KeyDown { key: KeyCode::Char('v'), modifiers, .. }
            if modifiers.ctrl || modifiers.meta
    );
    let clip = if wants_paste {
        platform.clipboard_get()
    } else {
        None
    };

    // Pointer events recompute the hover cursor from scratch. Other events keep the currently shown cursor.
    let is_pointer = matches!(
        &event,
        Event::PointerMove { .. }
            | Event::PointerDown { .. }
            | Event::PointerUp { .. }
            | Event::PointerScroll { .. }
    );

    slot.focusables.clear();
    let mut ecx = EventCx {
        pointer: slot.pointer,
        focus: slot.fm.focus,
        capture: slot.capture,
        hover: slot.hover,
        needs_redraw: false,
        quit: false,
        cursor: if is_pointer {
            Cursor::Default
        } else {
            slot.cursor
        },
        clipboard_set: None,
        clipboard_get: clip,
        ime_preedit: String::new(),
        ime_position: None,
        dt,
        scale,
        push_focus_trap: None,
        pop_focus_trap: None,
        focus_next: None,
        new_windows: Vec::new(),
        close_window: false,
        damage: None,
        file_dialog: None,
        focusables: &mut slot.focusables,
        safe_insets: platform.safe_insets(slot.handle),
        ime_insets: platform.ime_insets(slot.handle),
        from_touch: slot.from_touch,
    };

    if let Event::KeyDown {
        key: KeyCode::Tab,
        modifiers,
        ..
    } = &event
    {
        // Collect focusable widgets with a zero-length tick.
        let _ = slot.root.event(&mut ecx, &Event::Tick { dt: 0.0 });
        if !ecx.focusables.is_empty() {
            let list = ecx.focusables.clone();
            slot.fm.focus = ecx.focus;
            if let Some(next) = slot.fm.tab_next(&list, modifiers.shift) {
                ecx.set_focus(next);
            }
            slot.capture = ecx.capture;
            slot.hover = ecx.hover;
            slot.fm.focus = ecx.focus;
            if ecx.needs_redraw {
                // Assign fields rather than `&mut slot` because `ecx` still holds `focusables`.
                slot.needs_paint = true;
                slot.damage = Damage::Full;
            }
            return;
        }
    }

    let result = slot.root.event(&mut ecx, &event);
    out.handled = result == crate::event::EventResult::Handled;

    // Focus traps requested by widgets such as modal dialogs.
    // Push restores the focus that was current before this event; pop restores it.
    let new_focus = ecx.focus;
    if let Some(owner) = ecx.push_focus_trap.take() {
        slot.fm.push_trap(owner); // Remembers focus from before the event.
        slot.fm.focus = new_focus;
    } else {
        slot.fm.focus = new_focus;
    }
    if let Some(owner) = ecx.pop_focus_trap.take()
        && slot.fm.trap_owner() == Some(owner)
    {
        slot.fm.pop_trap(owner);
        ecx.needs_redraw = true;
    }
    slot.capture = ecx.capture;
    slot.hover = ecx.hover;

    if ecx.cursor != slot.cursor {
        slot.cursor = ecx.cursor;
        platform.set_cursor(slot.handle, slot.cursor);
    }

    if let Some(text) = ecx.clipboard_set.take() {
        platform.clipboard_set(&text);
    }
    if let Some(pos) = ecx.ime_position.take() {
        platform.set_ime_position(slot.handle, pos);
        if !*keyboard_shown {
            platform.show_soft_keyboard(slot.handle);
            *keyboard_shown = true;
        }
    } else if slot.fm.focus.is_none() && *keyboard_shown {
        platform.hide_soft_keyboard(slot.handle);
        *keyboard_shown = false;
    }
    if ecx.quit {
        out.quit = true;
    }
    if ecx.close_window {
        out.close = true;
    }
    out.spawn.append(&mut ecx.new_windows);
    let file_dialog = ecx.file_dialog.take();
    // Capture flags and drop `ecx`, which holds `slot.focusables`, then mark dirty.
    let mut needs_redraw = ecx.needs_redraw;
    let damage = ecx.damage.take();
    drop(ecx);
    if let Some(req) = file_dialog {
        platform.note_file_widget(req.widget);
        let chosen = match req.kind {
            crate::event::FileDialogKind::OpenFile => platform.open_file_dialog(slot.handle),
            crate::event::FileDialogKind::OpenFolder => platform.open_folder_dialog(slot.handle),
        };
        if let Some(path) = chosen {
            let delivered = Event::FileDialog {
                widget: req.widget,
                path: path.to_string_lossy().into_owned(),
            };
            slot.focusables.clear();
            let mut follow = EventCx {
                pointer: slot.pointer,
                focus: slot.fm.focus,
                capture: slot.capture,
                hover: slot.hover,
                needs_redraw: false,
                quit: false,
                cursor: slot.cursor,
                clipboard_set: None,
                clipboard_get: None,
                ime_preedit: String::new(),
                ime_position: None,
                dt,
                scale,
                push_focus_trap: None,
                pop_focus_trap: None,
                focus_next: None,
                new_windows: Vec::new(),
                close_window: false,
                damage: None,
                file_dialog: None,
                focusables: &mut slot.focusables,
                safe_insets: platform.safe_insets(slot.handle),
                ime_insets: platform.ime_insets(slot.handle),
                from_touch: slot.from_touch,
            };
            let _ = slot.root.event(&mut follow, &delivered);
            slot.fm.focus = follow.focus;
            slot.capture = follow.capture;
            slot.hover = follow.hover;
            if follow.needs_redraw {
                needs_redraw = true;
            }
            if follow.quit {
                out.quit = true;
            }
        } else {
            needs_redraw = true;
        }
    }
    if needs_redraw {
        slot.needs_layout = true;
        slot.invalidate_all();
    } else if let Some(r) = damage {
        slot.invalidate_rect(r);
    }
}

/// Window-tagged form of resize coalescing. Keeps only the last resize for each window.
fn coalesce_resizes_tagged(events: &mut Vec<(Option<WindowHandle>, Event)>) {
    let mut keep = vec![true; events.len()];
    for i in 0..events.len() {
        if !matches!(events[i].1, Event::WindowResize { .. }) {
            continue;
        }
        let later = events[i + 1..]
            .iter()
            .any(|(h, e)| *h == events[i].0 && matches!(e, Event::WindowResize { .. }));
        if later {
            keep[i] = false;
        }
    }
    let mut it = keep.into_iter();
    events.retain(|_| it.next().unwrap_or(true));
}

/// Keeps only the last `WindowResize` in a batch. Earlier resizes are stale.
#[cfg(test)]
fn coalesce_resizes(events: &mut Vec<Event>) {
    let last = events
        .iter()
        .rposition(|e| matches!(e, Event::WindowResize { .. }));
    if let Some(last) = last {
        let mut i = 0;
        events.retain(|e| {
            let keep = !matches!(e, Event::WindowResize { .. }) || i == last;
            i += 1;
            keep
        });
    }
}

pub type AppWindow = WindowHandle;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "debug-layout")]
    #[test]
    fn debug_layout_outlines_widget_bounds() {
        use crate::widget::ColoredBox;
        let theme = Theme::util_light();
        let fill = crate::color::Color::from_rgb(10, 20, 30);
        let mut b = ColoredBox::new(fill);
        let fb = Application::render_once(&theme, Size::new(16.0, 16.0), &mut b).unwrap();
        let px = |x: usize, y: usize| {
            let i = (y * fb.width() as usize + x) * 4;
            [fb.pixels()[i], fb.pixels()[i + 1], fb.pixels()[i + 2]]
        };
        assert_ne!(px(0, 0), [10, 20, 30]);
        assert_eq!(px(8, 8), [10, 20, 30]);
    }

    #[test]
    fn vsync_flag_defaults_on_and_toggles() {
        let app = Application::null();
        assert!(app.vsync_enabled());
        let app = app.vsync(false);
        assert!(!app.vsync_enabled());
        assert!(app.vsync(true).vsync_enabled());
    }

    #[test]
    fn pace_remainder_sleeps_only_the_difference() {
        let t = FRAME_INTERVAL;
        assert_eq!(pace_remainder(Duration::ZERO, t), t);
        assert_eq!(
            pace_remainder(Duration::from_millis(10), t),
            t - Duration::from_millis(10)
        );
        assert_eq!(pace_remainder(Duration::from_millis(40), t), Duration::ZERO);
    }

    #[test]
    fn physical_size_rounds_logical_times_dpi() {
        assert_eq!(physical_size(Size::new(100.0, 50.0), 1.0), (100, 50));
        assert_eq!(physical_size(Size::new(100.0, 50.5), 2.0), (200, 101));
        assert_eq!(physical_size(Size::new(0.0, 0.0), 2.0), (1, 1));
        assert_eq!(sanitize_dpi(0.0), 1.0);
        assert_eq!(sanitize_dpi(f32::NAN), 1.0);
    }

    #[test]
    fn render_once_scaled_allocates_physical_fb_and_rasterizes_at_dpi() {
        use crate::widget::ColoredBox;
        let theme = Theme::util_light();
        let mut one = ColoredBox::new(crate::color::Color::from_rgb(255, 0, 0));
        let fb1 =
            Application::render_once_scaled(&theme, Size::new(20.0, 10.0), 1.0, &mut one).unwrap();
        let mut two = ColoredBox::new(crate::color::Color::from_rgb(255, 0, 0));
        let fb2 =
            Application::render_once_scaled(&theme, Size::new(20.0, 10.0), 2.0, &mut two).unwrap();
        assert_eq!((fb1.width(), fb1.height()), (20, 10));
        assert_eq!((fb2.width(), fb2.height()), (40, 20));
        let px =
            |fb: &Framebuffer, x: usize, y: usize| fb.pixels()[(y * fb.width() as usize + x) * 4];
        assert_eq!(px(&fb2, 39, 19), px(&fb1, 19, 9));
    }

    #[test]
    fn coalesce_tagged_is_per_window() {
        let (a, b) = (WindowHandle(1), WindowHandle(2));
        let mut ev = vec![
            (
                Some(a),
                Event::WindowResize {
                    size: Size::new(1.0, 1.0),
                },
            ),
            (
                Some(b),
                Event::WindowResize {
                    size: Size::new(5.0, 5.0),
                },
            ),
            (
                Some(a),
                Event::WindowResize {
                    size: Size::new(2.0, 2.0),
                },
            ),
        ];
        coalesce_resizes_tagged(&mut ev);
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].0, Some(b));
        assert_eq!(
            ev[1],
            (
                Some(a),
                Event::WindowResize {
                    size: Size::new(2.0, 2.0)
                }
            )
        );
    }

    #[test]
    fn coalesce_keeps_last_resize() {
        let mut ev = vec![
            Event::WindowResize {
                size: Size::new(1.0, 1.0),
            },
            Event::RedrawRequested,
            Event::WindowResize {
                size: Size::new(2.0, 2.0),
            },
            Event::Tick { dt: 0.016 },
        ];
        coalesce_resizes(&mut ev);
        assert_eq!(ev.len(), 3);
        assert_eq!(
            ev[1],
            Event::WindowResize {
                size: Size::new(2.0, 2.0)
            }
        );
    }
}
