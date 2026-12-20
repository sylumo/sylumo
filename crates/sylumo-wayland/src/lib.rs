//! Linux Wayland backend (software `wl_shm` rendering, xdg-shell).
//!
//! Compiles on Unix. Non-Unix targets see an empty library.
//!
//! The Wayland client is hand-written and does not link `libwayland`. Socket I/O uses libc FFI (`poll`, `mmap`, `memfd_create`).
//!
//! Optional protocols, bound only when the compositor advertises them:
//!
//! | Protocol | Purpose |
//! |----------|---------|
//! | `zxdg_decoration_manager_v1` | Request **server-side** decorations (`WindowOptions::decorated`). The compositor's answer is available via [`WaylandPlatform::decoration_mode`]; when that is [`DecorationMode::ClientSide`] (GNOME/mutter) or the protocol is missing, the application must draw its own title bar - wrap the root in `WindowChrome`. |
//! | `zwp_text_input_manager_v3` | IME: `preedit_string` -> [`Event::ImePreedit`], `commit_string` -> [`Event::ImeCommit`]; [`Platform::set_ime_position`] -> `set_cursor_rectangle`. |
//! | `wl_data_device` (drag offers) | `enter`/`motion`/`leave`/`drop` -> [`Event::DragEnter`] / `DragOver` / `DragLeave` / `Drop` with `text/uri-list` file paths or text. |
//! | `wp_fractional_scale_manager_v1` + `wp_viewporter` | [`Platform::scale`] = `preferred_scale / 120`; otherwise fall back to integer `wl_output` scale + `set_buffer_scale`. |
//!
//! [`Platform::set_cursor`] draws small built-in cursor images into a `wl_shm` buffer (see `cursor.rs`); no cursor theme is loaded.
//!
//! Known gaps: text-input `surrounding_text` is always sent empty (the `Platform` API does not expose editor contents), so `delete_surrounding_text` is ignored, and text-input is enabled for the entire focused surface rather than only while a text field is focused.

#![cfg(unix)]

mod cursor;
mod wire;

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Point, Scale, Size};
use sylumo_core::style::Cursor;
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{Event, KeyCode, Modifiers, MouseButton};

use wire::{
    Connection, DECORATION_CLIENT_SIDE, DECORATION_SERVER_SIDE, DND_ACTION_COPY, MOD_ALT, MOD_CTRL,
    MOD_META, MOD_SHIFT, ObjectKind, ShmMapping, ShmPoolBuffer, WL_POINTER_AXIS_HORIZONTAL_SCROLL,
    WL_POINTER_AXIS_VERTICAL_SCROLL, WL_SHM_FORMAT_ARGB8888, WL_SHM_FORMAT_XRGB8888, WaylandEvent,
};

/// Who draws the window frame (`zxdg_toplevel_decoration_v1.configure`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationMode {
    /// The compositor draws the title bar / borders.
    ServerSide,
    /// The application draws its own (use `WindowChrome`).
    ClientSide,
}

struct WlWindow {
    handle: WindowHandle,
    surface_id: u32,
    xdg_surface_id: u32,
    xdg_toplevel_id: u32,
    pool_id: u32,
    buffer_id: u32,
    width: u32,
    height: u32,
    configured: bool,
    shm: Option<ShmMapping>,
    pointer_x: f32,
    pointer_y: f32,
    /// `wl_output` objects this surface currently overlaps.
    outputs: Vec<u32>,
    /// `zxdg_toplevel_decoration_v1` (0 = protocol unavailable).
    decoration_id: u32,
    /// Last mode configured by the compositor.
    decoration_mode: Option<DecorationMode>,
    /// `wp_fractional_scale_v1` (0 = unavailable).
    fractional_id: u32,
    /// `wp_viewport` used with fractional scale (0 = unavailable).
    viewport_id: u32,
    /// Last `preferred_scale` in 120ths of a unit.
    frac_scale: Option<u32>,
    cursor: Cursor,
    /// Last position passed to `set_ime_position`.
    ime_pos: Option<Point>,
}

/// Cursor surface plus shm buffers for the built-in cursor images.
struct CursorState {
    surface_id: u32,
    pool_id: u32,
    shm: Option<ShmMapping>,
    /// Integer scale the buffers were drawn at.
    scale: u32,
    /// One `wl_buffer` per slot of [`cursor::ALL`].
    buffers: Vec<u32>,
    /// `(cursor, pointer-enter serial)` last sent to the compositor.
    applied: Option<(Cursor, u32)>,
}

/// Drag-and-drop session driven by `wl_data_device.enter`.
struct DndState {
    offer: u32,
    window: Option<WindowHandle>,
    mime: Option<String>,
    paths: Vec<String>,
    text: String,
    pos: Point,
}

/// How long to wait for a DnD payload while the drag is still hovering.
const DND_ENTER_TIMEOUT: Duration = Duration::from_millis(250);

/// How long `clipboard_get` waits for the selection owner to write the data.
const CLIPBOARD_TIMEOUT: Duration = Duration::from_millis(500);

const URI_LIST_MIME: &str = "text/uri-list";

/// MIME types we offer / accept for text, in preference order.
const TEXT_MIMES: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
];

/// Wayland platform using the hand-written wire protocol (does not link `libwayland`).
pub struct WaylandPlatform {
    conn: Connection,
    windows: Vec<WlWindow>,
    surface_to_handle: HashMap<u32, WindowHandle>,
    next_id: u64,
    pending: VecDeque<(Option<WindowHandle>, Event)>,
    present_buf: Vec<u8>,
    scroll_pending: (f32, f32),
    /// Window under the pointer (tags pointer/keyboard events).
    focus: Option<WindowHandle>,
    /// `wl_data_source` we currently own (clipboard), if any.
    source_id: Option<u32>,
    /// Text served for `source_id`.
    clipboard_text: Option<String>,
    dark_cache: Cell<Option<bool>>,
    cursor: Option<CursorState>,
    /// Surface that currently holds `zwp_text_input_v3` focus.
    ti_surface: Option<u32>,
    ti_preedit: String,
    ti_pending_preedit: Option<String>,
    ti_pending_commit: Option<String>,
    dnd: Option<DndState>,
}

impl WaylandPlatform {
    /// Connects to the default Wayland compositor.
    pub fn connect() -> Result<Self> {
        Ok(Self::from_connection(Connection::connect()?))
    }

    /// Builds the platform on top of an established connection.
    pub(crate) fn from_connection(conn: Connection) -> Self {
        Self {
            conn,
            windows: Vec::new(),
            surface_to_handle: HashMap::new(),
            next_id: 1,
            pending: VecDeque::new(),
            present_buf: Vec::new(),
            scroll_pending: (0.0, 0.0),
            focus: None,
            source_id: None,
            clipboard_text: None,
            dark_cache: Cell::new(None),
            cursor: None,
            ti_surface: None,
            ti_preedit: String::new(),
            ti_pending_preedit: None,
            ti_pending_commit: None,
            dnd: None,
        }
    }

    /// Who draws the frame of `window`: `None` until the compositor answers, or when `zxdg_decoration_manager_v1` is missing - in both cases draw your own title bar (`WindowChrome`).
    pub fn decoration_mode(&self, window: WindowHandle) -> Option<DecorationMode> {
        self.find(window).and_then(|w| w.decoration_mode)
    }

    /// Whether the compositor advertised `zxdg_decoration_manager_v1`.
    pub fn has_decoration_protocol(&self) -> bool {
        self.conn.decoration_manager_id != 0
    }

    /// Queues an event tagged with the focused window.
    fn push(&mut self, e: Event) {
        let w = self.focus;
        self.pending.push_back((w, e));
    }

    /// Integer scale of the window: the largest scale of outputs it overlaps, otherwise the largest of all outputs, otherwise 1.
    fn scale_for(&self, w: Option<&WlWindow>) -> i32 {
        let on_window = w
            .map(|w| {
                w.outputs
                    .iter()
                    .filter_map(|o| self.conn.outputs.get(o))
                    .copied()
                    .max()
            })
            .unwrap_or(None);
        on_window
            .or_else(|| self.conn.outputs.values().copied().max())
            .unwrap_or(1)
            .max(1)
    }

    /// Effective (possibly fractional) scale of the window: the compositor's `preferred_scale / 120` when `wp_fractional_scale_v1` + `wp_viewport` are in use, otherwise integer `wl_output` scale.
    fn scale_factor(&self, w: Option<&WlWindow>) -> f32 {
        match w {
            Some(w) if w.viewport_id != 0 => match w.frac_scale {
                Some(n) => (n as f32 / 120.0).max(0.25),
                None => self.scale_for(Some(w)) as f32,
            },
            other => self.scale_for(other) as f32,
        }
    }

    /// Whether `w` is rendered through a fractional-scale viewport.
    fn fractional_active(w: &WlWindow) -> bool {
        w.viewport_id != 0 && w.frac_scale.is_some()
    }

    /// `(buffer width, buffer height, wl_surface buffer_scale)` in physical pixels.
    fn buffer_dims(&self, w: &WlWindow) -> (u32, u32, u32) {
        if Self::fractional_active(w) {
            let s = Scale::new(self.scale_factor(Some(w)));
            (
                s.to_physical(w.width as f32).max(1) as u32,
                s.to_physical(w.height as f32).max(1) as u32,
                1,
            )
        } else {
            let s = self.scale_for(Some(w)).max(1) as u32;
            (w.width * s, w.height * s, s)
        }
    }

    /// Queues an event for a specific window.
    fn push_to(&mut self, window: Option<WindowHandle>, e: Event) {
        self.pending.push_back((window, e));
    }

    fn modifiers(&self) -> Modifiers {
        let m = self.conn.keyboard_mods;
        Modifiers {
            shift: m & MOD_SHIFT != 0,
            ctrl: m & MOD_CTRL != 0,
            alt: m & MOD_ALT != 0,
            meta: m & MOD_META != 0,
        }
    }

    fn find(&self, handle: WindowHandle) -> Option<&WlWindow> {
        self.windows.iter().find(|w| w.handle == handle)
    }

    fn find_mut(&mut self, handle: WindowHandle) -> Option<&mut WlWindow> {
        self.windows.iter_mut().find(|w| w.handle == handle)
    }

    fn map_button(btn: u32) -> MouseButton {
        match btn {
            0x110 => MouseButton::Left,   // BTN_LEFT
            0x111 => MouseButton::Right,  // BTN_RIGHT
            0x112 => MouseButton::Middle, // BTN_MIDDLE
            n => MouseButton::Other(n as u8),
        }
    }

    fn map_key(key: u32) -> KeyCode {
        match key {
            1 => KeyCode::Escape,
            28 => KeyCode::Enter,
            15 => KeyCode::Tab,
            14 => KeyCode::Backspace,
            111 => KeyCode::Delete,
            105 => KeyCode::Left,
            106 => KeyCode::Right,
            103 => KeyCode::Up,
            108 => KeyCode::Down,
            102 => KeyCode::Home,
            107 => KeyCode::End,
            104 => KeyCode::PageUp,
            109 => KeyCode::PageDown,
            57 => KeyCode::Space,
            59..=70 => KeyCode::F((key - 58) as u8),
            k if (2..=13).contains(&k)
                || (16..=25).contains(&k)
                || (30..=40).contains(&k)
                || (43..=50).contains(&k) =>
            {
                let ch = evdev_to_char(k);
                KeyCode::Char(ch.to_ascii_lowercase())
            }
            _ => KeyCode::Unknown,
        }
    }

    fn text_from_key(key: u32) -> Option<char> {
        let ch = evdev_to_char(key);
        if ch.is_control() { None } else { Some(ch) }
    }

    fn dispatch(&mut self, ev: WaylandEvent) {
        match ev {
            WaylandEvent::XdgWmBasePing { serial } => {
                let _ = self.conn.xdg_pong(serial);
            }
            WaylandEvent::XdgSurfaceConfigure { id, serial } => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.xdg_surface_id == id) {
                    let xdg = w.xdg_surface_id;
                    let surface = w.surface_id;
                    w.configured = true;
                    let _ = self.conn.xdg_ack_configure(xdg, serial);
                    let _ = self.conn.write_surface_commit(surface);
                    let _ = self.conn.flush();
                }
            }
            WaylandEvent::XdgToplevelConfigure { id, width, height } => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.xdg_toplevel_id == id) {
                    let nw = if width > 0 { width as u32 } else { w.width };
                    let nh = if height > 0 { height as u32 } else { w.height };
                    if w.width != nw || w.height != nh {
                        w.width = nw.max(1);
                        w.height = nh.max(1);
                        let h = w.handle;
                        let size = Size::new(w.width as f32, w.height as f32);
                        self.pending
                            .push_back((Some(h), Event::WindowResize { size }));
                    }
                }
            }
            WaylandEvent::XdgToplevelClose { id } => {
                let h = self
                    .windows
                    .iter()
                    .find(|w| w.xdg_toplevel_id == id)
                    .map(|w| w.handle);
                self.pending.push_back((h, Event::WindowClose));
            }
            WaylandEvent::SurfaceEnter { surface_id, output } => {
                if let Some(&handle) = self.surface_to_handle.get(&surface_id) {
                    if let Some(w) = self.find_mut(handle)
                        && !w.outputs.contains(&output)
                    {
                        w.outputs.push(output);
                    }
                    // Scale may have changed: let the application re-query and redraw.
                    self.pending
                        .push_back((Some(handle), Event::RedrawRequested));
                }
            }
            WaylandEvent::SurfaceLeave { surface_id, output } => {
                if let Some(&handle) = self.surface_to_handle.get(&surface_id)
                    && let Some(w) = self.find_mut(handle)
                {
                    w.outputs.retain(|o| *o != output);
                }
            }
            WaylandEvent::OutputScale { .. } => {
                // `conn.outputs` is already updated; redraw every window.
                let hs: Vec<WindowHandle> = self.windows.iter().map(|w| w.handle).collect();
                for h in hs {
                    self.pending.push_back((Some(h), Event::RedrawRequested));
                }
            }
            WaylandEvent::DataSourceSend { id, mime, fd } => {
                let text = if self.source_id == Some(id) && TEXT_MIMES.contains(&mime.as_str()) {
                    self.clipboard_text.clone()
                } else {
                    None
                };
                match text {
                    Some(text) => {
                        // Write on a helper thread: the reader may be slow and the pipe buffer is small.
                        std::thread::spawn(move || {
                            use std::io::Write;
                            use std::os::unix::io::FromRawFd;
                            // Safety: we own `fd` (received via SCM_RIGHTS).
                            let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
                            let _ = f.write_all(text.as_bytes());
                        });
                    }
                    None => wire::close_fd(fd),
                }
            }
            WaylandEvent::DataSourceCancelled { id } => {
                if self.source_id == Some(id) {
                    self.source_id = None;
                    self.clipboard_text = None;
                }
                self.conn.data_source_destroy(id);
                let _ = self.conn.flush();
            }
            WaylandEvent::PointerEnter { surface_id, x, y } => {
                if let Some(&handle) = self.surface_to_handle.get(&surface_id) {
                    self.focus = Some(handle);
                    if let Some(w) = self.find_mut(handle) {
                        w.pointer_x = x;
                        w.pointer_y = y;
                    }
                    // The compositor forgets the cursor on every enter.
                    if let Some(c) = self.cursor.as_mut() {
                        c.applied = None;
                    }
                    self.apply_cursor(handle);
                }
                self.push(Event::WindowFocus { focused: true });
            }
            WaylandEvent::PointerLeave => {
                self.push(Event::WindowFocus { focused: false });
            }
            WaylandEvent::PointerMotion { x, y } => {
                let focus = self.focus;
                if let Some(w) = self
                    .windows
                    .iter_mut()
                    .find(|w| Some(w.handle) == focus)
                    .or(None)
                {
                    w.pointer_x = x;
                    w.pointer_y = y;
                }
                let modifiers = self.modifiers();
                self.push(Event::PointerMove {
                    pos: Point::new(x, y),
                    modifiers,
                });
            }
            WaylandEvent::PointerButton { button, state } => {
                let pos = self.pointer_pos();
                let mods = self.modifiers();
                let btn = Self::map_button(button);
                if state == 0 {
                    self.push(Event::PointerUp {
                        pos,
                        button: btn,
                        modifiers: mods,
                    });
                } else {
                    self.push(Event::PointerDown {
                        pos,
                        button: btn,
                        modifiers: mods,
                    });
                }
            }
            WaylandEvent::PointerAxis { axis, value } => match axis {
                WL_POINTER_AXIS_VERTICAL_SCROLL => {
                    self.scroll_pending.1 += -value * 24.0;
                }
                WL_POINTER_AXIS_HORIZONTAL_SCROLL => {
                    self.scroll_pending.0 += value * 24.0;
                }
                _ => {}
            },
            WaylandEvent::KeyboardKey { key, state } => {
                let code = Self::map_key(key + 8); // evdev offset.
                let mods = self.modifiers();
                if state == 1 {
                    if let Some(ch) = Self::text_from_key(key + 8)
                        && !mods.ctrl
                        && !mods.meta
                    {
                        self.push(Event::TextInput { ch });
                    }
                    self.push(Event::KeyDown {
                        key: code,
                        modifiers: mods,
                        repeat: false,
                    });
                } else {
                    self.push(Event::KeyUp {
                        key: code,
                        modifiers: mods,
                    });
                }
            }
            WaylandEvent::KeyboardModifiers { .. } => {}
            WaylandEvent::DecorationConfigure { id, mode } => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.decoration_id == id) {
                    w.decoration_mode = match mode {
                        DECORATION_SERVER_SIDE => Some(DecorationMode::ServerSide),
                        DECORATION_CLIENT_SIDE => Some(DecorationMode::ClientSide),
                        _ => None,
                    };
                }
            }
            WaylandEvent::FractionalScale { id, scale } => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.fractional_id == id) {
                    let scale = scale.max(1);
                    if w.frac_scale != Some(scale) {
                        w.frac_scale = Some(scale);
                        let h = w.handle;
                        // Re-query `scale()` and redraw at the new size.
                        self.pending.push_back((Some(h), Event::RedrawRequested));
                    }
                }
            }
            WaylandEvent::TextInputEnter { surface_id } => self.text_input_enter(surface_id),
            WaylandEvent::TextInputLeave { surface_id } => {
                if self.ti_surface == Some(surface_id) {
                    self.text_input_leave();
                }
            }
            WaylandEvent::TextInputPreedit { text } => self.ti_pending_preedit = Some(text),
            WaylandEvent::TextInputCommit { text } => {
                self.ti_pending_commit = Some(text);
            }
            WaylandEvent::TextInputDelete { .. } => {
                // We never advertise surrounding text, so there is nothing to delete.
            }
            WaylandEvent::TextInputDone { .. } => self.text_input_done(),
            WaylandEvent::DndEnter {
                surface_id,
                x,
                y,
                offer,
                serial,
            } => {
                self.dnd_enter(surface_id, Point::new(x, y), offer, serial);
            }
            WaylandEvent::DndMotion { x, y } => {
                if let Some(d) = self.dnd.as_mut() {
                    d.pos = Point::new(x, y);
                    let (w, pos) = (d.window, d.pos);
                    self.push_to(w, Event::DragOver { pos });
                }
            }
            WaylandEvent::DndLeave => {
                if let Some(d) = self.dnd.take() {
                    if d.offer != 0 {
                        self.conn.destroy_offer(d.offer);
                        let _ = self.conn.flush();
                    }
                    self.push_to(d.window, Event::DragLeave);
                }
            }
            WaylandEvent::DndDrop => self.dnd_drop(),
            _ => {}
        }
    }

    // ---- text-input-v3 -------------------------------------------------

    fn text_input_enter(&mut self, surface_id: u32) {
        if self.conn.text_input_id == 0 {
            return;
        }
        self.ti_surface = Some(surface_id);
        self.ti_pending_preedit = None;
        self.ti_pending_commit = None;
        let pos = self
            .surface_to_handle
            .get(&surface_id)
            .and_then(|h| self.find(*h))
            .and_then(|w| w.ime_pos);
        let _ = self.conn.text_input_enable();
        // The Platform API has no editor contents: advertise an empty buffer.
        let _ = self.conn.text_input_set_surrounding("", 0, 0);
        let _ = self.conn.text_input_set_content_type(0, 0); // none / normal.
        if let Some(p) = pos {
            let _ = self
                .conn
                .text_input_set_cursor_rect(p.x as i32, p.y as i32, 1, 1);
        }
        let _ = self.conn.text_input_commit();
        let _ = self.conn.flush();
    }

    fn text_input_leave(&mut self) {
        let window = self
            .ti_surface
            .take()
            .and_then(|s| self.surface_to_handle.get(&s).copied());
        let _ = self.conn.text_input_disable();
        let _ = self.conn.text_input_commit();
        let _ = self.conn.flush();
        self.ti_pending_preedit = None;
        self.ti_pending_commit = None;
        if !self.ti_preedit.is_empty() {
            self.ti_preedit.clear();
            self.push_to(
                window,
                Event::ImePreedit {
                    text: String::new(),
                },
            );
        }
    }

    /// Applies double-buffered state (`zwp_text_input_v3.done`): a commit replaces the preedit, then the new preedit (if any) is shown.
    fn text_input_done(&mut self) {
        let window = self
            .ti_surface
            .and_then(|s| self.surface_to_handle.get(&s).copied());
        let new_preedit = self.ti_pending_preedit.take().unwrap_or_default();
        if let Some(text) = self.ti_pending_commit.take() {
            if !self.ti_preedit.is_empty() {
                self.ti_preedit.clear();
                self.push_to(
                    window,
                    Event::ImePreedit {
                        text: String::new(),
                    },
                );
            }
            if !text.is_empty() {
                self.push_to(window, Event::ImeCommit { text });
            }
        }
        if new_preedit != self.ti_preedit {
            self.ti_preedit = new_preedit.clone();
            self.push_to(window, Event::ImePreedit { text: new_preedit });
        }
    }

    // ---- drag and drop -------------------------------------------------

    /// Reads the payload of `offer` for `mime` (pipe + `wl_data_offer.receive`).
    fn receive_offer(&mut self, offer: u32, mime: &str, timeout: Duration) -> Option<Vec<u8>> {
        let (rd, wr) = wire::make_pipe().ok()?;
        if self.conn.offer_receive(offer, mime, wr).is_err() || self.conn.flush().is_err() {
            wire::close_fd(rd);
            wire::close_fd(wr);
            return None;
        }
        wire::close_fd(wr); // The owner now holds its own copy.
        wire::read_fd_to_end(rd, timeout)
    }

    /// Fetches `(file paths, text)` for a DnD offer.
    fn dnd_payload(&mut self, offer: u32, mime: &str, timeout: Duration) -> (Vec<String>, String) {
        let Some(bytes) = self.receive_offer(offer, mime, timeout) else {
            return (Vec::new(), String::new());
        };
        let text = String::from_utf8_lossy(&bytes)
            .trim_end_matches('\0')
            .to_owned();
        if mime == URI_LIST_MIME {
            let (paths, other) = parse_uri_list(&text);
            if paths.is_empty() {
                (Vec::new(), other.join("\n"))
            } else {
                (paths, String::new())
            }
        } else {
            (Vec::new(), text)
        }
    }

    fn dnd_enter(&mut self, surface_id: u32, pos: Point, offer: u32, serial: u32) {
        let window = self.surface_to_handle.get(&surface_id).copied();
        if let Some(old) = self.dnd.take()
            && old.offer != 0
            && old.offer != offer
        {
            self.conn.destroy_offer(old.offer);
        }
        let mut state = DndState {
            offer,
            window,
            mime: None,
            paths: Vec::new(),
            text: String::new(),
            pos,
        };
        if offer != 0 {
            let mimes = self.conn.offers.get(&offer).cloned().unwrap_or_default();
            state.mime = [URI_LIST_MIME]
                .iter()
                .chain(TEXT_MIMES.iter())
                .find(|m| mimes.iter().any(|o| o == *m))
                .map(|m| (*m).to_owned());
            let _ = self.conn.offer_accept(offer, serial, state.mime.as_deref());
            if self.conn.data_manager_version >= 3 {
                let _ = self
                    .conn
                    .offer_set_actions(offer, DND_ACTION_COPY, DND_ACTION_COPY);
            }
            let _ = self.conn.flush();
            if let Some(mime) = state.mime.clone() {
                let (paths, text) = self.dnd_payload(offer, &mime, DND_ENTER_TIMEOUT);
                state.paths = paths;
                state.text = text;
            }
        }
        let ev = Event::DragEnter {
            pos,
            paths: state.paths.clone(),
            text: state.text.clone(),
        };
        self.dnd = Some(state);
        self.push_to(window, ev);
    }

    fn dnd_drop(&mut self) {
        let Some(mut d) = self.dnd.take() else { return };
        if d.offer != 0 {
            // The hover-time fetch may have been too slow: retry now that the source has committed the drop.
            if d.paths.is_empty()
                && d.text.is_empty()
                && let Some(mime) = d.mime.clone()
            {
                let (paths, text) = self.dnd_payload(d.offer, &mime, CLIPBOARD_TIMEOUT);
                d.paths = paths;
                d.text = text;
            }
            let action = self.conn.offer_actions.get(&d.offer).copied().unwrap_or(0);
            if self.conn.data_manager_version >= 3 && action != 0 && d.mime.is_some() {
                let _ = self.conn.offer_finish(d.offer);
            }
            self.conn.destroy_offer(d.offer);
            let _ = self.conn.flush();
        }
        let ev = Event::Drop {
            pos: d.pos,
            paths: d.paths,
            text: d.text,
        };
        self.push_to(d.window, ev);
    }

    // ---- cursor --------------------------------------------------------

    /// Sends the compositor the requested cursor for `window` (needs the serial of the last `wl_pointer.enter`).
    fn apply_cursor(&mut self, handle: WindowHandle) {
        let Some(w) = self.find(handle) else { return };
        let cursor = w.cursor;
        let scale = self.scale_factor(Some(w)).ceil().max(1.0) as u32;
        let serial = self.conn.pointer_serial;
        if self.conn.pointer_id == 0 || serial == 0 {
            return;
        }
        if self.cursor.as_ref().and_then(|c| c.applied) == Some((cursor, serial)) {
            return;
        }
        if self.ensure_cursor_buffers(scale).is_err() {
            return;
        }
        let Some(cs) = self.cursor.as_mut() else {
            return;
        };
        let buffer = cs.buffers[cursor::slot(cursor)];
        let surface = cs.surface_id;
        cs.applied = Some((cursor, serial));
        let (hx, hy) = cursor::hotspot(cursor);
        let n = cursor::CURSOR_SIZE as i32;
        let _ = self.conn.write_request_u32(surface, 8, scale); // set_buffer_scale
        let _ = self.conn.write_attach(surface, buffer, 0, 0);
        let _ = self.conn.write_damage(surface, 0, 0, n, n);
        let _ = self.conn.write_surface_commit(surface);
        let _ = self.conn.pointer_set_cursor(serial, surface, hx, hy);
        let _ = self.conn.flush();
    }

    /// Creates (or redraws at a new `scale`) the cursor surface and its buffers.
    fn ensure_cursor_buffers(&mut self, scale: u32) -> Result<()> {
        if self
            .cursor
            .as_ref()
            .is_some_and(|c| c.scale == scale && !c.buffers.is_empty())
        {
            return Ok(());
        }
        let mut cs = match self.cursor.take() {
            Some(mut c) => {
                self.free_cursor_buffers(&mut c);
                c
            }
            None => {
                let id = self.conn.alloc_id(ObjectKind::Surface);
                self.conn.compositor_create_surface(id)?;
                CursorState {
                    surface_id: id,
                    pool_id: 0,
                    shm: None,
                    scale,
                    buffers: Vec::new(),
                    applied: None,
                }
            }
        };
        let n = (cursor::CURSOR_SIZE * scale) as usize;
        let one = n * n * 4;
        let mut map = match ShmMapping::create(one * cursor::ALL.len()) {
            Ok(m) => m,
            Err(e) => {
                self.cursor = Some(cs);
                return Err(e);
            }
        };
        for (i, c) in cursor::ALL.iter().enumerate() {
            map.as_slice_mut()[i * one..(i + 1) * one].copy_from_slice(&cursor::render(*c, scale));
        }
        let pool = self.conn.alloc_id(ObjectKind::ShmPool);
        self.conn.write_shm_create_pool(
            self.conn.shm_id,
            pool,
            map.fd,
            (one * cursor::ALL.len()) as i32,
        )?;
        let mut buffers = Vec::new();
        for i in 0..cursor::ALL.len() {
            let b = self.conn.alloc_id(ObjectKind::Buffer);
            self.conn.write_shm_pool_buffer(ShmPoolBuffer {
                pool,
                buffer_id: b,
                offset: (i * one) as i32,
                width: n as i32,
                height: n as i32,
                stride: (n * 4) as i32,
                format: WL_SHM_FORMAT_ARGB8888,
            })?;
            buffers.push(b);
        }
        cs.pool_id = pool;
        cs.shm = Some(map);
        cs.scale = scale;
        cs.buffers = buffers;
        cs.applied = None;
        self.cursor = Some(cs);
        Ok(())
    }

    fn free_cursor_buffers(&mut self, c: &mut CursorState) {
        for b in c.buffers.drain(..) {
            self.conn.destroy_object(b);
        }
        if c.pool_id != 0 {
            let _ = self.conn.write_message(c.pool_id, 1, &[], &[]);
            self.conn.objects.remove(&c.pool_id);
            c.pool_id = 0;
        }
        c.shm = None;
    }

    fn drain(&mut self) {
        loop {
            match self.conn.read_messages() {
                Ok(evs) if !evs.is_empty() => {
                    for ev in evs {
                        self.dispatch(ev);
                    }
                }
                Ok(_) => break,
                Err(_) => break,
            }
        }
        if self.scroll_pending.0 != 0.0 || self.scroll_pending.1 != 0.0 {
            let pos = self.pointer_pos();
            let (delta_x, delta_y) = self.scroll_pending;
            let modifiers = self.modifiers();
            self.push(Event::PointerScroll {
                pos,
                delta_x,
                delta_y,
                modifiers,
            });
            self.scroll_pending = (0.0, 0.0);
        }
    }

    fn pointer_pos(&self) -> Point {
        self.windows
            .iter()
            .find(|w| Some(w.handle) == self.focus)
            .or_else(|| self.windows.first())
            .map(|w| Point::new(w.pointer_x, w.pointer_y))
            .unwrap_or(Point::ZERO)
    }

    fn ensure_shm(&mut self, w: &mut WlWindow) -> Result<()> {
        let (pw, ph, _) = self.buffer_dims(w);
        Self::ensure_shm_on(&mut self.conn, w, pw, ph)
    }

    /// Allocates an shm pool for a `pw * ph` buffer (physical pixels; the surface itself stays in logical units).
    fn ensure_shm_on(conn: &mut Connection, w: &mut WlWindow, pw: u32, ph: u32) -> Result<()> {
        let stride = (pw * 4) as usize;
        let size = stride * ph as usize;
        if w.shm.as_ref().map(|s| s.len) == Some(size) {
            return Ok(());
        }
        let map = ShmMapping::create(size)?;
        if w.pool_id != 0 {
            let _ = conn.write_message(w.pool_id, 1, &[], &[]); // wl_shm_pool.destroy
            conn.objects.remove(&w.pool_id);
        }
        let pool = conn.alloc_id(ObjectKind::ShmPool);
        w.pool_id = pool;
        // Safety: the memfd is valid for creating a wl_shm pool.
        conn.write_shm_create_pool(conn.shm_id, pool, map.fd, size as i32)?;
        w.shm = Some(map);
        if w.buffer_id != 0 {
            let _ = conn.write_message(w.buffer_id, 0, &[], &[]); // wl_buffer.destroy
            conn.objects.remove(&w.buffer_id);
            w.buffer_id = 0;
        }
        conn.flush()?;
        Ok(())
    }
}

/// Percent-decodes a URI path component (malformed escapes are kept literally).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Splits a `text/uri-list` body into local file paths and other URIs.
/// Comment lines (`#`) and empty lines are skipped; `file://[host]/path` is decoded.
fn parse_uri_list(list: &str) -> (Vec<String>, Vec<String>) {
    let mut paths = Vec::new();
    let mut other = Vec::new();
    for line in list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        match line.strip_prefix("file://") {
            Some(rest) => {
                // Skip the optional authority ("localhost") up to the first '/'.
                let path = rest.find('/').map(|i| &rest[i..]).unwrap_or(rest);
                paths.push(percent_decode(path));
            }
            None => other.push(line.to_owned()),
        }
    }
    (paths, other)
}

fn evdev_to_char(key: u32) -> char {
    const MAP: &[(u32, char)] = &[
        (2, '1'),
        (3, '2'),
        (4, '3'),
        (5, '4'),
        (6, '5'),
        (7, '6'),
        (8, '7'),
        (9, '8'),
        (10, '9'),
        (11, '0'),
        (16, 'q'),
        (17, 'w'),
        (18, 'e'),
        (19, 'r'),
        (20, 't'),
        (21, 'y'),
        (22, 'u'),
        (23, 'i'),
        (24, 'o'),
        (25, 'p'),
        (30, 'a'),
        (31, 's'),
        (32, 'd'),
        (33, 'f'),
        (34, 'g'),
        (35, 'h'),
        (36, 'j'),
        (37, 'k'),
        (38, 'l'),
        (39, ';'),
        (40, '\''),
        (43, '\\'),
        (44, 'z'),
        (45, 'x'),
        (46, 'c'),
        (47, 'v'),
        (48, 'b'),
        (49, 'n'),
        (50, 'm'),
        (51, ','),
        (52, '.'),
        (53, '/'),
        (41, '`'),
        (12, '-'),
        (13, '='),
        (26, '['),
        (27, ']'),
    ];
    for &(k, c) in MAP {
        if k == key {
            return c;
        }
    }
    '?'
}

impl Drop for WaylandPlatform {
    fn drop(&mut self) {
        for w in &self.windows {
            self.conn.destroy_object(w.fractional_id);
            self.conn.destroy_object(w.viewport_id);
            self.conn.destroy_object(w.decoration_id);
            let _ = self.conn.write_message(w.xdg_toplevel_id, 0, &[], &[]);
            let _ = self.conn.write_message(w.xdg_surface_id, 0, &[], &[]);
            let _ = self.conn.write_message(w.surface_id, 0, &[], &[]);
        }
        let _ = self.conn.flush();
    }
}

impl Platform for WaylandPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        let width = opts.size.width.max(1.0) as u32;
        let height = opts.size.height.max(1.0) as u32;

        let surface_id = self.conn.alloc_id(ObjectKind::Surface);
        let xdg_surface_id = self.conn.alloc_id(ObjectKind::XdgSurface);
        let xdg_toplevel_id = self.conn.alloc_id(ObjectKind::XdgToplevel);

        self.conn.compositor_create_surface(surface_id)?;
        self.conn
            .xdg_get_surface(self.conn.xdg_wm_base_id, surface_id, xdg_surface_id)?;
        self.conn
            .xdg_get_toplevel(xdg_surface_id, xdg_toplevel_id)?;
        self.conn
            .write_request_str(xdg_toplevel_id, 2, opts.title.as_str())?;
        self.conn.write_request_str(xdg_toplevel_id, 3, "sylumo")?;

        let mut win = WlWindow {
            handle: WindowHandle(0),
            surface_id,
            xdg_surface_id,
            xdg_toplevel_id,
            pool_id: 0,
            buffer_id: 0,
            width,
            height,
            configured: false,
            shm: None,
            pointer_x: 0.0,
            pointer_y: 0.0,
            outputs: Vec::new(),
            decoration_id: 0,
            decoration_mode: None,
            fractional_id: 0,
            viewport_id: 0,
            frac_scale: None,
            cursor: Cursor::Default,
            ime_pos: None,
        };

        // xdg-decoration: prefer server-side; `decorated: false` requests client-side (the application draws, for example via `WindowChrome`).
        if self.conn.decoration_manager_id != 0 {
            let id = self.conn.decoration_get(xdg_toplevel_id)?;
            let mode = if opts.decorated {
                DECORATION_SERVER_SIDE
            } else {
                DECORATION_CLIENT_SIDE
            };
            self.conn.decoration_set_mode(id, mode)?;
            win.decoration_id = id;
        }
        // Fractional scale needs a viewport to map the buffer onto the surface.
        if self.conn.fractional_manager_id != 0 && self.conn.viewporter_id != 0 {
            win.viewport_id = self.conn.viewport_get(surface_id)?;
            win.fractional_id = self.conn.fractional_get(surface_id)?;
        }
        self.ensure_shm(&mut win)?;

        self.conn.write_surface_commit(surface_id)?;
        self.conn.flush()?;

        self.conn.roundtrip()?;

        let handle = WindowHandle(self.next_id);
        self.next_id += 1;
        win.handle = handle;
        self.surface_to_handle.insert(surface_id, handle);
        self.windows.push(win);
        Ok(handle)
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        if let Some(idx) = self.windows.iter().position(|w| w.handle == window) {
            let w = self.windows.remove(idx);
            self.surface_to_handle.remove(&w.surface_id);
            if self.focus == Some(w.handle) {
                self.focus = None;
            }
            if self.ti_surface == Some(w.surface_id) {
                self.text_input_leave();
            }
            if let Some(d) = self.dnd.take_if(|d| d.window == Some(w.handle))
                && d.offer != 0
            {
                self.conn.destroy_offer(d.offer);
            }
            self.conn.destroy_object(w.fractional_id);
            self.conn.destroy_object(w.viewport_id);
            self.conn.destroy_object(w.decoration_id);
            let _ = self.conn.write_message(w.buffer_id, 0, &[], &[]);
            let _ = self.conn.write_message(w.pool_id, 1, &[], &[]);
            let _ = self.conn.write_message(w.xdg_toplevel_id, 0, &[], &[]);
            let _ = self.conn.write_message(w.xdg_surface_id, 0, &[], &[]);
            let _ = self.conn.write_message(w.surface_id, 0, &[], &[]);
            let _ = self.conn.flush();
        }
    }

    fn poll_events(&mut self) -> Vec<Event> {
        self.poll_window_events()
            .into_iter()
            .map(|(_, e)| e)
            .collect()
    }

    fn wait_events(&mut self, timeout_ms: Option<u64>) -> Vec<Event> {
        self.wait_window_events(timeout_ms)
            .into_iter()
            .map(|(_, e)| e)
            .collect()
    }

    fn poll_window_events(&mut self) -> Vec<(Option<WindowHandle>, Event)> {
        self.drain();
        self.pending.drain(..).collect()
    }

    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.drain();
        if !self.pending.is_empty() {
            return self.pending.drain(..).collect();
        }
        let deadline = timeout_ms.map(|ms| std::time::Instant::now() + Duration::from_millis(ms));
        loop {
            let timeout = match deadline {
                Some(d) => {
                    let left = d.saturating_duration_since(std::time::Instant::now());
                    left.as_millis().min(i32::MAX as u128) as i32
                }
                None => -1,
            };
            if timeout == 0 {
                return Vec::new();
            }
            match self.conn.poll_socket(timeout) {
                Ok(true) => self.drain(),
                Ok(false) => {}
                Err(_) => break,
            }
            if !self.pending.is_empty() {
                return self.pending.drain(..).collect();
            }
            if let Some(d) = deadline
                && std::time::Instant::now() >= d
            {
                return Vec::new();
            }
        }
        self.pending.drain(..).collect()
    }

    fn set_title(&mut self, window: WindowHandle, title: &str) {
        if let Some(w) = self.find(window) {
            let _ = self.conn.write_request_str(w.xdg_toplevel_id, 2, title);
            let _ = self.conn.flush();
        }
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        if let Some(w) = self.find_mut(window) {
            w.width = size.width.max(1.0) as u32;
            w.height = size.height.max(1.0) as u32;
        }
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let idx = self
            .windows
            .iter()
            .position(|w| w.handle == window)
            .ok_or_else(|| SylumoError::Invalid("unknown window".into()))?;

        // Buffers are allocated in physical pixels; `wl_surface.set_buffer_scale` (integer scale) or `wp_viewport.set_destination` (fractional scale) tells the compositor so the surface keeps its logical size.
        let (pw, ph, scale) = self.buffer_dims(&self.windows[idx]);
        let fractional = Self::fractional_active(&self.windows[idx]);
        {
            let w = &mut self.windows[idx];
            Self::ensure_shm_on(&mut self.conn, w, pw, ph)?;
        }

        let (surface_id, log_w, log_h, pool_id, old_buffer, viewport_id) = {
            let w = &self.windows[idx];
            (
                w.surface_id,
                w.width,
                w.height,
                w.pool_id,
                w.buffer_id,
                w.viewport_id,
            )
        };
        let win_w = pw;
        let win_h = ph;

        let draw_w = fb.width().min(win_w);
        let draw_h = fb.height().min(win_h);
        let stride = (win_w * 4) as usize;
        let needed = (draw_w as usize) * (draw_h as usize) * 4;
        self.present_buf.resize(needed, 0);

        let src = fb.pixels();
        for y in 0..draw_h as usize {
            for x in 0..draw_w as usize {
                let si = (y * fb.width() as usize + x) * 4;
                let di = (y * draw_w as usize + x) * 4;
                if si + 3 >= src.len() {
                    continue;
                }
                let r = src[si];
                let g = src[si + 1];
                let b = src[si + 2];
                self.present_buf[di] = b;
                self.present_buf[di + 1] = g;
                self.present_buf[di + 2] = r;
                self.present_buf[di + 3] = 255;
            }
        }

        {
            let w = &mut self.windows[idx];
            let dst = w
                .shm
                .as_mut()
                .ok_or_else(|| SylumoError::Platform("shm missing".into()))?
                .as_slice_mut();
            for y in 0..draw_h as usize {
                let row_off = y * stride;
                let src_off = y * draw_w as usize * 4;
                let end = src_off + draw_w as usize * 4;
                if row_off + draw_w as usize * 4 <= dst.len() && end <= self.present_buf.len() {
                    dst[row_off..row_off + draw_w as usize * 4]
                        .copy_from_slice(&self.present_buf[src_off..end]);
                }
            }
        }

        if old_buffer != 0 {
            let _ = self.conn.write_message(old_buffer, 0, &[], &[]);
            self.conn.objects.remove(&old_buffer);
        }
        let buffer_id = self.conn.alloc_id(ObjectKind::Buffer);
        self.windows[idx].buffer_id = buffer_id;
        self.conn.write_shm_pool_buffer(ShmPoolBuffer {
            pool: pool_id,
            buffer_id,
            offset: 0,
            width: win_w as i32,
            height: win_h as i32,
            stride: stride as i32,
            format: WL_SHM_FORMAT_XRGB8888,
        })?;

        self.conn.write_request_u32(surface_id, 8, scale)?; // wl_surface.set_buffer_scale
        if fractional {
            self.conn
                .viewport_set_destination(viewport_id, log_w as i32, log_h as i32)?;
        }
        self.conn.write_attach(surface_id, buffer_id, 0, 0)?;
        self.conn
            .write_damage(surface_id, 0, 0, log_w as i32, log_h as i32)?;
        self.conn.write_surface_commit(surface_id)?;
        self.conn.flush()?;
        Ok(())
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        self.pending
            .push_back((Some(window), Event::RedrawRequested));
    }

    fn size(&self, window: WindowHandle) -> Size {
        self.find(window)
            .map(|w| Size::new(w.width as f32, w.height as f32))
            .unwrap_or(Size::ZERO)
    }

    fn physical_framebuffer(&self) -> bool {
        true
    }

    /// `wp_fractional_scale_v1.preferred_scale / 120` when available, otherwise the integer `wl_output` scale of the monitor(s) the window is on.
    fn scale(&self, window: WindowHandle) -> Scale {
        Scale::new(self.scale_factor(self.find(window)))
    }

    fn set_cursor(&mut self, window: WindowHandle, cursor: Cursor) {
        let Some(w) = self.find_mut(window) else {
            return;
        };
        w.cursor = cursor;
        if self.focus == Some(window) {
            self.apply_cursor(window);
        }
    }

    /// Candidate-window anchor: forwarded as `zwp_text_input_v3.set_cursor_rectangle` (a 1*1 rectangle at `pos`, surface-local logical pixels).
    fn set_ime_position(&mut self, window: WindowHandle, pos: Point) {
        let Some(w) = self.find_mut(window) else {
            return;
        };
        let changed = w.ime_pos != Some(pos);
        w.ime_pos = Some(pos);
        let surface = w.surface_id;
        if changed && self.ti_surface == Some(surface) && self.conn.text_input_id != 0 {
            let _ = self
                .conn
                .text_input_set_cursor_rect(pos.x as i32, pos.y as i32, 1, 1);
            let _ = self.conn.text_input_commit();
            let _ = self.conn.flush();
        }
    }

    fn clipboard_set(&mut self, text: &str) {
        if self.conn.data_device_id == 0 || self.conn.data_device_manager_id == 0 {
            return;
        }
        let Ok(source) = self.conn.create_data_source() else {
            return;
        };
        for mime in TEXT_MIMES {
            let _ = self.conn.data_source_offer(source, mime);
        }
        let _ = self.conn.set_selection(source);
        if let Some(old) = self.source_id.replace(source) {
            self.conn.data_source_destroy(old);
        }
        self.clipboard_text = Some(text.to_owned());
        let _ = self.conn.flush();
    }

    fn clipboard_get(&mut self) -> Option<String> {
        if self.source_id.is_some() {
            return self.clipboard_text.clone(); // We own the selection.
        }
        // Pick up any selection change still sitting in the socket.
        self.drain();
        let offer = self.conn.selection_offer?;
        let mimes = self.conn.offers.get(&offer)?.clone();
        let mime = TEXT_MIMES.iter().find(|m| mimes.iter().any(|o| o == *m))?;
        let bytes = self.receive_offer(offer, mime, CLIPBOARD_TIMEOUT)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn open_file_dialog(&mut self, _window: WindowHandle) -> Option<std::path::PathBuf> {
        sylumo_platform::desktop::open_file_dialog()
    }

    fn open_folder_dialog(&mut self, _window: WindowHandle) -> Option<std::path::PathBuf> {
        sylumo_platform::desktop::open_folder_dialog()
    }

    fn save_file_dialog(
        &mut self,
        _window: WindowHandle,
        suggested: &str,
    ) -> Option<std::path::PathBuf> {
        sylumo_platform::desktop::save_file_dialog(suggested)
    }

    fn prefers_dark(&self) -> bool {
        if let Some(v) = self.dark_cache.get() {
            return v;
        }
        let v = sylumo_platform::desktop::env_prefers_dark()
            .or_else(sylumo_platform::desktop::gsettings_prefers_dark)
            .unwrap_or(false);
        self.dark_cache.set(Some(v));
        v
    }
}
