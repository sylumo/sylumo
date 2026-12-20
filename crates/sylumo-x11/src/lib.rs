//! Linux X11 backend (software framebuffer via `XPutImage`).
//!
//! Talks to `libX11` through FFI. The crate has an empty Cargo `[dependencies]` table.

#![cfg(target_os = "linux")]
#![allow(non_upper_case_globals)]

mod ffi;
mod ime;
mod xdnd;
mod xi2;

use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::ptr;
use std::time::{Duration, Instant};
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Point, Rect, Scale, Size};
use sylumo_core::style::Cursor;
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{Event, KeyCode, Modifiers, MouseButton};

use ffi::*;
use ime::{Ic, Xim};
use xdnd::XdndState;
use xi2::Xi2;

struct X11Window {
    handle: WindowHandle,
    xwindow: Window,
    gc: GC,
    width: u32,
    height: u32,
    visual: *mut Visual,
    depth: c_int,
    /// XIM input context (`None` if there is no input method).
    ic: Option<Ic>,
    /// Window-manager size constraints (logical), kept so `WM_NORMAL_HINTS` can be rebuilt when the DPI scale changes.
    hints: HintSpec,
    /// The next present must cover the whole window (new window, resize, expose: the server may have discarded contents).
    needs_full: bool,
}

/// Interned atoms for the clipboard / EWMH.
#[derive(Clone, Copy)]
struct Atoms {
    clipboard: Atom,
    utf8_string: Atom,
    targets: Atom,
    text: Atom,
    clip_prop: Atom,
    incr: Atom,
    net_wm_state: Atom,
    net_wm_state_above: Atom,
    xdnd_aware: Atom,
    xdnd_enter: Atom,
    xdnd_position: Atom,
    xdnd_status: Atom,
    xdnd_leave: Atom,
    xdnd_drop: Atom,
    xdnd_finished: Atom,
    xdnd_selection: Atom,
    xdnd_type_list: Atom,
    xdnd_action_copy: Atom,
    xdnd_prop: Atom,
    text_uri_list: Atom,
    text_plain_utf8: Atom,
    text_plain: Atom,
    xsettings_prop: Atom,
    motif_wm_hints: Atom,
    net_wm_icon: Atom,
}

/// Number of cached font cursors (see [`X11Platform::cursor_slot`]).
const CURSOR_SLOTS: usize = 6;

/// How long `clipboard_get` waits for a foreign owner to reply.
const CLIPBOARD_TIMEOUT: Duration = Duration::from_millis(500);

/// X11 platform.
pub struct X11Platform {
    display: *mut Display,
    screen: c_int,
    wm_delete: Atom,
    windows: Vec<X11Window>,
    next_id: u64,
    /// Events waiting for the application, tagged with the source window.
    pending: VecDeque<(Option<WindowHandle>, Event)>,
    /// Window of the event currently being translated.
    cur_window: Option<WindowHandle>,
    /// BGRA buffer for `XImage` (native byte order on little-endian).
    present_buf: Vec<u8>,
    atoms: Atoms,
    /// Hidden, never-mapped window that owns CLIPBOARD and receives conversions.
    clip_window: Window,
    /// Local clipboard copy served on `SelectionRequest`.
    clipboard_text: Option<String>,
    owns_clipboard: bool,
    /// Lazily created font cursors, indexed by `cursor_slot`.
    cursors: [XCursor; CURSOR_SLOTS],
    /// Cached DPI scale (`Xft.dpi` / 96).
    dpi_scale: f32,
    /// Local copy of the PRIMARY selection (X11 select-to-copy).
    primary_text: Option<String>,
    owns_primary: bool,
    /// Open input method (XIM), if any.
    xim: Option<Xim>,
    xdnd: Option<XdndState>,
    /// Dark-mode verdict from env / XSettings (resolved at connect).
    dark_hint: Option<bool>,
    /// Lazily resolved final verdict (adds a `gsettings` fallback).
    dark_cache: Cell<Option<bool>>,
    /// Root window (watched for `RESOURCE_MANAGER` changes -> DPI update).
    root: Window,
    /// XSETTINGS selection owner window (watched for DPI changes), or 0.
    xsettings_owner: Window,
    /// XInput2 smooth scrolling (`None` when libXi / XI 2.1 is unavailable).
    xi2: Option<Xi2>,
    /// Server timestamp of the last XI2 scroll we delivered; legacy `Button4..7` events the server emits for the same motion are dropped.
    xi_scroll_time: Option<Time>,
}

fn intern(display: *mut Display, name: &str) -> Atom {
    let c = CString::new(name).unwrap();
    // Safety: valid display and NUL-terminated name.
    unsafe { XInternAtom(display, c.as_ptr(), 0) }
}

/// Parses `Xft.dpi` from an `XResourceManagerString` blob.
fn parse_xft_dpi(resources: &str) -> Option<f32> {
    for line in resources.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Xft.dpi:")
            && let Ok(v) = rest.trim().parse::<f32>()
            && v > 0.0
        {
            return Some(v);
        }
    }
    None
}

/// Converts UTF-8 text to Latin-1 bytes (`?` for unrepresentable characters).
fn to_latin1(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            if (c as u32) < 256 {
                c as u32 as u8
            } else {
                b'?'
            }
        })
        .collect()
}

/// Picks DPI: `Xft.dpi` from the resource database wins, then XSETTINGS, otherwise 96 -> scale 1.0. The result is a clamped scale factor.
fn dpi_from(rm: Option<f32>, xsettings: Option<f32>) -> f32 {
    rm.or(xsettings.filter(|d| *d > 0.0))
        .map(|dpi| (dpi / 96.0).clamp(0.5, 8.0))
        .unwrap_or(1.0)
}

/// Window-manager size constraints in logical units.
#[derive(Clone, Copy, Debug)]
struct HintSpec {
    resizable: bool,
    min: Option<Size>,
    max: Option<Size>,
    /// Initial position (only meaningful before the window is mapped).
    position: Option<(i32, i32)>,
}

/// Builds `WM_NORMAL_HINTS` for a `width * height` physical-pixel window at scale `dpi`: fixed size if not resizable, otherwise scaled min/max.
fn build_size_hints(spec: &HintSpec, width: u32, height: u32, dpi: f32) -> XSizeHints {
    let mut hints = XSizeHints {
        flags: PSize,
        width: width as c_int,
        height: height as c_int,
        ..Default::default()
    };
    if let Some((x, y)) = spec.position {
        hints.flags |= USPosition | PPosition;
        hints.x = x;
        hints.y = y;
    }
    if !spec.resizable {
        hints.flags |= PMinSize | PMaxSize;
        hints.min_width = width as c_int;
        hints.min_height = height as c_int;
        hints.max_width = width as c_int;
        hints.max_height = height as c_int;
    } else {
        if let Some(min) = spec.min {
            hints.flags |= PMinSize;
            hints.min_width = (min.width * dpi).round().max(1.0) as c_int;
            hints.min_height = (min.height * dpi).round().max(1.0) as c_int;
        }
        if let Some(max) = spec.max {
            hints.flags |= PMaxSize;
            hints.max_width = (max.width * dpi).round().max(1.0) as c_int;
            hints.max_height = (max.height * dpi).round().max(1.0) as c_int;
        }
    }
    hints
}

/// `_MOTIF_WM_HINTS` data (`flags, functions, decorations, input_mode, status`) that hides all decorations; `None` when decorated (no property).
fn motif_hints(decorated: bool) -> Option<[c_long; 5]> {
    if decorated {
        None
    } else {
        Some([MWM_HINTS_DECORATIONS, 0, 0, 0, 0])
    }
}

/// Largest icon (in pixels) we are willing to load.
const MAX_ICON_PIXELS: usize = 1 << 22;

/// `_NET_WM_ICON` CARDINAL array: `width, height, ARGB pixels...`, built from an RGBA8 buffer.
/// `None` for empty / too large / too short input.
fn net_wm_icon_data(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<c_ulong>> {
    let n = (width as usize).checked_mul(height as usize)?;
    if width == 0 || height == 0 || n > MAX_ICON_PIXELS || rgba.len() < n * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(2 + n);
    out.push(width as c_ulong);
    out.push(height as c_ulong);
    out.extend(rgba[..n * 4].as_chunks::<4>().0.iter().map(|p| {
        ((p[3] as c_ulong) << 24)
            | ((p[0] as c_ulong) << 16)
            | ((p[1] as c_ulong) << 8)
            | p[2] as c_ulong
    }));
    Some(out)
}

/// Region `(x, y, w, h)` to upload for a present of size `width * height`: the dirty rectangle clipped to the window, or everything when there is no dirty rectangle or `full` is forced.
/// `None` when the (clipped) dirty rectangle is empty.
fn present_region(
    dirty: Option<Rect>,
    full: bool,
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    let Some(d) = dirty.filter(|_| !full) else {
        return Some((0, 0, width, height));
    };
    let x0 = d.left().floor().max(0.0).min(width as f32) as u32;
    let y0 = d.top().floor().max(0.0).min(height as f32) as u32;
    let x1 = d.right().ceil().max(0.0).min(width as f32) as u32;
    let y1 = d.bottom().ceil().max(0.0).min(height as f32) as u32;
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1 - x0, y1 - y0))
    }
}

/// Converts region `(x, y, w, h)` of an RGBA8 image (`src_w` pixels wide) into tightly packed little-endian BGRX (`w * h * 4` bytes in `dst`).
fn rgba_region_to_bgrx(src: &[u8], src_w: usize, region: (u32, u32, u32, u32), dst: &mut [u8]) {
    let (x, y, w, h) = (
        region.0 as usize,
        region.1 as usize,
        region.2 as usize,
        region.3 as usize,
    );
    for row in 0..h {
        let s = ((y + row) * src_w + x) * 4;
        let d = row * w * 4;
        let (Some(srow), Some(drow)) = (src.get(s..s + w * 4), dst.get_mut(d..d + w * 4)) else {
            continue;
        };
        for (sp, dp) in srow
            .as_chunks::<4>()
            .0
            .iter()
            .zip(drow.as_chunks_mut::<4>().0)
        {
            dp[0] = sp[2];
            dp[1] = sp[1];
            dp[2] = sp[0];
            dp[3] = 255;
        }
    }
}

/// Folds `next` into `prev` when both are scrolls with the same modifiers (accumulates wheel notches / touchpad fractions between two frames).
fn merge_scroll(prev: &mut Event, next: &Event) -> bool {
    if let (
        Event::PointerScroll {
            pos,
            delta_x,
            delta_y,
            modifiers,
        },
        Event::PointerScroll {
            pos: p2,
            delta_x: dx2,
            delta_y: dy2,
            modifiers: m2,
        },
    ) = (prev, next)
        && modifiers == m2
    {
        *pos = *p2;
        *delta_x += *dx2;
        *delta_y += *dy2;
        return true;
    }
    false
}

unsafe extern "C" fn ignore_x_error(_display: *mut Display, _event: *mut c_void) -> c_int {
    0
}

/// `XSelectInput` on a foreign window that may vanish at any moment: `BadWindow` would otherwise hit Xlib's default handler (which aborts the process).
fn select_input_quiet(display: *mut Display, window: Window, mask: c_long) {
    // Safety: temporary global error handler, restored after a round-trip.
    unsafe {
        let old = XSetErrorHandler(Some(ignore_x_error));
        XSelectInput(display, window, mask);
        XSync(display, 0);
        XSetErrorHandler(old);
    }
}

impl X11Platform {
    pub fn connect() -> Result<Self> {
        // Safety: `XOpenDisplay` with null uses `$DISPLAY`.
        let display = unsafe { XOpenDisplay(ptr::null()) };
        if display.is_null() {
            return Err(SylumoError::Platform(
                "XOpenDisplay failed (is DISPLAY set?)".into(),
            ));
        }
        let screen = unsafe { XDefaultScreen(display) };
        let wm_delete = unsafe {
            let name = CString::new("WM_DELETE_WINDOW").unwrap();
            XInternAtom(display, name.as_ptr(), 0)
        };
        let atoms = Atoms {
            clipboard: intern(display, "CLIPBOARD"),
            utf8_string: intern(display, "UTF8_STRING"),
            targets: intern(display, "TARGETS"),
            text: intern(display, "TEXT"),
            clip_prop: intern(display, "SYLUMO_CLIPBOARD"),
            incr: intern(display, "INCR"),
            net_wm_state: intern(display, "_NET_WM_STATE"),
            net_wm_state_above: intern(display, "_NET_WM_STATE_ABOVE"),
            xdnd_aware: intern(display, "XdndAware"),
            xdnd_enter: intern(display, "XdndEnter"),
            xdnd_position: intern(display, "XdndPosition"),
            xdnd_status: intern(display, "XdndStatus"),
            xdnd_leave: intern(display, "XdndLeave"),
            xdnd_drop: intern(display, "XdndDrop"),
            xdnd_finished: intern(display, "XdndFinished"),
            xdnd_selection: intern(display, "XdndSelection"),
            xdnd_type_list: intern(display, "XdndTypeList"),
            xdnd_action_copy: intern(display, "XdndActionCopy"),
            xdnd_prop: intern(display, "SYLUMO_XDND"),
            text_uri_list: intern(display, "text/uri-list"),
            text_plain_utf8: intern(display, "text/plain;charset=utf-8"),
            text_plain: intern(display, "text/plain"),
            xsettings_prop: intern(display, "_XSETTINGS_SETTINGS"),
            motif_wm_hints: intern(display, "_MOTIF_WM_HINTS"),
            net_wm_icon: intern(display, "_NET_WM_ICON"),
        };
        let root = unsafe { XRootWindow(display, screen) };
        let clip_window = unsafe { XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0) };
        // DPI: `Xft.dpi` from the resource database, otherwise 96 -> scale 1.0.
        let rm_dpi: Option<f32> = unsafe {
            let rm = XResourceManagerString(display);
            if rm.is_null() {
                None
            } else {
                std::ffi::CStr::from_ptr(rm)
                    .to_str()
                    .ok()
                    .and_then(parse_xft_dpi)
            }
        };
        let dpi_scale = dpi_from(rm_dpi, None);
        // XIM (input method) is optional; fallback is `XLookupString`.
        let xim = if std::env::var_os("SYLUMO_NO_XIM").is_some() {
            None
        } else {
            Xim::open(display)
        };
        let mut this = Self {
            display,
            screen,
            wm_delete,
            windows: Vec::new(),
            next_id: 1,
            pending: VecDeque::new(),
            cur_window: None,
            present_buf: Vec::new(),
            atoms,
            clip_window,
            clipboard_text: None,
            owns_clipboard: false,
            cursors: [0; CURSOR_SLOTS],
            dpi_scale,
            primary_text: None,
            owns_primary: false,
            xim,
            xdnd: None,
            dark_hint: None,
            dark_cache: Cell::new(None),
            root,
            xsettings_owner: XNone,
            xi2: None,
            xi_scroll_time: None,
        };
        let settings = this.read_xsettings();
        this.dpi_scale = dpi_from(rm_dpi, settings.xft_dpi);
        // Watch DPI changes: `xrdb` rewrites `RESOURCE_MANAGER` on the root; desktop environments update `_XSETTINGS_SETTINGS` on the manager window.
        unsafe { XSelectInput(display, root, PropertyChangeMask) };
        this.xsettings_owner = this.xsettings_owner_window();
        if this.xsettings_owner != XNone {
            select_input_quiet(display, this.xsettings_owner, PropertyChangeMask);
        }
        // XInput2 smooth scrolling (libXi via dlopen; optional).
        this.xi2 = Xi2::init(display, root);
        this.dark_hint = sylumo_platform::desktop::env_prefers_dark().or_else(|| settings.dark());
        Ok(this)
    }

    /// Owner window of the `_XSETTINGS_S<screen>` selection (0 when none).
    fn xsettings_owner_window(&self) -> Window {
        let sel = intern(self.display, &format!("_XSETTINGS_S{}", self.screen));
        unsafe { XGetSelectionOwner(self.display, sel) }
    }

    /// Re-reads DPI sources and applies a change (see [`Self::apply_dpi`]).
    fn refresh_dpi(&mut self) {
        let root = self.root;
        let rm_dpi = match self.read_property(root, XA_RESOURCE_MANAGER, false) {
            Some((_, 8, bytes)) => std::str::from_utf8(&bytes).ok().and_then(parse_xft_dpi),
            _ => None,
        };
        // Follow a manager that appeared / changed since connect.
        let owner = self.xsettings_owner_window();
        if owner != self.xsettings_owner && owner != XNone {
            self.xsettings_owner = owner;
            select_input_quiet(self.display, owner, PropertyChangeMask);
        }
        let settings = self.read_xsettings();
        let scale = dpi_from(rm_dpi, settings.xft_dpi);
        self.apply_dpi(scale);
    }

    /// Switches to a new DPI scale: keeps each window's *logical* size, updates `WM_NORMAL_HINTS` (fixed / min / max sizes are physical pixels), resizes the windows, then requests a redraw. No-op if unchanged.
    fn apply_dpi(&mut self, scale: f32) {
        let old = self.dpi_scale;
        if !scale.is_finite() || (scale - old).abs() < 1e-3 {
            return;
        }
        self.dpi_scale = scale;
        let display = self.display;
        let mut redraw = Vec::new();
        for w in &mut self.windows {
            let nw = ((w.width as f32 / old) * scale).round().max(1.0) as u32;
            let nh = ((w.height as f32 / old) * scale).round().max(1.0) as u32;
            w.width = nw;
            w.height = nh;
            w.needs_full = true;
            // Position hints are only meaningful before the first map.
            let spec = HintSpec {
                position: None,
                ..w.hints
            };
            let mut hints = build_size_hints(&spec, nw, nh, scale);
            // Set hints first so the WM accepts the new (possibly fixed) size.
            unsafe {
                XSetWMNormalHints(display, w.xwindow, &mut hints);
                XResizeWindow(display, w.xwindow, nw, nh);
            }
            redraw.push(w.handle);
        }
        unsafe { XFlush(display) };
        for h in redraw {
            self.pending.push_back((Some(h), Event::RedrawRequested));
        }
    }

    /// Reads `_XSETTINGS_SETTINGS` from the XSETTINGS manager (if running).
    fn read_xsettings(&mut self) -> sylumo_platform::desktop::XSettingsHints {
        let owner = self.xsettings_owner_window();
        if owner == XNone {
            return Default::default();
        }
        let prop = self.atoms.xsettings_prop;
        match self.read_property(owner, prop, false) {
            Some((_, 8, bytes)) => sylumo_platform::desktop::parse_xsettings(&bytes),
            _ => Default::default(),
        }
    }

    /// Maps a sylumo cursor to `(cache slot, X font-cursor shape)`.
    fn cursor_slot(cursor: Cursor) -> (usize, c_uint) {
        match cursor {
            Cursor::Default => (0, XC_left_ptr),
            Cursor::Text => (1, XC_xterm),
            Cursor::Pointer => (2, XC_hand2),
            Cursor::ResizeEw => (3, XC_sb_h_double_arrow),
            Cursor::ResizeNs => (4, XC_sb_v_double_arrow),
            Cursor::NotAllowed => (5, XC_X_cursor),
        }
    }

    /// Answers a `SelectionRequest` for a selection we own (CLIPBOARD or PRIMARY).
    fn handle_selection_request(&mut self, req: XSelectionRequestEvent) {
        let a = self.atoms;
        // Legacy clients may pass property=None: use the target as the property.
        let property = if req.property == XNone {
            req.target
        } else {
            req.property
        };
        let mut reply_prop = XNone;

        let owned_text: Option<String> = if req.selection == a.clipboard && self.owns_clipboard {
            self.clipboard_text.clone()
        } else if req.selection == XA_PRIMARY && self.owns_primary {
            self.primary_text.clone()
        } else {
            None
        };

        if let Some(text) = owned_text.as_ref() {
            if req.target == a.targets {
                let targets: [Atom; 4] = [a.targets, a.utf8_string, XA_STRING, a.text];
                unsafe {
                    XChangeProperty(
                        self.display,
                        req.requestor,
                        property,
                        XA_ATOM,
                        32,
                        PropModeReplace,
                        targets.as_ptr() as *const u8,
                        targets.len() as c_int,
                    );
                }
                reply_prop = property;
            } else {
                let payload: Option<(Atom, Vec<u8>)> = if req.target == a.utf8_string
                    || req.target == a.text
                    || req.target == a.text_plain_utf8
                {
                    Some((a.utf8_string, text.as_bytes().to_vec()))
                } else if req.target == XA_STRING {
                    Some((XA_STRING, to_latin1(text)))
                } else {
                    None
                };
                if let Some((ty, bytes)) = payload {
                    unsafe {
                        XChangeProperty(
                            self.display,
                            req.requestor,
                            property,
                            ty,
                            8,
                            PropModeReplace,
                            bytes.as_ptr(),
                            bytes.len() as c_int,
                        );
                    }
                    reply_prop = property;
                }
            }
        }

        let mut ev: XEvent = unsafe { std::mem::zeroed() };
        ev.xselection = XSelectionEvent {
            type_: SelectionNotify,
            serial: 0,
            send_event: 1,
            display: self.display,
            requestor: req.requestor,
            selection: req.selection,
            target: req.target,
            property: reply_prop,
            time: req.time,
        };
        unsafe {
            XSendEvent(self.display, req.requestor, 0, 0, &mut ev);
            XFlush(self.display);
        }
    }

    /// Reads a window property (optionally deleting it): `(type, format, bytes)`.
    ///
    /// For `format == 32` the bytes are native `c_ulong` items (an Xlib quirk).
    fn read_property(
        &mut self,
        window: Window,
        property: Atom,
        delete: bool,
    ) -> Option<(Atom, c_int, Vec<u8>)> {
        let mut actual_type: Atom = 0;
        let mut actual_format: c_int = 0;
        let mut nitems: std::os::raw::c_ulong = 0;
        let mut after: std::os::raw::c_ulong = 0;
        let mut data: *mut u8 = ptr::null_mut();
        // Safety: output pointers are valid locals; `data` is freed via XFree below.
        let status = unsafe {
            XGetWindowProperty(
                self.display,
                window,
                property,
                0,
                1 << 20, // Up to 4 MiB.
                delete as c_int,
                AnyPropertyType,
                &mut actual_type,
                &mut actual_format,
                &mut nitems,
                &mut after,
                &mut data,
            )
        };
        if status != 0 || data.is_null() {
            return None;
        }
        let item_bytes = match actual_format {
            8 => 1,
            16 => 2,
            32 => std::mem::size_of::<std::os::raw::c_ulong>(),
            _ => 0,
        };
        let bytes =
            unsafe { std::slice::from_raw_parts(data, nitems as usize * item_bytes) }.to_vec();
        unsafe { XFree(data as *mut _) };
        Some((actual_type, actual_format, bytes))
    }

    /// Reads (and deletes) a selection-conversion result from `window`.
    fn read_text_property(&mut self, window: Window, property: Atom) -> Option<String> {
        let (ty, format, bytes) = self.read_property(window, property, true)?;
        if ty == self.atoms.incr || format != 8 {
            return None; // INCR transfers are not supported.
        }
        if ty == XA_STRING {
            Some(bytes.iter().map(|&b| b as char).collect::<String>())
        } else {
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
    }

    /// Pumps events until a `SelectionNotify` for (`requestor`, `selection`) arrives or `timeout` elapses.
    /// Unrelated events are saved for the application.
    /// Returns `true` when the owner accepted the conversion.
    fn wait_selection_notify(
        &mut self,
        requestor: Window,
        selection: Atom,
        timeout: Duration,
    ) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            while unsafe { XPending(self.display) } > 0 {
                let mut ev = unsafe { std::mem::zeroed::<XEvent>() };
                unsafe { XNextEvent(self.display, &mut ev) };
                if unsafe { ev.type_ } == SelectionNotify {
                    let sel = unsafe { ev.xselection };
                    if sel.requestor == requestor && sel.selection == selection {
                        return sel.property != XNone;
                    }
                } else if let Some(e) = self.translate_event(&mut ev) {
                    // Do not drop unrelated input while waiting.
                    self.push(e);
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Sets CLIPBOARD or PRIMARY.
    fn selection_set(&mut self, selection: Atom, text: &str) {
        unsafe {
            XSetSelectionOwner(self.display, selection, self.clip_window, CurrentTime);
            let owned = XGetSelectionOwner(self.display, selection) == self.clip_window;
            if selection == XA_PRIMARY {
                self.primary_text = Some(text.to_owned());
                self.owns_primary = owned;
            } else {
                self.clipboard_text = Some(text.to_owned());
                self.owns_clipboard = owned;
            }
            XFlush(self.display);
        }
    }

    /// Fetches CLIPBOARD or PRIMARY text (local copy when we own it).
    fn selection_get(&mut self, selection: Atom) -> Option<String> {
        if selection == XA_PRIMARY {
            if self.owns_primary {
                return self.primary_text.clone();
            }
        } else if self.owns_clipboard {
            return self.clipboard_text.clone();
        }
        let owner = unsafe { XGetSelectionOwner(self.display, selection) };
        if owner == XNone {
            return None;
        }
        let clip_window = self.clip_window;
        let prop = self.atoms.clip_prop;
        unsafe {
            XDeleteProperty(self.display, clip_window, prop);
            XConvertSelection(
                self.display,
                selection,
                self.atoms.utf8_string,
                prop,
                clip_window,
                CurrentTime,
            );
            XFlush(self.display);
        }
        if !self.wait_selection_notify(clip_window, selection, CLIPBOARD_TIMEOUT) {
            return None;
        }
        self.read_text_property(clip_window, prop)
    }

    fn find(&self, handle: WindowHandle) -> Option<&X11Window> {
        self.windows.iter().find(|w| w.handle == handle)
    }

    fn find_mut(&mut self, handle: WindowHandle) -> Option<&mut X11Window> {
        self.windows.iter_mut().find(|w| w.handle == handle)
    }

    fn modifiers(state: c_uint) -> Modifiers {
        Modifiers {
            shift: state & ShiftMask != 0,
            ctrl: state & ControlMask != 0,
            alt: state & Mod1Mask != 0,
            meta: state & Mod4Mask != 0,
        }
    }

    fn map_keysym(ks: KeySym) -> KeyCode {
        match ks {
            XK_Escape => KeyCode::Escape,
            XK_Return => KeyCode::Enter,
            XK_Tab => KeyCode::Tab,
            XK_BackSpace => KeyCode::Backspace,
            XK_Delete => KeyCode::Delete,
            XK_Left => KeyCode::Left,
            XK_Right => KeyCode::Right,
            XK_Up => KeyCode::Up,
            XK_Down => KeyCode::Down,
            XK_Home => KeyCode::Home,
            XK_End => KeyCode::End,
            XK_Page_Up => KeyCode::PageUp,
            XK_Page_Down => KeyCode::PageDown,
            XK_space => KeyCode::Space,
            k if (XK_F1..=XK_F1 + 23).contains(&k) => KeyCode::F((k - XK_F1 + 1) as u8),
            k if (0x20..=0x7e).contains(&k) => {
                let ch = char::from_u32(k as u32).unwrap_or('?');
                KeyCode::Char(ch.to_ascii_lowercase())
            }
            _ => KeyCode::Unknown,
        }
    }

    fn map_button(b: c_uint) -> MouseButton {
        match b {
            1 => MouseButton::Left,
            2 => MouseButton::Middle,
            3 => MouseButton::Right,
            n => MouseButton::Other(n as u8),
        }
    }

    /// Queues an event for the window currently being translated.
    fn push(&mut self, e: Event) {
        let w = self.cur_window;
        // Accumulates consecutive scrolls (wheel bursts, touchpad fractions).
        if matches!(e, Event::PointerScroll { .. })
            && let Some((pw, prev)) = self.pending.back_mut()
            && *pw == w
            && merge_scroll(prev, &e)
        {
            return;
        }
        self.pending.push_back((w, e));
    }

    /// sylumo window directly under the pointer (nothing in between, such as another client's window), with pointer position and modifiers.
    fn window_under_pointer(&self) -> Option<(WindowHandle, Point, Modifiers)> {
        let mut cur = self.root;
        // Walk root -> WM frame -> client (at most a few levels).
        for _ in 0..8 {
            let (mut r, mut child) = (0 as Window, 0 as Window);
            let (mut rx, mut ry, mut wx, mut wy) = (0, 0, 0, 0);
            let mut mask: c_uint = 0;
            // Safety: valid display / output pointers.
            let ok = unsafe {
                XQueryPointer(
                    self.display,
                    cur,
                    &mut r,
                    &mut child,
                    &mut rx,
                    &mut ry,
                    &mut wx,
                    &mut wy,
                    &mut mask,
                )
            };
            if ok == 0 {
                return None; // Pointer is on another screen.
            }
            if let Some(w) = self.windows.iter().find(|w| w.xwindow == cur) {
                return Some((
                    w.handle,
                    Point::new(wx as f32 / self.dpi_scale, wy as f32 / self.dpi_scale),
                    Self::modifiers(mask),
                ));
            }
            if child == XNone {
                return None;
            }
            cur = child;
        }
        None
    }

    /// Handles an XInput2 `GenericEvent` (raw scroll, hierarchy changes).
    fn handle_generic(&mut self, ev: &mut XEvent) -> Option<Event> {
        let opcode = self.xi2.as_ref()?.opcode;
        // Safety: `GenericEvent` means the cookie member is active.
        let cookie = unsafe { &mut ev.xcookie };
        if cookie.extension != opcode {
            return None;
        }
        if unsafe { XGetEventData(self.display, cookie) } == 0 {
            return None;
        }
        let mut scroll = None;
        let mut hierarchy_changed = false;
        match cookie.evtype {
            xi2::XI_RAW_MOTION => {
                // Safety: `XI_RawMotion` data is an `XIRawEvent` until freed.
                let raw = unsafe { &*(cookie.data as *const xi2::XIRawEvent) };
                let (h, v) = unsafe { self.xi2.as_ref()?.raw_scroll(raw) };
                if h != 0.0 || v != 0.0 {
                    scroll = Some((h, v, raw.time));
                }
            }
            xi2::XI_HIERARCHY_CHANGED => hierarchy_changed = true,
            _ => {}
        }
        unsafe { XFreeEventData(self.display, cookie) };
        if hierarchy_changed {
            let d = self.display;
            if let Some(x) = self.xi2.as_mut() {
                x.refresh_devices(d);
            }
        }
        let (h, v, time) = scroll?;
        // Raw events go to the root regardless of focus: react only to scroll that happens over one of our windows.
        let (handle, pos, modifiers) = self.window_under_pointer()?;
        self.cur_window = Some(handle);
        self.xi_scroll_time = Some(time);
        let (delta_x, delta_y) = xi2::notches_to_delta(h, v);
        Some(Event::PointerScroll {
            pos,
            delta_x,
            delta_y,
            modifiers,
        })
    }

    /// Maps an X window id to a sylumo handle.
    fn handle_of(&self, xwindow: Window) -> Option<WindowHandle> {
        self.windows
            .iter()
            .find(|w| w.xwindow == xwindow)
            .map(|w| w.handle)
    }

    fn translate_event(&mut self, ev: &mut XEvent) -> Option<Event> {
        if unsafe { ev.type_ } == GenericEvent {
            return self.handle_generic(ev);
        }
        // Tag everything produced by this event with its window.
        let xwin = match unsafe { ev.type_ } {
            ConfigureNotify => unsafe { ev.xconfigure.window },
            SelectionRequest | SelectionNotify | SelectionClear => XNone,
            _ => unsafe { ev.xclient.window },
        };
        self.cur_window = self.handle_of(xwin);
        // Let the input method see (and possibly consume) the event first.
        if self.xim.is_some() {
            let filtered = unsafe { XFilterEvent(ev, XNone) } != 0;
            if let Some(xim) = self.xim.as_mut() {
                // Preedit callbacks run synchronously inside `XFilterEvent`.
                let cur = self.cur_window;
                self.pending
                    .extend(xim.take_events().into_iter().map(|e| (cur, e)));
            }
            if filtered {
                return None;
            }
        }
        let type_ = unsafe { ev.type_ };
        match type_ {
            SelectionRequest => {
                let req = unsafe { ev.xselectionrequest };
                self.handle_selection_request(req);
                None
            }
            SelectionClear => {
                let clear = unsafe { ev.xselectionclear };
                if clear.selection == self.atoms.clipboard {
                    self.owns_clipboard = false;
                    self.clipboard_text = None;
                } else if clear.selection == XA_PRIMARY {
                    self.owns_primary = false;
                    self.primary_text = None;
                }
                None
            }
            ClientMessage => {
                let client = unsafe { ev.xclient };
                if client.message_type == self.atoms.xdnd_enter
                    || client.message_type == self.atoms.xdnd_position
                    || client.message_type == self.atoms.xdnd_leave
                    || client.message_type == self.atoms.xdnd_drop
                {
                    self.handle_xdnd_message(client);
                    None
                } else if client.data[0] as Atom == self.wm_delete {
                    Some(Event::WindowClose)
                } else {
                    None
                }
            }
            ConfigureNotify => {
                let c = unsafe { ev.xconfigure };
                if let Some(w) = self.windows.iter_mut().find(|w| w.xwindow == c.window) {
                    let nw = c.width.max(1) as u32;
                    let nh = c.height.max(1) as u32;
                    if w.width != nw || w.height != nh {
                        w.width = nw;
                        w.height = nh;
                        w.needs_full = true;
                        let d = self.dpi_scale;
                        return Some(Event::WindowResize {
                            size: Size::new(nw as f32 / d, nh as f32 / d),
                        });
                    }
                }
                None
            }
            Expose => {
                // Contents may have vanished (no backing store): the next present is full.
                let xw = unsafe { ev.xexpose.window };
                if let Some(w) = self.windows.iter_mut().find(|w| w.xwindow == xw) {
                    w.needs_full = true;
                }
                Some(Event::RedrawRequested)
            }
            PropertyNotify => {
                let p = unsafe { ev.xproperty };
                let rm = p.window == self.root && p.atom == XA_RESOURCE_MANAGER;
                let xs = p.window == self.xsettings_owner && p.atom == self.atoms.xsettings_prop;
                if p.state == 0 && (rm || xs) {
                    self.refresh_dpi();
                }
                None
            }
            FocusIn => {
                let f = unsafe { ev.xfocus };
                if let Some(ic) = self
                    .windows
                    .iter()
                    .find(|w| w.xwindow == f.window)
                    .and_then(|w| w.ic.as_ref())
                {
                    ic.focus();
                }
                Some(Event::WindowFocus { focused: true })
            }
            FocusOut => {
                let f = unsafe { ev.xfocus };
                if let Some(ic) = self
                    .windows
                    .iter()
                    .find(|w| w.xwindow == f.window)
                    .and_then(|w| w.ic.as_ref())
                {
                    ic.unfocus();
                }
                Some(Event::WindowFocus { focused: false })
            }
            MotionNotify => {
                let m = unsafe { ev.xmotion };
                Some(Event::PointerMove {
                    pos: Point::new(m.x as f32 / self.dpi_scale, m.y as f32 / self.dpi_scale),
                    modifiers: Self::modifiers(m.state),
                })
            }
            ButtonPress => {
                let b = unsafe { ev.xbutton };
                // Buttons 4..7 are the legacy wheel (up, down, left, right).
                if (4..=7).contains(&b.button) {
                    // The server also emits them for motion we already delivered (more finely) via XInput2: drop them.
                    if self.xi_scroll_time.is_some_and(|t| t.abs_diff(b.time) <= 1) {
                        return None;
                    }
                    let step = xi2::SCROLL_NOTCH_PX;
                    let (dx, dy) = match b.button {
                        4 => (0.0, step),
                        5 => (0.0, -step),
                        6 => (step, 0.0),
                        _ => (-step, 0.0),
                    };
                    return Some(Event::PointerScroll {
                        pos: Point::new(b.x as f32 / self.dpi_scale, b.y as f32 / self.dpi_scale),
                        delta_x: dx,
                        delta_y: dy,
                        modifiers: Self::modifiers(b.state),
                    });
                }
                Some(Event::PointerDown {
                    pos: Point::new(b.x as f32 / self.dpi_scale, b.y as f32 / self.dpi_scale),
                    button: Self::map_button(b.button),
                    modifiers: Self::modifiers(b.state),
                })
            }
            ButtonRelease => {
                let b = unsafe { ev.xbutton };
                if (4..=7).contains(&b.button) {
                    return None;
                }
                Some(Event::PointerUp {
                    pos: Point::new(b.x as f32 / self.dpi_scale, b.y as f32 / self.dpi_scale),
                    button: Self::map_button(b.button),
                    modifiers: Self::modifiers(b.state),
                })
            }
            KeyPress => {
                let mut key = unsafe { ev.xkey };
                let mods = Self::modifiers(key.state);
                // XIM path: `Xutf8LookupString` yields full Unicode text and distinguishes IME commits (characters without a keysym).
                let ic_lookup = self
                    .windows
                    .iter()
                    .find(|w| w.xwindow == key.window)
                    .and_then(|w| w.ic.as_ref())
                    .map(|ic| ic.lookup(&mut key));
                if let Some((status, text, keysym)) = ic_lookup {
                    let multi = text.chars().nth(1).is_some();
                    if status == XLookupChars || key.keycode == 0 || (multi && keysym == 0) {
                        // Committed by the input method (or a composed sequence).
                        if !text.is_empty() {
                            return Some(Event::ImeCommit { text });
                        }
                        return None;
                    }
                    if multi {
                        // Keysym plus several characters: still an IME commit.
                        self.push(Event::ImeCommit { text });
                    } else if let Some(ch) = text.chars().next()
                        && !ch.is_control()
                    {
                        self.push(Event::TextInput { ch });
                    }
                    if status == XLookupNone {
                        return None;
                    }
                    return Some(Event::KeyDown {
                        key: Self::map_keysym(keysym),
                        modifiers: mods,
                        repeat: false,
                    });
                }
                // Fallback: classic `XLookupString` (no input method).
                let mut buf = [0i8; 32];
                let mut keysym: KeySym = 0;
                let n = unsafe {
                    XLookupString(
                        &mut key,
                        buf.as_mut_ptr(),
                        buf.len() as c_int,
                        &mut keysym,
                        ptr::null_mut(),
                    )
                };
                let code = Self::map_keysym(keysym);
                // Prefer text input for printable characters.
                if n > 0 {
                    let bytes = unsafe {
                        std::slice::from_raw_parts(buf.as_ptr() as *const u8, n as usize)
                    };
                    if let Ok(s) = std::str::from_utf8(bytes)
                        && let Some(ch) = s.chars().next()
                        && !ch.is_control()
                    {
                        self.push(Event::TextInput { ch });
                    }
                }
                Some(Event::KeyDown {
                    key: code,
                    modifiers: mods,
                    repeat: false,
                })
            }
            KeyRelease => {
                let mut key = unsafe { ev.xkey };
                let mut keysym: KeySym = 0;
                unsafe {
                    XLookupString(&mut key, ptr::null_mut(), 0, &mut keysym, ptr::null_mut());
                }
                Some(Event::KeyUp {
                    key: Self::map_keysym(keysym),
                    modifiers: Self::modifiers(key.state),
                })
            }
            _ => None,
        }
    }

    fn drain_x_events(&mut self) {
        loop {
            let pending = unsafe { XPending(self.display) };
            if pending <= 0 {
                break;
            }
            let mut ev = unsafe { std::mem::zeroed::<XEvent>() };
            unsafe { XNextEvent(self.display, &mut ev) };
            if let Some(e) = self.translate_event(&mut ev) {
                self.push(e);
            }
        }
    }
}

impl Drop for X11Platform {
    fn drop(&mut self) {
        // Input contexts must be destroyed before the input method / display.
        for w in &mut self.windows {
            w.ic = None;
        }
        for w in &self.windows {
            unsafe {
                XFreeGC(self.display, w.gc);
                XDestroyWindow(self.display, w.xwindow);
            }
        }
        self.windows.clear();
        self.xim = None;
        if !self.display.is_null() {
            unsafe {
                for c in self.cursors.iter().copied().filter(|c| *c != 0) {
                    XFreeCursor(self.display, c);
                }
                if self.clip_window != 0 {
                    XDestroyWindow(self.display, self.clip_window);
                }
                XCloseDisplay(self.display);
            }
            self.display = ptr::null_mut();
        }
    }
}

impl Platform for X11Platform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        // X11 windows are sized in physical pixels; the public API is logical.
        let dpi = self.dpi_scale;
        let width = (opts.size.width * dpi).round().max(1.0) as u32;
        let height = (opts.size.height * dpi).round().max(1.0) as u32;
        let root = unsafe { XRootWindow(self.display, self.screen) };
        let visual = unsafe { XDefaultVisual(self.display, self.screen) };
        let depth = unsafe { XDefaultDepth(self.display, self.screen) };
        let cmap = unsafe { XCreateColormap(self.display, root, visual, AllocNone) };

        let mut attrs: XSetWindowAttributes = unsafe { std::mem::zeroed() };
        attrs.event_mask = KeyPressMask
            | KeyReleaseMask
            | ButtonPressMask
            | ButtonReleaseMask
            | PointerMotionMask
            | ExposureMask
            | StructureNotifyMask
            | FocusChangeMask;
        attrs.colormap = cmap;
        // No server-side clear on resize/expose; otherwise the WM flashes black between `ConfigureNotify` and our next `XPutImage`.
        attrs.background_pixmap = PixmapNone;
        attrs.border_pixel = 0;
        attrs.bit_gravity = NorthWestGravity;

        let valuemask = CWEventMask | CWColormap | CWBackPixmap | CWBorderPixel | CWBitGravity;
        let (pos_x, pos_y) = opts
            .position
            .map(|p| (p.x as c_int, p.y as c_int))
            .unwrap_or((0, 0));
        // Safety: display/visual from Xlib; `attrs` is on the stack.
        let xwindow = unsafe {
            XCreateWindow(
                self.display,
                root,
                pos_x,
                pos_y,
                width,
                height,
                0,
                depth,
                InputOutput,
                visual,
                valuemask,
                &mut attrs,
            )
        };
        if xwindow == 0 {
            return Err(SylumoError::Platform("XCreateWindow failed".into()));
        }

        let title = CString::new(opts.title.as_str()).unwrap_or_default();
        unsafe {
            XStoreName(self.display, xwindow, title.as_ptr());
            let mut protocols = [self.wm_delete];
            XSetWMProtocols(self.display, xwindow, protocols.as_mut_ptr(), 1);
        }

        // Size hints (min/max, or a fixed size when not resizable).
        let hint_spec = HintSpec {
            resizable: opts.resizable,
            min: opts.min_size,
            max: opts.max_size,
            position: opts.position.map(|_| (pos_x, pos_y)),
        };
        let mut hints = build_size_hints(&hint_spec, width, height, dpi);
        unsafe {
            XSetWMNormalHints(self.display, xwindow, &mut hints);
        }

        // Hide decorations via `_MOTIF_WM_HINTS` (the WM reads it on map).
        if let Some(motif) = motif_hints(opts.decorated) {
            unsafe {
                XChangeProperty(
                    self.display,
                    xwindow,
                    self.atoms.motif_wm_hints,
                    self.atoms.motif_wm_hints,
                    32,
                    PropModeReplace,
                    motif.as_ptr() as *const u8,
                    motif.len() as c_int,
                );
            }
        }

        // Window icon: `_NET_WM_ICON` = CARDINAL[] { w, h, ARGB... }.
        if let Some((iw, ih, pixels)) = opts.icon_rgba.as_ref()
            && let Some(data) = net_wm_icon_data(*iw, *ih, pixels)
        {
            unsafe {
                XChangeProperty(
                    self.display,
                    xwindow,
                    self.atoms.net_wm_icon,
                    XA_CARDINAL,
                    32,
                    PropModeReplace,
                    data.as_ptr() as *const u8,
                    data.len() as c_int,
                );
            }
        }

        // `_NET_WM_STATE_ABOVE` (set before map; the WM reads it on map).
        if opts.always_on_top {
            let states: [Atom; 1] = [self.atoms.net_wm_state_above];
            unsafe {
                XChangeProperty(
                    self.display,
                    xwindow,
                    self.atoms.net_wm_state,
                    XA_ATOM,
                    32,
                    PropModeReplace,
                    states.as_ptr() as *const u8,
                    1,
                );
            }
        }

        // Xdnd: advertise protocol version 5 so file managers can drop onto us.
        let xdnd_version: [Atom; 1] = [5];
        unsafe {
            XChangeProperty(
                self.display,
                xwindow,
                self.atoms.xdnd_aware,
                XA_ATOM,
                32,
                PropModeReplace,
                xdnd_version.as_ptr() as *const u8,
                1,
            );
        }

        // XIM input context; its filter events must be selected on the window.
        let ic = self
            .xim
            .as_ref()
            .and_then(|xim| xim.create_ic(self.display, xwindow));
        if let Some(ic) = ic.as_ref() {
            unsafe {
                XSelectInput(
                    self.display,
                    xwindow,
                    attrs.event_mask | ic.filter_events as c_long,
                );
            }
        }

        let gc = unsafe { XCreateGC(self.display, xwindow, 0, ptr::null_mut()) };
        if opts.visible {
            unsafe {
                XMapWindow(self.display, xwindow);
                XFlush(self.display);
            }
        }

        let handle = WindowHandle(self.next_id);
        self.next_id += 1;
        self.windows.push(X11Window {
            handle,
            xwindow,
            gc,
            width,
            height,
            visual,
            depth,
            ic,
            hints: hint_spec,
            needs_full: true,
        });
        Ok(handle)
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        if let Some(idx) = self.windows.iter().position(|w| w.handle == window) {
            let mut w = self.windows.remove(idx);
            w.ic = None; // Destroy the input context first.
            unsafe {
                XFreeGC(self.display, w.gc);
                XDestroyWindow(self.display, w.xwindow);
                XFlush(self.display);
            }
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
        self.drain_x_events();
        self.pending.drain(..).collect()
    }

    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.drain_x_events();
        if !self.pending.is_empty() {
            return self.pending.drain(..).collect();
        }
        // Simple sleep-and-poll loop (avoids libc poll bindings for v1).
        let deadline = timeout_ms.map(|ms| std::time::Instant::now() + Duration::from_millis(ms));
        loop {
            self.drain_x_events();
            if !self.pending.is_empty() {
                return self.pending.drain(..).collect();
            }
            if let Some(d) = deadline
                && std::time::Instant::now() >= d
            {
                return Vec::new();
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    fn set_title(&mut self, window: WindowHandle, title: &str) {
        if let Some(w) = self.find(window)
            && let Ok(c) = CString::new(title)
        {
            unsafe {
                XStoreName(self.display, w.xwindow, c.as_ptr());
                XFlush(self.display);
            }
        }
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        let dpi = self.dpi_scale;
        if let Some(w) = self.find_mut(window) {
            let width = (size.width * dpi).round().max(1.0) as u32;
            let height = (size.height * dpi).round().max(1.0) as u32;
            w.width = width;
            w.height = height;
            w.needs_full = true;
            let xw = w.xwindow;
            // For a fixed-size window, hints must be updated first or the WM will refuse the resize.
            let spec = HintSpec {
                position: None,
                ..w.hints
            };
            let mut hints = build_size_hints(&spec, width, height, dpi);
            unsafe {
                XSetWMNormalHints(self.display, xw, &mut hints);
                XResizeWindow(self.display, xw, width, height);
                XFlush(self.display);
            }
        }
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let (xwindow, gc, visual, depth, win_w, win_h, full) = {
            let Some(w) = self.find(window) else {
                return Err(SylumoError::Invalid("unknown window".into()));
            };
            (
                w.xwindow,
                w.gc,
                w.visual,
                w.depth as c_uint,
                w.width,
                w.height,
                w.needs_full,
            )
        };
        let width = fb.width().min(win_w);
        let height = fb.height().min(win_h);

        // Upload only the framebuffer dirty rectangle (everything when it is missing or after a resize / expose).
        let Some(region) = present_region(fb.dirty(), full, width, height) else {
            return Ok(());
        };
        let (rx, ry, rw, rh) = region;
        let needed = (rw as usize) * (rh as usize) * 4;
        self.present_buf.resize(needed, 0);

        // RGBA -> native 32bpp (assume little-endian BGRX for TrueColor).
        rgba_region_to_bgrx(
            fb.pixels(),
            fb.width() as usize,
            region,
            &mut self.present_buf,
        );

        // Safety: the data pointer is valid for the duration of `XPutImage`.
        // `XDestroyImage` would free the data (owned by Rust), so we null it before destroying the image.
        unsafe {
            let img = XCreateImage(
                self.display,
                visual,
                depth,
                ZPixmap,
                0,
                self.present_buf.as_mut_ptr() as *mut c_char,
                rw,
                rh,
                32,
                (rw * 4) as c_int,
            );
            if img.is_null() {
                return Err(SylumoError::Platform("XCreateImage failed".into()));
            }
            XPutImage(
                self.display,
                xwindow,
                gc,
                img,
                0,
                0,
                rx as c_int,
                ry as c_int,
                rw,
                rh,
            );
            (*img).data = ptr::null_mut();
            XDestroyImage(img);
            XFlush(self.display);
        }
        // A full-window upload lets the next present be partial again (only if it covered the whole window).
        if (rx, ry, rw, rh) == (0, 0, win_w, win_h)
            && let Some(w) = self.find_mut(window)
        {
            w.needs_full = false;
        }
        Ok(())
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        self.pending
            .push_back((Some(window), Event::RedrawRequested));
    }

    fn size(&self, window: WindowHandle) -> Size {
        self.find(window)
            .map(|w| {
                Size::new(
                    w.width as f32 / self.dpi_scale,
                    w.height as f32 / self.dpi_scale,
                )
            })
            .unwrap_or(Size::ZERO)
    }

    fn physical_framebuffer(&self) -> bool {
        true
    }

    fn scale(&self, _window: WindowHandle) -> Scale {
        Scale::new(self.dpi_scale)
    }

    fn set_cursor(&mut self, window: WindowHandle, cursor: Cursor) {
        let (slot, shape) = Self::cursor_slot(cursor);
        if self.cursors[slot] == 0 {
            self.cursors[slot] = unsafe { XCreateFontCursor(self.display, shape) };
        }
        let xcursor = self.cursors[slot];
        if let Some(w) = self.find(window) {
            unsafe {
                XDefineCursor(self.display, w.xwindow, xcursor);
                XFlush(self.display);
            }
        }
    }

    fn clipboard_set(&mut self, text: &str) {
        let sel = self.atoms.clipboard;
        self.selection_set(sel, text);
    }

    fn clipboard_get(&mut self) -> Option<String> {
        let sel = self.atoms.clipboard;
        self.selection_get(sel)
    }

    fn primary_set(&mut self, text: &str) {
        self.selection_set(XA_PRIMARY, text);
    }

    fn primary_get(&mut self) -> Option<String> {
        self.selection_get(XA_PRIMARY)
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

    fn set_ime_position(&mut self, window: WindowHandle, pos: Point) {
        if let Some(w) = self.find(window)
            && let Some(ic) = w.ic.as_ref()
        {
            ic.set_spot(
                (pos.x * self.dpi_scale).round() as i32,
                (pos.y * self.dpi_scale).round() as i32,
            );
        }
    }

    fn prefers_dark(&self) -> bool {
        if let Some(v) = self.dark_cache.get() {
            return v;
        }
        let v = self
            .dark_hint
            .or_else(sylumo_platform::desktop::gsettings_prefers_dark)
            .unwrap_or(false);
        self.dark_cache.set(Some(v));
        v
    }
}

#[cfg(test)]
mod tests {
    //! Live tests against a real X server (skipped if `$DISPLAY` is unset or unreachable).
    //! A second Xlib connection plays "another client".
    //!
    //! Xlib is not thread-safe across displays when Rust tests run in parallel; all live X11 tests share [`x11_test_lock`].

    use super::*;
    use std::sync::{Mutex, MutexGuard, mpsc};
    use std::time::Instant;
    use sylumo_core::window::WindowOptions;

    static X11_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn x11_test_lock() -> MutexGuard<'static, ()> {
        X11_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn platform() -> Option<(MutexGuard<'static, ()>, X11Platform)> {
        let guard = x11_test_lock();
        match X11Platform::connect() {
            Ok(p) => Some((guard, p)),
            Err(_) => None,
        }
    }

    /// Pumps the platform until `done()` or timeout, collecting events.
    fn pump_until(
        p: &mut X11Platform,
        timeout: Duration,
        mut done: impl FnMut(&[Event]) -> bool,
    ) -> Vec<Event> {
        let end = Instant::now() + timeout;
        let mut all = Vec::new();
        while Instant::now() < end {
            all.extend(p.wait_events(Some(10)));
            if done(&all) {
                break;
            }
        }
        all
    }

    fn open_display() -> *mut Display {
        unsafe { XOpenDisplay(ptr::null()) }
    }

    #[test]
    fn primary_and_clipboard_roundtrip_through_foreign_client() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let a = p.atoms;
        p.primary_set("primary ✓ text");
        p.clipboard_set("clip ✓ text");
        assert_eq!(p.primary_get().as_deref(), Some("primary ✓ text"));
        assert_eq!(p.clipboard_get().as_deref(), Some("clip ✓ text"));

        // A second client requests each selection; we must serve it.
        let (tx, rx) = mpsc::channel::<(Option<String>, Option<String>)>();
        let utf8 = a.utf8_string;
        std::thread::spawn(move || {
            let d = open_display();
            let root = unsafe { XRootWindow(d, 0) };
            let win = unsafe { XCreateSimpleWindow(d, root, 0, 0, 1, 1, 0, 0, 0) };
            let prop = intern(d, "SYLUMO_TEST_PROP");
            let clipboard = intern(d, "CLIPBOARD");
            let fetch = |selection: Atom| -> Option<String> {
                unsafe {
                    XDeleteProperty(d, win, prop);
                    XConvertSelection(d, selection, utf8, prop, win, CurrentTime);
                    XFlush(d);
                }
                let end = Instant::now() + Duration::from_secs(2);
                while Instant::now() < end {
                    while unsafe { XPending(d) } > 0 {
                        let mut ev: XEvent = unsafe { std::mem::zeroed() };
                        unsafe { XNextEvent(d, &mut ev) };
                        if unsafe { ev.type_ } == SelectionNotify {
                            let sel = unsafe { ev.xselection };
                            if sel.property == XNone {
                                return None;
                            }
                            let mut ty: Atom = 0;
                            let mut fmt: c_int = 0;
                            let mut n: std::os::raw::c_ulong = 0;
                            let mut after: std::os::raw::c_ulong = 0;
                            let mut data: *mut u8 = ptr::null_mut();
                            unsafe {
                                XGetWindowProperty(
                                    d,
                                    win,
                                    prop,
                                    0,
                                    1 << 16,
                                    1,
                                    AnyPropertyType,
                                    &mut ty,
                                    &mut fmt,
                                    &mut n,
                                    &mut after,
                                    &mut data,
                                );
                            }
                            if data.is_null() {
                                return None;
                            }
                            let s = unsafe { std::slice::from_raw_parts(data, n as usize) };
                            let out = String::from_utf8_lossy(s).into_owned();
                            unsafe { XFree(data as *mut _) };
                            return Some(out);
                        }
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                None
            };
            let prim = fetch(XA_PRIMARY);
            let clip = fetch(clipboard);
            unsafe {
                XDestroyWindow(d, win);
                XCloseDisplay(d);
            }
            let _ = tx.send((prim, clip));
        });
        let mut got = None;
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && got.is_none() {
            p.poll_events();
            got = rx.try_recv().ok();
            std::thread::sleep(Duration::from_millis(2));
        }
        let (prim, clip) = got.expect("foreign client finished");
        assert_eq!(prim.as_deref(), Some("primary ✓ text"));
        assert_eq!(clip.as_deref(), Some("clip ✓ text"));
    }

    #[test]
    fn xdnd_drop_delivers_file_paths() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p.create_window(&WindowOptions::new("dnd test")).unwrap();
        let target = p.find(h).unwrap().xwindow;
        // `XdndAware` must be advertised.
        let (ty, fmt, bytes) = p.read_property(target, p.atoms.xdnd_aware, false).unwrap();
        assert_eq!((ty, fmt), (XA_ATOM, 32));
        assert_eq!(bytes[0], 5);

        let (tx, rx) = mpsc::channel::<(bool, bool)>();
        std::thread::spawn(move || {
            let d = open_display();
            let root = unsafe { XRootWindow(d, 0) };
            let src = unsafe { XCreateSimpleWindow(d, root, 0, 0, 1, 1, 0, 0, 0) };
            let sel = intern(d, "XdndSelection");
            let uri_list = intern(d, "text/uri-list");
            let enter = intern(d, "XdndEnter");
            let position = intern(d, "XdndPosition");
            let status = intern(d, "XdndStatus");
            let drop = intern(d, "XdndDrop");
            let finished = intern(d, "XdndFinished");
            let copy = intern(d, "XdndActionCopy");
            unsafe {
                XSetSelectionOwner(d, sel, src, CurrentTime);
                XFlush(d);
            }
            let send = |ty: Atom, data: [c_long; 5]| unsafe {
                let mut ev: XEvent = std::mem::zeroed();
                ev.xclient = XClientMessageEvent {
                    type_: ClientMessage,
                    serial: 0,
                    send_event: 1,
                    display: d,
                    window: target,
                    message_type: ty,
                    format: 32,
                    data,
                };
                XSendEvent(d, target, 0, NoEventMask, &mut ev);
                XFlush(d);
            };
            let (mut rx_coord_x, mut rx_coord_y) = (0, 0);
            let mut child = 0;
            unsafe {
                XTranslateCoordinates(
                    d,
                    target,
                    root,
                    7,
                    9,
                    &mut rx_coord_x,
                    &mut rx_coord_y,
                    &mut child,
                );
            }
            send(enter, [src as c_long, 5 << 24, uri_list as c_long, 0, 0]);
            send(
                position,
                [
                    src as c_long,
                    0,
                    ((rx_coord_x << 16) | rx_coord_y) as c_long,
                    0,
                    copy as c_long,
                ],
            );
            let (mut got_status, mut got_finished) = (false, false);
            let mut sent_drop = false;
            let end = Instant::now() + Duration::from_secs(4);
            while Instant::now() < end && !got_finished {
                while unsafe { XPending(d) } > 0 {
                    let mut ev: XEvent = unsafe { std::mem::zeroed() };
                    unsafe { XNextEvent(d, &mut ev) };
                    match unsafe { ev.type_ } {
                        SelectionRequest => {
                            let req = unsafe { ev.xselectionrequest };
                            let body =
                                b"# files\r\nfile:///tmp/sylumo%20drop/a.txt\r\nfile:///tmp/b.png\r\n";
                            unsafe {
                                XChangeProperty(
                                    d,
                                    req.requestor,
                                    req.property,
                                    uri_list,
                                    8,
                                    PropModeReplace,
                                    body.as_ptr(),
                                    body.len() as c_int,
                                );
                                let mut reply: XEvent = std::mem::zeroed();
                                reply.xselection = XSelectionEvent {
                                    type_: SelectionNotify,
                                    serial: 0,
                                    send_event: 1,
                                    display: d,
                                    requestor: req.requestor,
                                    selection: req.selection,
                                    target: req.target,
                                    property: req.property,
                                    time: req.time,
                                };
                                XSendEvent(d, req.requestor, 0, 0, &mut reply);
                                XFlush(d);
                            }
                        }
                        ClientMessage => {
                            let m = unsafe { ev.xclient };
                            if m.message_type == status && !sent_drop {
                                got_status = m.data[1] & 1 == 1;
                                sent_drop = true;
                                send(drop, [src as c_long, 0, 0, 0, 0]);
                            } else if m.message_type == finished {
                                got_finished = m.data[1] & 1 == 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            unsafe {
                XDestroyWindow(d, src);
                XCloseDisplay(d);
            }
            let _ = tx.send((got_status, got_finished));
        });

        let mut result = None;
        let mut events = Vec::new();
        let end = Instant::now() + Duration::from_secs(6);
        while Instant::now() < end && result.is_none() {
            events.extend(p.wait_events(Some(5)));
            result = rx.try_recv().ok();
        }
        events.extend(p.poll_events());
        let (status_ok, finished_ok) = result.expect("source thread finished");
        assert!(status_ok, "XdndStatus accepted");
        assert!(finished_ok, "XdndFinished accepted");
        let enter = events.iter().find_map(|e| match e {
            Event::DragEnter { paths, .. } => Some(paths.clone()),
            _ => None,
        });
        assert_eq!(
            enter,
            Some(vec![
                "/tmp/sylumo drop/a.txt".to_string(),
                "/tmp/b.png".to_string()
            ])
        );
        let dropped = events.iter().find_map(|e| match e {
            Event::Drop { paths, .. } => Some(paths.clone()),
            _ => None,
        });
        assert_eq!(
            dropped,
            Some(vec![
                "/tmp/sylumo drop/a.txt".to_string(),
                "/tmp/b.png".to_string()
            ])
        );
        p.destroy_window(h);
    }

    /// Sends a synthetic key press for `keysym` to `window`.
    fn send_key(p: &mut X11Platform, window: Window, keysym: KeySym) {
        unsafe {
            let keycode = XKeysymToKeycode(p.display, keysym) as c_uint;
            let root = XRootWindow(p.display, p.screen);
            let mut ev: XEvent = std::mem::zeroed();
            ev.xkey = XKeyEvent {
                type_: KeyPress,
                serial: 0,
                send_event: 1,
                display: p.display,
                window,
                root,
                subwindow: 0,
                time: CurrentTime,
                x: 1,
                y: 1,
                x_root: 1,
                y_root: 1,
                state: 0,
                keycode,
                same_screen: 1,
            };
            XSendEvent(p.display, window, 0, KeyPressMask, &mut ev);
            XFlush(p.display);
        }
    }

    #[test]
    fn keys_work_with_and_without_xim() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p.create_window(&WindowOptions::new("ime test")).unwrap();
        let xw = p.find(h).unwrap().xwindow;
        let have_ic = p.find(h).unwrap().ic.is_some();
        eprintln!("XIM available: {} (IC created: {have_ic})", p.xim.is_some());

        p.set_ime_position(h, Point::new(12.0, 34.0));

        send_key(&mut p, xw, 'a' as KeySym);
        let ev = pump_until(&mut p, Duration::from_secs(2), |e| {
            e.iter().any(|e| matches!(e, Event::KeyDown { .. }))
        });
        assert!(
            ev.iter().any(|e| matches!(e, Event::TextInput { ch: 'a' })),
            "{ev:?}"
        );
        assert!(ev.iter().any(|e| matches!(
            e,
            Event::KeyDown {
                key: KeyCode::Char('a'),
                ..
            }
        )));

        p.windows.iter_mut().for_each(|w| w.ic = None);
        p.xim = None;
        send_key(&mut p, xw, 'b' as KeySym);
        let ev = pump_until(&mut p, Duration::from_secs(2), |e| {
            e.iter().any(|e| matches!(e, Event::KeyDown { .. }))
        });
        assert!(
            ev.iter().any(|e| matches!(e, Event::TextInput { ch: 'b' })),
            "{ev:?}"
        );
        p.destroy_window(h);
    }

    #[test]
    fn prefers_dark_is_stable() {
        let Some((_lock, p)) = platform() else { return };
        assert_eq!(p.prefers_dark(), p.prefers_dark());
    }

    // ----- Pure helpers -------------------------------------------------

    fn spec(resizable: bool) -> HintSpec {
        HintSpec {
            resizable,
            min: Some(Size::new(100.0, 50.0)),
            max: Some(Size::new(400.0, 300.0)),
            position: None,
        }
    }

    #[test]
    fn size_hints_scale_with_dpi() {
        let h = build_size_hints(&spec(true), 400, 300, 2.0);
        assert_eq!(h.flags, PSize | PMinSize | PMaxSize);
        assert_eq!((h.min_width, h.min_height), (200, 100));
        assert_eq!((h.max_width, h.max_height), (800, 600));
        let f = build_size_hints(&spec(false), 640, 480, 1.0);
        assert_eq!(
            (f.min_width, f.max_width, f.min_height, f.max_height),
            (640, 640, 480, 480)
        );
        let with_pos = HintSpec {
            position: Some((5, 6)),
            ..spec(true)
        };
        let p = build_size_hints(&with_pos, 1, 1, 1.0);
        assert!(p.flags & (USPosition | PPosition) == (USPosition | PPosition));
        assert_eq!((p.x, p.y), (5, 6));
    }

    #[test]
    fn dpi_precedence() {
        assert_eq!(dpi_from(Some(192.0), Some(120.0)), 2.0);
        assert_eq!(dpi_from(None, Some(144.0)), 1.5);
        assert_eq!(dpi_from(None, None), 1.0);
        assert_eq!(dpi_from(None, Some(-1.0)), 1.0);
    }

    #[test]
    fn motif_only_when_undecorated() {
        assert_eq!(motif_hints(true), None);
        let m = motif_hints(false).unwrap();
        assert_eq!(m[0] & MWM_HINTS_DECORATIONS, MWM_HINTS_DECORATIONS);
        assert_eq!(m[2], 0); // decorations = none
    }

    #[test]
    fn icon_is_argb_cardinals() {
        let px = [255, 0, 0, 255, 0, 255, 0, 128];
        let d = net_wm_icon_data(2, 1, &px).unwrap();
        assert_eq!(d, vec![2, 1, 0xFFFF_0000, 0x8000_FF00]);
        assert!(net_wm_icon_data(0, 1, &px).is_none());
        assert!(net_wm_icon_data(2, 2, &px).is_none()); // Buffer too short for 2x2.
        assert!(net_wm_icon_data(u32::MAX, u32::MAX, &px).is_none());
    }

    #[test]
    fn present_region_clamps_dirty() {
        let r = |x, y, w, h| Some(Rect::from_xywh(x, y, w, h));
        assert_eq!(present_region(None, false, 100, 50), Some((0, 0, 100, 50)));
        assert_eq!(
            present_region(r(10.5, 4.2, 20.0, 10.0), false, 100, 50),
            Some((10, 4, 21, 11))
        );
        assert_eq!(
            present_region(r(10.0, 4.0, 2.0, 2.0), true, 100, 50),
            Some((0, 0, 100, 50))
        );
        assert_eq!(
            present_region(r(90.0, 40.0, 50.0, 50.0), false, 100, 50),
            Some((90, 40, 10, 10))
        );
        assert_eq!(
            present_region(r(200.0, 0.0, 5.0, 5.0), false, 100, 50),
            None
        );
        assert_eq!(
            present_region(r(-30.0, -30.0, 10.0, 10.0), false, 100, 50),
            None
        );
    }

    #[test]
    fn region_conversion_swaps_to_bgrx() {
        let mut src = Vec::new();
        for i in 0..6u8 {
            src.extend_from_slice(&[i, 0, 100 + i, 7]);
        }
        let mut dst = vec![0u8; 2 * 4];
        rgba_region_to_bgrx(&src, 3, (1, 1, 2, 1), &mut dst);
        assert_eq!(dst, vec![104, 0, 4, 255, 105, 0, 5, 255]);
    }

    #[test]
    fn scrolls_merge_only_with_same_modifiers() {
        let m = Modifiers::default();
        let mk = |dy: f32, modifiers| Event::PointerScroll {
            pos: Point::new(1.0, 2.0),
            delta_x: 0.0,
            delta_y: dy,
            modifiers,
        };
        let mut a = mk(24.0, m);
        assert!(merge_scroll(&mut a, &mk(-8.0, m)));
        assert_eq!(a, mk(16.0, m));
        let ctrl = Modifiers { ctrl: true, ..m };
        assert!(!merge_scroll(&mut a, &mk(1.0, ctrl)));
        assert!(!merge_scroll(&mut a, &Event::RedrawRequested));
    }

    // ----- Live X server --------------------------------------------------

    fn longs(bytes: &[u8]) -> Vec<u64> {
        bytes
            .as_chunks::<{ std::mem::size_of::<c_ulong>() }>()
            .0
            .iter()
            // Xlib sign-extends 32-bit items into `long`: keep the low 32 bits.
            .map(|c| u64::from_ne_bytes(*c) & 0xFFFF_FFFF)
            .collect()
    }

    #[test]
    fn undecorated_window_gets_motif_hints() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let plain = p.create_window(&WindowOptions::new("deco")).unwrap();
        let bare = p
            .create_window(&WindowOptions::new("bare").decorated(false))
            .unwrap();
        let atom = p.atoms.motif_wm_hints;
        let xw_plain = p.find(plain).unwrap().xwindow;
        let xw_bare = p.find(bare).unwrap().xwindow;
        assert!(p.read_property(xw_plain, atom, false).is_none());
        let (ty, fmt, bytes) = p.read_property(xw_bare, atom, false).unwrap();
        assert_eq!((ty, fmt), (atom, 32));
        let v = longs(&bytes);
        assert_eq!(v.len(), 5);
        assert_eq!(
            v[0] & MWM_HINTS_DECORATIONS as u64,
            MWM_HINTS_DECORATIONS as u64
        );
        assert_eq!(v[2], 0);
        p.destroy_window(plain);
        p.destroy_window(bare);
    }

    #[test]
    fn icon_sets_net_wm_icon() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let pixels = vec![
            10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 1, 2, 3, 4,
        ];
        let h = p
            .create_window(&WindowOptions::new("icon").icon_rgba(2, 2, pixels))
            .unwrap();
        let xw = p.find(h).unwrap().xwindow;
        let (ty, fmt, bytes) = p.read_property(xw, p.atoms.net_wm_icon, false).unwrap();
        assert_eq!((ty, fmt), (XA_CARDINAL, 32));
        let v = longs(&bytes);
        assert_eq!(&v[..3], &[2, 2, 0xFF0A_141E]);
        assert_eq!(v.len(), 2 + 4);
        assert_eq!(v[5], 0x0401_0203);
        let h2 = p.create_window(&WindowOptions::new("noicon")).unwrap();
        let xw2 = p.find(h2).unwrap().xwindow;
        assert!(p.read_property(xw2, p.atoms.net_wm_icon, false).is_none());
        p.destroy_window(h);
        p.destroy_window(h2);
    }

    #[test]
    fn dpi_change_refreshes_normal_hints_and_size() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        p.dpi_scale = 1.0; // Deterministic regardless of the host `Xft.dpi`.
        let opts = WindowOptions::new("dpi")
            .size(Size::new(200.0, 100.0))
            .resizable(false);
        let h = p.create_window(&opts).unwrap();
        let xw = p.find(h).unwrap().xwindow;
        let hints = |p: &mut X11Platform| {
            let (_, fmt, bytes) = p.read_property(xw, XA_WM_NORMAL_HINTS, false).unwrap();
            assert_eq!(fmt, 32);
            longs(&bytes)
        };
        let v = hints(&mut p);
        assert_eq!((v[5], v[6], v[7], v[8]), (200, 100, 200, 100));

        p.apply_dpi(2.0);
        let v = hints(&mut p);
        assert_eq!((v[5], v[6], v[7], v[8]), (400, 200, 400, 200));
        assert_eq!(p.size(h), Size::new(200.0, 100.0)); // Logical size is unchanged.
        assert_eq!(p.find(h).unwrap().width, 400);
        let ev = p.poll_window_events();
        assert!(
            ev.iter()
                .any(|(w, e)| *w == Some(h) && *e == Event::RedrawRequested)
        );

        p.apply_dpi(2.0);
        assert!(p.pending.is_empty());
        p.destroy_window(h);
    }

    #[test]
    fn set_size_updates_fixed_size_hints() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p
            .create_window(
                &WindowOptions::new("fixed")
                    .size(Size::new(120.0, 80.0))
                    .resizable(false),
            )
            .unwrap();
        p.set_size(h, Size::new(300.0, 200.0));
        let xw = p.find(h).unwrap().xwindow;
        let (_, _, bytes) = p.read_property(xw, XA_WM_NORMAL_HINTS, false).unwrap();
        let v = longs(&bytes);
        let d = p.dpi_scale;
        assert_eq!(v[5] as f32, (300.0 * d).round());
        assert_eq!(v[7] as f32, (300.0 * d).round());
        p.destroy_window(h);
    }

    #[test]
    fn partial_present_covers_dirty_and_resets_full_flag() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p.create_window(&WindowOptions::new("present")).unwrap();
        let (w, hgt) = {
            let w = p.find(h).unwrap();
            (w.width, w.height)
        };
        let mut fb = Framebuffer::new(w, hgt);
        fb.clear(sylumo_core::color::Color::from_rgb(10, 20, 30));
        assert!(p.find(h).unwrap().needs_full);
        p.present(h, &fb).unwrap();
        assert!(
            !p.find(h).unwrap().needs_full,
            "full present re-arms partial mode"
        );
        fb.take_dirty();
        fb.fill_rect(
            Rect::from_xywh(5.0, 5.0, 8.0, 8.0),
            sylumo_core::color::Color::from_rgb(200, 0, 0),
            Rect::from_xywh(0.0, 0.0, w as f32, hgt as f32),
        );
        assert_eq!(fb.dirty(), Some(Rect::from_xywh(5.0, 5.0, 8.0, 8.0)));
        p.present(h, &fb).unwrap();
        assert_eq!(
            p.present_buf.len(),
            8 * 8 * 4,
            "only the dirty region was converted"
        );
        fb.take_dirty();
        p.present(h, &fb).unwrap();
        assert_eq!(p.present_buf.len(), (w * hgt * 4) as usize);
        p.destroy_window(h);
    }

    /// Sends a synthetic wheel-button press to `window`.
    fn send_button(p: &mut X11Platform, window: Window, button: c_uint, time: Time) {
        unsafe {
            let root = XRootWindow(p.display, p.screen);
            let mut ev: XEvent = std::mem::zeroed();
            ev.xbutton = XButtonEvent {
                type_: ButtonPress,
                serial: 0,
                send_event: 1,
                display: p.display,
                window,
                root,
                subwindow: 0,
                time,
                x: 10,
                y: 12,
                x_root: 10,
                y_root: 12,
                state: 0,
                button,
                same_screen: 1,
            };
            XSendEvent(p.display, window, 0, ButtonPressMask, &mut ev);
            XFlush(p.display);
        }
    }

    fn scrolls(events: &[Event]) -> Vec<(f32, f32)> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::PointerScroll {
                    delta_x, delta_y, ..
                } => Some((*delta_x, *delta_y)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn legacy_wheel_buttons_accumulate_and_cover_horizontal() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p.create_window(&WindowOptions::new("wheel")).unwrap();
        let xw = p.find(h).unwrap().xwindow;
        p.xi_scroll_time = None;
        for b in [4, 4, 5] {
            send_button(&mut p, xw, b, 100);
        }
        let ev = pump_until(&mut p, Duration::from_secs(2), |e| !scrolls(e).is_empty());
        std::thread::sleep(Duration::from_millis(50));
        let mut ev2 = ev;
        ev2.extend(p.poll_events());
        assert_eq!(scrolls(&ev2), vec![(0.0, xi2::SCROLL_NOTCH_PX)], "{ev2:?}");

        send_button(&mut p, xw, 6, 200);
        let ev = pump_until(&mut p, Duration::from_secs(2), |e| !scrolls(e).is_empty());
        assert_eq!(scrolls(&ev), vec![(xi2::SCROLL_NOTCH_PX, 0.0)]);
        assert!(!ev.iter().any(|e| matches!(e, Event::PointerDown { .. })));
        p.destroy_window(h);
    }

    #[test]
    fn legacy_wheel_is_dropped_after_xi2_scroll_with_same_time() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let h = p.create_window(&WindowOptions::new("dup")).unwrap();
        let xw = p.find(h).unwrap().xwindow;
        p.xi_scroll_time = Some(5000);
        send_button(&mut p, xw, 5, 5000); // Same server timestamp -> duplicate.
        std::thread::sleep(Duration::from_millis(100));
        let ev = p.poll_events();
        assert!(scrolls(&ev).is_empty(), "{ev:?}");
        send_button(&mut p, xw, 5, 9000); // Different timestamp -> real event.
        let ev = pump_until(&mut p, Duration::from_secs(2), |e| !scrolls(e).is_empty());
        assert_eq!(scrolls(&ev), vec![(0.0, -xi2::SCROLL_NOTCH_PX)]);
        p.destroy_window(h);
    }

    #[test]
    fn xi2_is_optional_and_pointer_walk_is_safe() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        eprintln!("XI2 smooth scroll available: {}", p.xi2.is_some());
        let h = p.create_window(&WindowOptions::new("walk")).unwrap();
        if let Some((found, _, _)) = p.window_under_pointer() {
            assert_eq!(found, h);
        }
        p.xi2 = None;
        let mut ev: XEvent = unsafe { std::mem::zeroed() };
        ev.xcookie = XGenericEventCookie {
            type_: GenericEvent,
            serial: 0,
            send_event: 0,
            display: p.display,
            extension: 12345,
            evtype: 17,
            cookie: 0,
            data: ptr::null_mut(),
        };
        assert!(p.translate_event(&mut ev).is_none());
        p.destroy_window(h);
    }

    #[test]
    fn windows_are_tagged() {
        let Some((_lock, mut p)) = platform() else {
            return;
        };
        let a = p.create_window(&WindowOptions::new("a")).unwrap();
        let b = p.create_window(&WindowOptions::new("b")).unwrap();
        let xb = p.find(b).unwrap().xwindow;
        send_key(&mut p, xb, 'z' as KeySym);
        let end = Instant::now() + Duration::from_secs(2);
        let mut tagged = Vec::new();
        while Instant::now() < end
            && !tagged
                .iter()
                .any(|(_, e)| matches!(e, Event::KeyDown { .. }))
        {
            tagged.extend(p.wait_window_events(Some(10)));
        }
        let kd = tagged
            .iter()
            .find(|(_, e)| matches!(e, Event::KeyDown { .. }))
            .unwrap();
        assert_eq!(kd.0, Some(b));
        assert_ne!(kd.0, Some(a));
        p.destroy_window(a);
        p.destroy_window(b);
    }
}
