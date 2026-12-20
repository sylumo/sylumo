//! Minimal Wayland wire protocol (client side, no code generation).
//!
//! This client is hand-written and does not link `libwayland`. `mmap` / `memfd_create` / `poll` are linked from libc via FFI.
//!
//! # Safety
//! `mmap` / `memfd_create` / `poll` are linked from libc; callers pass valid FDs and sizes.

#![allow(dead_code)]

use std::collections::HashMap;
use std::ffi::CString;
use std::io::Write;
use std::mem;
use std::os::raw::{c_int, c_short, c_uint, c_ulong, c_void};
use std::os::unix::io::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use sylumo_core::error::{Result, SylumoError};

const PROT_READ: c_int = 0x1;
const PROT_WRITE: c_int = 0x2;
const MAP_SHARED: c_int = 0x01;
const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

#[repr(C)]
struct pollfd {
    fd: c_int,
    events: c_short,
    revents: c_short,
}

const POLLIN: c_short = 0x001;

unsafe extern "C" {
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> c_int;
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
    fn poll(fds: *mut pollfd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn ftruncate(fd: c_int, length: i64) -> c_int;
}

use std::os::raw::c_char;

pub const WL_DISPLAY_ID: u32 = 1;
pub const WL_SHM_FORMAT_XRGB8888: u32 = 1;
pub const WL_POINTER_AXIS_VERTICAL_SCROLL: u32 = 1;
pub const WL_POINTER_AXIS_HORIZONTAL_SCROLL: u32 = 0;

/// `wl_shm.format.argb8888` (cursor buffers).
pub const WL_SHM_FORMAT_ARGB8888: u32 = 0;

/// `zxdg_toplevel_decoration_v1.mode`.
pub const DECORATION_CLIENT_SIDE: u32 = 1;
/// `zxdg_toplevel_decoration_v1.mode`.
pub const DECORATION_SERVER_SIDE: u32 = 2;

/// `wl_data_device_manager.dnd_action`.
pub const DND_ACTION_COPY: u32 = 1;

pub const MOD_SHIFT: u32 = 1 << 0;
pub const MOD_CTRL: u32 = 1 << 2;
pub const MOD_ALT: u32 = 1 << 3;
pub const MOD_META: u32 = 1 << 6;

/// Raw Wayland message decoded from the stream.
#[derive(Debug, Clone)]
pub struct Message {
    pub id: u32,
    pub opcode: u16,
    pub body: Vec<u8>,
    pub fds: Vec<RawFd>,
}

#[derive(Debug, Clone)]
pub enum WaylandEvent {
    SyncDone,
    Global {
        name: u32,
        interface: String,
        version: u32,
    },
    GlobalRemove {
        name: u32,
    },
    XdgWmBasePing {
        serial: u32,
    },
    XdgSurfaceConfigure {
        id: u32,
        serial: u32,
    },
    XdgToplevelConfigure {
        id: u32,
        width: i32,
        height: i32,
    },
    XdgToplevelClose {
        id: u32,
    },
    /// `wl_surface.enter`: the surface now overlaps `output`.
    SurfaceEnter {
        surface_id: u32,
        output: u32,
    },
    /// `wl_surface.leave`.
    SurfaceLeave {
        surface_id: u32,
        output: u32,
    },
    /// `wl_output.scale`.
    OutputScale {
        id: u32,
        factor: i32,
    },
    /// Another client requested our clipboard contents (`wl_data_source.send`).
    DataSourceSend {
        id: u32,
        mime: String,
        fd: RawFd,
    },
    /// Our clipboard source was replaced (`wl_data_source.cancelled`).
    DataSourceCancelled {
        id: u32,
    },
    PointerEnter {
        surface_id: u32,
        x: f32,
        y: f32,
    },
    PointerLeave,
    PointerMotion {
        x: f32,
        y: f32,
    },
    PointerButton {
        button: u32,
        state: u32,
    },
    PointerAxis {
        axis: u32,
        value: f32,
    },
    KeyboardKey {
        key: u32,
        state: u32,
    },
    KeyboardModifiers {
        depressed: u32,
    },
    /// `zxdg_toplevel_decoration_v1.configure`.
    DecorationConfigure {
        id: u32,
        mode: u32,
    },
    /// `wp_fractional_scale_v1.preferred_scale` (120ths).
    FractionalScale {
        id: u32,
        scale: u32,
    },
    /// `zwp_text_input_v3.enter`.
    TextInputEnter {
        surface_id: u32,
    },
    /// `zwp_text_input_v3.leave`.
    TextInputLeave {
        surface_id: u32,
    },
    /// `zwp_text_input_v3.preedit_string` (empty = none).
    TextInputPreedit {
        text: String,
    },
    /// `zwp_text_input_v3.commit_string` (empty = none).
    TextInputCommit {
        text: String,
    },
    /// `zwp_text_input_v3.delete_surrounding_text`.
    TextInputDelete {
        before: u32,
        after: u32,
    },
    /// `zwp_text_input_v3.done`.
    TextInputDone {
        serial: u32,
    },
    /// `wl_data_device.enter`: a drag entered `surface_id` (`offer` 0 = none).
    DndEnter {
        surface_id: u32,
        x: f32,
        y: f32,
        offer: u32,
        serial: u32,
    },
    /// `wl_data_device.motion`.
    DndMotion {
        x: f32,
        y: f32,
    },
    /// `wl_data_device.leave`.
    DndLeave,
    /// `wl_data_device.drop`.
    DndDrop,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Display,
    Registry,
    Callback,
    Compositor,
    Shm,
    ShmPool,
    Buffer,
    Surface,
    Seat,
    Pointer,
    Keyboard,
    XdgWmBase,
    XdgSurface,
    XdgToplevel,
    Output,
    DataDeviceManager,
    DataDevice,
    DataSource,
    DataOffer,
    DecorationManager,
    ToplevelDecoration,
    TextInputManager,
    TextInput,
    FractionalScaleManager,
    FractionalScale,
    Viewporter,
    Viewport,
}

pub struct Connection {
    stream: UnixStream,
    read_buf: Vec<u8>,
    pub next_id: u32,
    pub objects: HashMap<u32, ObjectKind>,
    pub registry_id: u32,
    pub compositor_id: u32,
    pub shm_id: u32,
    pub xdg_wm_base_id: u32,
    pub seat_id: u32,
    pub pointer_id: u32,
    pub keyboard_id: u32,
    pub globals: HashMap<String, (u32, u32)>,
    pub pending_fds: Vec<RawFd>,
    pub keyboard_mods: u32,
    /// `wl_output` globals seen in the registry: `(name, version)`.
    pub output_globals: Vec<(u32, u32)>,
    /// Bound `wl_output` objects -> integer scale factor.
    pub outputs: HashMap<u32, i32>,
    pub data_device_manager_id: u32,
    pub data_device_id: u32,
    /// Serial of the last input event (needed for `set_selection`).
    pub last_serial: u32,
    /// MIME types advertised by each `wl_data_offer`.
    pub offers: HashMap<u32, Vec<String>>,
    /// Offer that currently holds the clipboard selection.
    pub selection_offer: Option<u32>,
    /// `zxdg_decoration_manager_v1` (0 = not advertised).
    pub decoration_manager_id: u32,
    /// `zwp_text_input_manager_v3` (0 = not advertised / no seat).
    pub text_input_manager_id: u32,
    /// `zwp_text_input_v3` for our seat (0 = none).
    pub text_input_id: u32,
    /// `wp_fractional_scale_manager_v1` (0 = unavailable; also needs `wp_viewporter`).
    pub fractional_manager_id: u32,
    /// `wp_viewporter` (0 = not advertised).
    pub viewporter_id: u32,
    /// Bound `wl_data_device_manager` version (`set_actions`/`finish` require 3).
    pub data_manager_version: u32,
    /// Serial of the last `wl_pointer.enter` (needed for `set_cursor`).
    pub pointer_serial: u32,
    /// DnD action chosen by the compositor for each `wl_data_offer` (`wl_data_offer.action`).
    pub offer_actions: HashMap<u32, u32>,
    /// Events seen during `roundtrip` that still need to reach the platform.
    deferred: std::collections::VecDeque<WaylandEvent>,
}

impl Connection {
    fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            read_buf: Vec::new(),
            next_id: WL_DISPLAY_ID + 1,
            objects: HashMap::new(),
            registry_id: 0,
            compositor_id: 0,
            shm_id: 0,
            xdg_wm_base_id: 0,
            seat_id: 0,
            pointer_id: 0,
            keyboard_id: 0,
            globals: HashMap::new(),
            pending_fds: Vec::new(),
            keyboard_mods: 0,
            output_globals: Vec::new(),
            outputs: HashMap::new(),
            data_device_manager_id: 0,
            data_device_id: 0,
            last_serial: 0,
            offers: HashMap::new(),
            selection_offer: None,
            decoration_manager_id: 0,
            text_input_manager_id: 0,
            text_input_id: 0,
            fractional_manager_id: 0,
            viewporter_id: 0,
            data_manager_version: 0,
            pointer_serial: 0,
            offer_actions: HashMap::new(),
            deferred: Default::default(),
        }
    }

    pub fn connect() -> Result<Self> {
        let path = socket_path()?;
        let stream = UnixStream::connect(&path)
            .map_err(|e| SylumoError::Platform(format!("Wayland connect {path:?}: {e}")))?;
        let mut conn = Self::new(stream);
        conn.objects.insert(WL_DISPLAY_ID, ObjectKind::Display);
        conn.setup()?;
        Ok(conn)
    }

    /// Wraps an already-connected stream (tests: socketpair with a fake compositor).
    #[cfg(test)]
    pub fn from_stream(stream: UnixStream) -> Result<Self> {
        let mut conn = Self::new(stream);
        conn.objects.insert(WL_DISPLAY_ID, ObjectKind::Display);
        conn.setup()?;
        Ok(conn)
    }

    pub fn alloc_id(&mut self, kind: ObjectKind) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.objects.insert(id, kind);
        id
    }

    fn setup(&mut self) -> Result<()> {
        let registry_id = self.alloc_id(ObjectKind::Registry);
        self.registry_id = registry_id;
        self.write_request(WL_DISPLAY_ID, 1, &[registry_id])?;
        self.roundtrip()?;
        self.bind_globals()?;
        self.roundtrip()?;

        if self.compositor_id == 0 || self.shm_id == 0 || self.xdg_wm_base_id == 0 {
            return Err(SylumoError::Platform(
                "compositor missing wl_compositor, wl_shm, or xdg_wm_base".into(),
            ));
        }

        if let Some(&(name, version)) = self.globals.get("wl_seat") {
            let seat_id = self.alloc_id(ObjectKind::Seat);
            self.seat_id = seat_id;
            let ver = version.min(7);
            self.registry_bind(name, "wl_seat", ver, seat_id)?;
            self.roundtrip()?;

            let pointer_id = self.alloc_id(ObjectKind::Pointer);
            let keyboard_id = self.alloc_id(ObjectKind::Keyboard);
            self.pointer_id = pointer_id;
            self.keyboard_id = keyboard_id;
            self.write_request(self.seat_id, 0, &[pointer_id])?;
            self.write_request(self.seat_id, 1, &[keyboard_id])?;
            self.flush()?;
        }

        // wl_output (HiDPI scale): bind every output; `scale` needs version 2.
        let outputs = self.output_globals.clone();
        for (name, version) in outputs {
            let id = self.alloc_id(ObjectKind::Output);
            self.outputs.insert(id, 1);
            self.registry_bind(name, "wl_output", version.min(3), id)?;
        }

        // wl_data_device_manager -> clipboard (needs a seat).
        if let (Some(&(name, version)), true) = (
            self.globals.get("wl_data_device_manager"),
            self.seat_id != 0,
        ) {
            let mgr = self.alloc_id(ObjectKind::DataDeviceManager);
            self.data_device_manager_id = mgr;
            let ver = version.min(3);
            self.data_manager_version = ver;
            self.registry_bind(name, "wl_data_device_manager", ver, mgr)?;
            let dev = self.alloc_id(ObjectKind::DataDevice);
            self.data_device_id = dev;
            // wl_data_device_manager.get_data_device(new_id, seat).
            self.write_request(mgr, 1, &[dev, self.seat_id])?;
        }
        self.bind_optional_globals()?;
        self.flush()?;
        if !self.outputs.is_empty() || self.data_device_id != 0 || self.text_input_id != 0 {
            // Collect initial output scales and the current selection.
            self.roundtrip()?;
        }
        // Initial registry / output / selection state is already reflected in `self`; only events from later roundtrips (for example window creation) matter.
        self.deferred.clear();
        Ok(())
    }

    /// Bind optional protocols we use when the compositor advertises them: `zxdg_decoration_manager_v1`, `zwp_text_input_manager_v3` (+ `zwp_text_input_v3` per seat), `wp_viewporter`, and `wp_fractional_scale_manager_v1` (fractional scale needs both: the viewport maps a fractional-sized buffer onto the logical surface).
    fn bind_optional_globals(&mut self) -> Result<()> {
        if let Some(&(name, version)) = self.globals.get("zxdg_decoration_manager_v1") {
            let id = self.alloc_id(ObjectKind::DecorationManager);
            self.decoration_manager_id = id;
            self.registry_bind(name, "zxdg_decoration_manager_v1", version.min(1), id)?;
        }
        if self.seat_id != 0
            && let Some(&(name, version)) = self.globals.get("zwp_text_input_manager_v3")
        {
            let mgr = self.alloc_id(ObjectKind::TextInputManager);
            self.text_input_manager_id = mgr;
            self.registry_bind(name, "zwp_text_input_manager_v3", version.min(1), mgr)?;
            let ti = self.alloc_id(ObjectKind::TextInput);
            self.text_input_id = ti;
            // zwp_text_input_manager_v3.get_text_input(new_id, seat).
            self.write_request(mgr, 1, &[ti, self.seat_id])?;
        }
        if let (Some(&(vp_name, vp_ver)), Some(&(fs_name, fs_ver))) = (
            self.globals.get("wp_viewporter"),
            self.globals.get("wp_fractional_scale_manager_v1"),
        ) {
            let vp = self.alloc_id(ObjectKind::Viewporter);
            let fs = self.alloc_id(ObjectKind::FractionalScaleManager);
            self.viewporter_id = vp;
            self.fractional_manager_id = fs;
            self.registry_bind(vp_name, "wp_viewporter", vp_ver.min(1), vp)?;
            self.registry_bind(fs_name, "wp_fractional_scale_manager_v1", fs_ver.min(1), fs)?;
        }
        Ok(())
    }

    fn bind_globals(&mut self) -> Result<()> {
        let compositor = *self
            .globals
            .get("wl_compositor")
            .ok_or_else(|| SylumoError::Platform("no wl_compositor global".into()))?;
        let shm = *self
            .globals
            .get("wl_shm")
            .ok_or_else(|| SylumoError::Platform("no wl_shm global".into()))?;
        let xdg = *self
            .globals
            .get("xdg_wm_base")
            .ok_or_else(|| SylumoError::Platform("no xdg_wm_base global".into()))?;

        let comp_id = self.alloc_id(ObjectKind::Compositor);
        let shm_id = self.alloc_id(ObjectKind::Shm);
        let xdg_id = self.alloc_id(ObjectKind::XdgWmBase);
        self.compositor_id = comp_id;
        self.shm_id = shm_id;
        self.xdg_wm_base_id = xdg_id;

        self.registry_bind(compositor.0, "wl_compositor", compositor.1.min(4), comp_id)?;
        self.registry_bind(shm.0, "wl_shm", shm.1.min(1), shm_id)?;
        self.registry_bind(xdg.0, "xdg_wm_base", xdg.1.min(4), xdg_id)?;
        self.flush()?;
        Ok(())
    }

    fn registry_bind(&mut self, name: u32, interface: &str, version: u32, id: u32) -> Result<()> {
        let mut args: Vec<u8> = Vec::new();
        write_u32(&mut args, name);
        write_string(&mut args, interface);
        write_u32(&mut args, version);
        write_u32(&mut args, id);
        self.write_message(self.registry_id, 0, &args, &[])?;
        Ok(())
    }

    /// Blocking roundtrip via `wl_display.sync`.
    ///
    /// Events other than the sync callback are not lost: they are queued and returned by the next [`Connection::read_messages`].
    pub fn roundtrip(&mut self) -> Result<()> {
        let cb = self.alloc_id(ObjectKind::Callback);
        self.write_request(WL_DISPLAY_ID, 0, &[cb])?;
        self.flush()?;
        let mut idle_polls = 0;
        loop {
            let evs = self.read_raw()?;
            let mut done = false;
            for ev in evs {
                if matches!(ev, WaylandEvent::SyncDone) {
                    done = true;
                } else {
                    self.deferred.push_back(ev);
                }
            }
            if done {
                return Ok(());
            }
            // `read_raw` never blocks; wait on the socket here.
            if !self.poll_socket(1000)? {
                idle_polls += 1;
                if idle_polls >= 10 {
                    return Err(SylumoError::Platform("wayland roundtrip timed out".into()));
                }
            }
        }
    }

    pub fn flush(&mut self) -> Result<()> {
        self.stream
            .flush()
            .map_err(|e| SylumoError::Platform(format!("wayland flush: {e}")))
    }

    pub fn poll_socket(&mut self, timeout_ms: i32) -> Result<bool> {
        let fd = self.stream.as_raw_fd();
        let mut pfd = pollfd {
            fd,
            events: POLLIN,
            revents: 0,
        };
        // Safety: `pfd` and the socket fd are valid for the duration of this call.
        let n = unsafe { poll(&mut pfd as *mut pollfd, 1, timeout_ms) };
        if n < 0 {
            return Err(SylumoError::Platform("poll failed".into()));
        }
        Ok(n > 0 && pfd.revents & POLLIN != 0)
    }

    pub fn write_request(&mut self, id: u32, opcode: u16, args: &[u32]) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        for &a in args {
            write_u32(&mut body, a);
        }
        self.write_message(id, opcode, &body, &[])?;
        Ok(())
    }

    pub fn write_request_str(&mut self, id: u32, opcode: u16, s: &str) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        write_string(&mut body, s);
        self.write_message(id, opcode, &body, &[])?;
        Ok(())
    }

    pub fn write_request_u32(&mut self, id: u32, opcode: u16, arg: u32) -> Result<()> {
        self.write_request(id, opcode, &[arg])
    }

    pub fn write_attach(&mut self, surface: u32, buffer: u32, dx: i32, dy: i32) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        write_u32(&mut body, buffer); // 0 = detach.
        write_u32(&mut body, dx as u32);
        write_u32(&mut body, dy as u32);
        self.write_message(surface, 1, &body, &[])?;
        Ok(())
    }

    pub fn write_damage(&mut self, surface: u32, x: i32, y: i32, w: i32, h: i32) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        write_u32(&mut body, x as u32);
        write_u32(&mut body, y as u32);
        write_u32(&mut body, w as u32);
        write_u32(&mut body, h as u32);
        self.write_message(surface, 2, &body, &[])?;
        Ok(())
    }

    pub fn write_surface_commit(&mut self, surface: u32) -> Result<()> {
        self.write_message(surface, 6, &[], &[])?;
        Ok(())
    }

    pub fn write_shm_pool_buffer(&mut self, buffer: ShmPoolBuffer) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        write_u32(&mut body, buffer.buffer_id);
        write_u32(&mut body, buffer.offset as u32);
        write_u32(&mut body, buffer.width as u32);
        write_u32(&mut body, buffer.height as u32);
        write_u32(&mut body, buffer.stride as u32);
        write_u32(&mut body, buffer.format);
        self.write_message(buffer.pool, 0, &body, &[])?;
        Ok(())
    }

    pub fn write_shm_create_pool(
        &mut self,
        shm: u32,
        pool: u32,
        fd: RawFd,
        size: i32,
    ) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        // The fd is passed out of band (SCM_RIGHTS); the body holds only id + size.
        write_u32(&mut body, pool);
        write_u32(&mut body, size as u32);
        self.write_message(shm, 0, &body, &[fd])?;
        Ok(())
    }

    pub fn write_message(
        &mut self,
        id: u32,
        opcode: u16,
        body: &[u8],
        fds: &[RawFd],
    ) -> Result<()> {
        let mut args = body.to_vec();
        while !args.len().is_multiple_of(4) {
            args.push(0);
        }
        let total = 8 + args.len();
        let mut msg: Vec<u8> = Vec::with_capacity(total);
        // Header word 2: size in the high 16 bits, opcode in the low 16 (little-endian bytes: opcode first, then size).
        write_u32(&mut msg, id);
        write_u16(&mut msg, opcode);
        write_u16(&mut msg, total as u16);
        msg.extend_from_slice(&args);
        if let Some(&fd) = fds.first() {
            // The fd must travel in the same `sendmsg` as the message bytes.
            send_with_fd(self.stream.as_raw_fd(), &msg, fd)?;
            return Ok(());
        }
        self.stream
            .write_all(&msg)
            .map_err(|e| SylumoError::Platform(format!("wayland write: {e}")))?;
        Ok(())
    }

    /// Events deferred by [`Connection::roundtrip`], then whatever is in the socket.
    pub fn read_messages(&mut self) -> Result<Vec<WaylandEvent>> {
        let mut out: Vec<WaylandEvent> = self.deferred.drain(..).collect();
        out.extend(self.read_raw()?);
        Ok(out)
    }

    fn read_raw(&mut self) -> Result<Vec<WaylandEvent>> {
        let mut buf = [0u8; 8192];
        match recv_data(self.stream.as_raw_fd(), &mut buf, &mut self.pending_fds) {
            Ok(0) => {}
            Ok(n) => self.read_buf.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(SylumoError::Platform(format!("wayland read: {e}"))),
        }

        let mut out = Vec::new();
        while let Some(raw) = parse_one(&mut self.read_buf, &mut self.pending_fds)? {
            if let Some(ev) = self.demux(raw) {
                out.push(ev);
            }
        }
        Ok(out)
    }

    fn demux(&mut self, msg: Message) -> Option<WaylandEvent> {
        let kind = self.objects.get(&msg.id).copied();
        match kind {
            Some(ObjectKind::Callback) if msg.opcode == 0 => Some(WaylandEvent::SyncDone),
            Some(ObjectKind::Registry) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    let name = p.u32();
                    let iface = p.string().unwrap_or_default();
                    let version = p.u32();
                    if iface == "wl_output" {
                        self.output_globals.push((name, version));
                    }
                    self.globals.insert(iface.clone(), (name, version));
                    Some(WaylandEvent::Global {
                        name,
                        interface: iface,
                        version,
                    })
                }
                1 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::GlobalRemove { name: p.u32() })
                }
                _ => Some(WaylandEvent::Unknown),
            },
            Some(ObjectKind::XdgWmBase) if msg.opcode == 0 => {
                let mut p = ArgParser::new(&msg.body);
                Some(WaylandEvent::XdgWmBasePing { serial: p.u32() })
            }
            Some(ObjectKind::XdgSurface) if msg.opcode == 0 => {
                let mut p = ArgParser::new(&msg.body);
                Some(WaylandEvent::XdgSurfaceConfigure {
                    id: msg.id,
                    serial: p.u32(),
                })
            }
            Some(ObjectKind::XdgToplevel) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    let w = p.i32();
                    let h = p.i32();
                    let _states = p.array();
                    Some(WaylandEvent::XdgToplevelConfigure {
                        id: msg.id,
                        width: w,
                        height: h,
                    })
                }
                1 => Some(WaylandEvent::XdgToplevelClose { id: msg.id }),
                _ => Some(WaylandEvent::Unknown),
            },
            Some(ObjectKind::Pointer) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    self.last_serial = p.u32();
                    self.pointer_serial = self.last_serial;
                    let surface = p.u32();
                    let x = p.fixed();
                    let y = p.fixed();
                    Some(WaylandEvent::PointerEnter {
                        surface_id: surface,
                        x,
                        y,
                    })
                }
                1 => Some(WaylandEvent::PointerLeave),
                2 => {
                    let mut p = ArgParser::new(&msg.body);
                    let _time = p.u32();
                    let x = p.fixed();
                    let y = p.fixed();
                    Some(WaylandEvent::PointerMotion { x, y })
                }
                3 => {
                    let mut p = ArgParser::new(&msg.body);
                    self.last_serial = p.u32();
                    let _time = p.u32();
                    let button = p.u32();
                    let state = p.u32();
                    Some(WaylandEvent::PointerButton { button, state })
                }
                4 => {
                    let mut p = ArgParser::new(&msg.body);
                    let _time = p.u32();
                    let axis = p.u32();
                    let value = p.fixed();
                    Some(WaylandEvent::PointerAxis { axis, value })
                }
                _ => Some(WaylandEvent::Unknown),
            },
            Some(ObjectKind::Keyboard) => match msg.opcode {
                0 => {
                    // keymap(format, fd, size): we do our own evdev mapping.
                    if !self.pending_fds.is_empty() {
                        let fd = self.pending_fds.remove(0);
                        unsafe { close(fd) };
                    }
                    None
                }
                1 => {
                    let mut p = ArgParser::new(&msg.body);
                    self.last_serial = p.u32();
                    None
                }
                3 => {
                    let mut p = ArgParser::new(&msg.body);
                    self.last_serial = p.u32();
                    let _time = p.u32();
                    let key = p.u32();
                    let state = p.u32();
                    Some(WaylandEvent::KeyboardKey { key, state })
                }
                4 => {
                    let mut p = ArgParser::new(&msg.body);
                    let _serial = p.u32();
                    let depressed = p.u32();
                    self.keyboard_mods = depressed;
                    Some(WaylandEvent::KeyboardModifiers { depressed })
                }
                _ => None,
            },
            Some(ObjectKind::Surface) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::SurfaceEnter {
                        surface_id: msg.id,
                        output: p.u32(),
                    })
                }
                1 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::SurfaceLeave {
                        surface_id: msg.id,
                        output: p.u32(),
                    })
                }
                _ => None,
            },
            Some(ObjectKind::Output) if msg.opcode == 3 => {
                let mut p = ArgParser::new(&msg.body);
                let factor = p.i32().max(1);
                self.outputs.insert(msg.id, factor);
                Some(WaylandEvent::OutputScale { id: msg.id, factor })
            }
            Some(ObjectKind::DataDevice) => match msg.opcode {
                0 => {
                    // data_offer(new_id): offer object allocated by the server.
                    let mut p = ArgParser::new(&msg.body);
                    let id = p.u32();
                    self.objects.insert(id, ObjectKind::DataOffer);
                    self.offers.insert(id, Vec::new());
                    None
                }
                1 => {
                    // enter(serial, surface, x, y, offer | null).
                    let mut p = ArgParser::new(&msg.body);
                    let serial = p.u32();
                    let surface_id = p.u32();
                    let x = p.fixed();
                    let y = p.fixed();
                    let offer = p.u32();
                    Some(WaylandEvent::DndEnter {
                        surface_id,
                        x,
                        y,
                        offer,
                        serial,
                    })
                }
                2 => Some(WaylandEvent::DndLeave),
                3 => {
                    // motion(time, x, y).
                    let mut p = ArgParser::new(&msg.body);
                    let _time = p.u32();
                    let x = p.fixed();
                    let y = p.fixed();
                    Some(WaylandEvent::DndMotion { x, y })
                }
                4 => Some(WaylandEvent::DndDrop),
                5 => {
                    // selection(offer | null).
                    let mut p = ArgParser::new(&msg.body);
                    let id = p.u32();
                    let old = self.selection_offer.take();
                    self.selection_offer = if id == 0 { None } else { Some(id) };
                    if let Some(old) = old
                        && Some(old) != self.selection_offer
                    {
                        self.destroy_offer(old);
                    }
                    None
                }
                _ => None,
            },
            Some(ObjectKind::DataOffer) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    if let Some(m) = p.string() {
                        self.offers.entry(msg.id).or_default().push(m);
                    }
                    None
                }
                2 => {
                    // action(dnd_action): what the compositor chose for the drop.
                    let mut p = ArgParser::new(&msg.body);
                    self.offer_actions.insert(msg.id, p.u32());
                    None
                }
                _ => None, // source_actions
            },
            Some(ObjectKind::ToplevelDecoration) if msg.opcode == 0 => {
                let mut p = ArgParser::new(&msg.body);
                Some(WaylandEvent::DecorationConfigure {
                    id: msg.id,
                    mode: p.u32(),
                })
            }
            Some(ObjectKind::FractionalScale) if msg.opcode == 0 => {
                let mut p = ArgParser::new(&msg.body);
                Some(WaylandEvent::FractionalScale {
                    id: msg.id,
                    scale: p.u32(),
                })
            }
            Some(ObjectKind::TextInput) => match msg.opcode {
                0 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::TextInputEnter {
                        surface_id: p.u32(),
                    })
                }
                1 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::TextInputLeave {
                        surface_id: p.u32(),
                    })
                }
                2 => {
                    // preedit_string(text | null, cursor_begin, cursor_end).
                    let mut p = ArgParser::new(&msg.body);
                    let text = p.string().unwrap_or_default();
                    Some(WaylandEvent::TextInputPreedit { text })
                }
                3 => {
                    let mut p = ArgParser::new(&msg.body);
                    let text = p.string().unwrap_or_default();
                    Some(WaylandEvent::TextInputCommit { text })
                }
                4 => {
                    let mut p = ArgParser::new(&msg.body);
                    let before = p.u32();
                    let after = p.u32();
                    Some(WaylandEvent::TextInputDelete { before, after })
                }
                5 => {
                    let mut p = ArgParser::new(&msg.body);
                    Some(WaylandEvent::TextInputDone { serial: p.u32() })
                }
                _ => None,
            },
            Some(ObjectKind::DataSource) => match msg.opcode {
                1 => {
                    let mut p = ArgParser::new(&msg.body);
                    let mime = p.string().unwrap_or_default();
                    if self.pending_fds.is_empty() {
                        None
                    } else {
                        let fd = self.pending_fds.remove(0);
                        Some(WaylandEvent::DataSourceSend {
                            id: msg.id,
                            mime,
                            fd,
                        })
                    }
                }
                2 => Some(WaylandEvent::DataSourceCancelled { id: msg.id }),
                _ => None,
            },
            _ => None,
        }
    }

    /// `wl_data_offer.destroy` plus forget it.
    pub fn destroy_offer(&mut self, offer: u32) {
        let _ = self.write_message(offer, 2, &[], &[]);
        self.objects.remove(&offer);
        self.offers.remove(&offer);
        self.offer_actions.remove(&offer);
    }

    /// `wl_data_offer.accept(serial, mime | null)` (DnD).
    pub fn offer_accept(&mut self, offer: u32, serial: u32, mime: Option<&str>) -> Result<()> {
        let mut body = Vec::new();
        write_u32(&mut body, serial);
        match mime {
            Some(m) => write_string(&mut body, m),
            None => write_u32(&mut body, 0),
        }
        self.write_message(offer, 0, &body, &[])
    }

    /// `wl_data_offer.set_actions` (version 3).
    pub fn offer_set_actions(&mut self, offer: u32, actions: u32, preferred: u32) -> Result<()> {
        self.write_request(offer, 4, &[actions, preferred])
    }

    /// `wl_data_offer.finish` (version 3).
    pub fn offer_finish(&mut self, offer: u32) -> Result<()> {
        self.write_message(offer, 3, &[], &[])
    }

    /// `zxdg_decoration_manager_v1.get_toplevel_decoration`; returns the new id.
    pub fn decoration_get(&mut self, toplevel: u32) -> Result<u32> {
        let id = self.alloc_id(ObjectKind::ToplevelDecoration);
        self.write_request(self.decoration_manager_id, 1, &[id, toplevel])?;
        Ok(id)
    }

    /// `zxdg_toplevel_decoration_v1.set_mode`.
    pub fn decoration_set_mode(&mut self, decoration: u32, mode: u32) -> Result<()> {
        self.write_request(decoration, 1, &[mode])
    }

    /// `wp_fractional_scale_manager_v1.get_fractional_scale`; returns the new id.
    pub fn fractional_get(&mut self, surface: u32) -> Result<u32> {
        let id = self.alloc_id(ObjectKind::FractionalScale);
        self.write_request(self.fractional_manager_id, 1, &[id, surface])?;
        Ok(id)
    }

    /// `wp_viewporter.get_viewport`; returns the new id.
    pub fn viewport_get(&mut self, surface: u32) -> Result<u32> {
        let id = self.alloc_id(ObjectKind::Viewport);
        self.write_request(self.viewporter_id, 1, &[id, surface])?;
        Ok(id)
    }

    /// `wp_viewport.set_destination` (logical surface size).
    pub fn viewport_set_destination(&mut self, viewport: u32, w: i32, h: i32) -> Result<()> {
        self.write_request(viewport, 2, &[w as u32, h as u32])
    }

    /// Destroys a protocol object whose `destroy` request has opcode 0, and forgets it.
    pub fn destroy_object(&mut self, id: u32) {
        if id != 0 {
            let _ = self.write_message(id, 0, &[], &[]);
            self.objects.remove(&id);
        }
    }

    /// `zwp_text_input_v3.enable`.
    pub fn text_input_enable(&mut self) -> Result<()> {
        self.write_message(self.text_input_id, 1, &[], &[])
    }

    /// `zwp_text_input_v3.disable`.
    pub fn text_input_disable(&mut self) -> Result<()> {
        self.write_message(self.text_input_id, 2, &[], &[])
    }

    /// `zwp_text_input_v3.set_surrounding_text(text, cursor, anchor)`.
    pub fn text_input_set_surrounding(
        &mut self,
        text: &str,
        cursor: i32,
        anchor: i32,
    ) -> Result<()> {
        let mut body = Vec::new();
        write_string(&mut body, text);
        write_u32(&mut body, cursor as u32);
        write_u32(&mut body, anchor as u32);
        self.write_message(self.text_input_id, 3, &body, &[])
    }

    /// `zwp_text_input_v3.set_content_type(hint, purpose)`.
    pub fn text_input_set_content_type(&mut self, hint: u32, purpose: u32) -> Result<()> {
        self.write_request(self.text_input_id, 5, &[hint, purpose])
    }

    /// `zwp_text_input_v3.set_cursor_rectangle` (logical px, surface-local).
    pub fn text_input_set_cursor_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<()> {
        self.write_request(
            self.text_input_id,
            6,
            &[x as u32, y as u32, w as u32, h as u32],
        )
    }

    /// `zwp_text_input_v3.commit`.
    pub fn text_input_commit(&mut self) -> Result<()> {
        self.write_message(self.text_input_id, 7, &[], &[])
    }

    /// `wl_pointer.set_cursor(serial, surface, hotspot_x, hotspot_y)`.
    pub fn pointer_set_cursor(
        &mut self,
        serial: u32,
        surface: u32,
        hx: i32,
        hy: i32,
    ) -> Result<()> {
        self.write_request(self.pointer_id, 0, &[serial, surface, hx as u32, hy as u32])
    }

    /// `wl_data_device_manager.create_data_source`.
    pub fn create_data_source(&mut self) -> Result<u32> {
        let id = self.alloc_id(ObjectKind::DataSource);
        self.write_request(self.data_device_manager_id, 0, &[id])?;
        Ok(id)
    }

    /// `wl_data_source.offer(mime)`.
    pub fn data_source_offer(&mut self, source: u32, mime: &str) -> Result<()> {
        self.write_request_str(source, 0, mime)
    }

    /// `wl_data_source.destroy`.
    pub fn data_source_destroy(&mut self, source: u32) {
        let _ = self.write_message(source, 1, &[], &[]);
        self.objects.remove(&source);
    }

    /// `wl_data_device.set_selection(source, serial)`.
    pub fn set_selection(&mut self, source: u32) -> Result<()> {
        let serial = self.last_serial;
        self.write_request(self.data_device_id, 1, &[source, serial])
    }

    /// `wl_data_offer.receive(mime, fd)`: asks the owner to write data to `fd`.
    pub fn offer_receive(&mut self, offer: u32, mime: &str, fd: RawFd) -> Result<()> {
        let mut body = Vec::new();
        write_string(&mut body, mime);
        self.write_message(offer, 1, &body, &[fd])
    }

    pub fn xdg_pong(&mut self, serial: u32) -> Result<()> {
        self.write_request_u32(self.xdg_wm_base_id, 3, serial)
    }

    pub fn xdg_get_surface(&mut self, wm: u32, surface: u32, xdg_surface: u32) -> Result<()> {
        let mut body: Vec<u8> = Vec::new();
        write_u32(&mut body, xdg_surface);
        write_u32(&mut body, surface);
        self.write_message(wm, 2, &body, &[])?;
        Ok(())
    }

    pub fn xdg_get_toplevel(&mut self, xdg_surface: u32, toplevel: u32) -> Result<()> {
        self.write_request(xdg_surface, 1, &[toplevel])
    }

    pub fn xdg_ack_configure(&mut self, xdg_surface: u32, serial: u32) -> Result<()> {
        self.write_request_u32(xdg_surface, 4, serial)
    }

    pub fn compositor_create_surface(&mut self, surface: u32) -> Result<()> {
        self.write_request(self.compositor_id, 0, &[surface])
    }
}

struct ArgParser<'a> {
    data: &'a [u8],
    off: usize,
}

impl<'a> ArgParser<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, off: 0 }
    }

    fn u32(&mut self) -> u32 {
        if self.off + 4 > self.data.len() {
            return 0;
        }
        let v = u32::from_le_bytes([
            self.data[self.off],
            self.data[self.off + 1],
            self.data[self.off + 2],
            self.data[self.off + 3],
        ]);
        self.off += 4;
        v
    }

    fn i32(&mut self) -> i32 {
        self.u32() as i32
    }

    fn fixed(&mut self) -> f32 {
        (self.u32() as i32) as f32 / 256.0
    }

    fn string(&mut self) -> Option<String> {
        if self.off + 4 > self.data.len() {
            return None;
        }
        let len = self.u32() as usize;
        if len == 0 {
            return Some(String::new());
        }
        if self.off + len > self.data.len() {
            return None;
        }
        let slice = &self.data[self.off..self.off + len - 1];
        self.off += (len + 3) & !3;
        std::str::from_utf8(slice).ok().map(|s| s.to_string())
    }

    fn array(&mut self) -> Vec<u8> {
        if self.off + 4 > self.data.len() {
            return Vec::new();
        }
        let len = self.u32() as usize;
        if self.off + len > self.data.len() {
            return Vec::new();
        }
        let out = self.data[self.off..self.off + len].to_vec();
        self.off += (len + 3) & !3;
        out
    }
}

fn socket_path() -> Result<PathBuf> {
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| {
        SylumoError::Platform("XDG_RUNTIME_DIR unset (required for Wayland)".into())
    })?;
    Ok(PathBuf::from(runtime).join(display))
}

fn write_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len() + 1;
    write_u32(buf, len as u32);
    buf.extend_from_slice(bytes);
    buf.push(0);
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn parse_one(buf: &mut Vec<u8>, pending_fds: &mut Vec<RawFd>) -> Result<Option<Message>> {
    if buf.len() < 8 {
        return Ok(None);
    }
    let total = u16::from_le_bytes([buf[6], buf[7]]) as usize;
    if total < 8 {
        return Err(SylumoError::Platform("invalid wayland message size".into()));
    }
    if buf.len() < total {
        return Ok(None);
    }
    let chunk: Vec<u8> = buf.drain(..total).collect();
    let id = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    let opcode = u16::from_le_bytes([chunk[4], chunk[5]]);
    let body = chunk[8..].to_vec();
    // File descriptors arrive out of band; `demux` extracts them for the few events that carry one (keymap, data_source.send).
    let _ = pending_fds;
    let fds = Vec::new();
    Ok(Some(Message {
        id,
        opcode,
        body,
        fds,
    }))
}

fn recv_data(
    socket: RawFd,
    buf: &mut [u8],
    pending_fds: &mut Vec<RawFd>,
) -> std::io::Result<usize> {
    #[repr(C)]
    struct iovec {
        iov_base: *mut c_void,
        iov_len: usize,
    }
    #[repr(C)]
    struct msghdr {
        msg_name: *mut c_void,
        msg_namelen: u32,
        msg_iov: *mut iovec,
        msg_iovlen: usize,
        msg_control: *mut c_void,
        msg_controllen: usize,
        msg_flags: c_int,
    }
    #[repr(C)]
    struct cmsghdr {
        cmsg_len: usize,
        cmsg_level: c_int,
        cmsg_type: c_int,
    }
    unsafe extern "C" {
        fn recvmsg(sockfd: c_int, msg: *mut msghdr, flags: c_int) -> isize;
    }
    const SOL_SOCKET: c_int = 1;
    const SCM_RIGHTS: c_int = 1;
    let mut iov = iovec {
        iov_base: buf.as_mut_ptr() as *mut c_void,
        iov_len: buf.len(),
    };
    // 8-byte-aligned control buffer with room for many fds (CMSG_SPACE(64)).
    let mut cmsg_buf = [0u64; 12];
    let cmsg_bytes = mem::size_of_val(&cmsg_buf);
    let mut mh = msghdr {
        msg_name: std::ptr::null_mut(),
        msg_namelen: 0,
        msg_iov: &mut iov,
        msg_iovlen: 1,
        msg_control: cmsg_buf.as_mut_ptr() as *mut c_void,
        msg_controllen: cmsg_bytes,
        msg_flags: 0,
    };
    // Safety: valid socket, buffers, and iovec for one `recvmsg` call.
    // MSG_DONTWAIT: never block the UI loop; MSG_CMSG_CLOEXEC: do not leak fds.
    let n = unsafe { recvmsg(socket, &mut mh, 0x40 | 0x4000_0000) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    if n == 0 {
        return Ok(0);
    }
    // Safety: the control buffer was filled by `recvmsg`; walk only the `msg_controllen` bytes it reports, stepping with CMSG_ALIGN.
    unsafe {
        let base = cmsg_buf.as_ptr() as *const u8;
        let hdr = mem::size_of::<cmsghdr>();
        let mut off = 0usize;
        while off + hdr <= mh.msg_controllen {
            let cmsg = base.add(off) as *const cmsghdr;
            let len = (*cmsg).cmsg_len;
            if len < hdr || off + len > mh.msg_controllen {
                break;
            }
            if (*cmsg).cmsg_level == SOL_SOCKET && (*cmsg).cmsg_type == SCM_RIGHTS {
                let count = (len - hdr) / mem::size_of::<c_int>();
                for i in 0..count {
                    let p = base.add(off + hdr + i * mem::size_of::<c_int>()) as *const c_int;
                    pending_fds.push(p.read_unaligned() as RawFd);
                }
            }
            off += (len + 7) & !7;
        }
    }
    Ok(n as usize)
}

/// Sends `data` with `fd` attached as `SCM_RIGHTS` ancillary data in one `sendmsg` (the fd is delivered with the first byte of `data`).
pub(crate) fn send_with_fd(socket: RawFd, data: &[u8], fd: RawFd) -> Result<()> {
    #[repr(C)]
    struct iovec {
        iov_base: *mut c_void,
        iov_len: usize,
    }
    #[repr(C)]
    struct msghdr {
        msg_name: *mut c_void,
        msg_namelen: u32,
        msg_iov: *mut iovec,
        msg_iovlen: usize,
        msg_control: *mut c_void,
        msg_controllen: usize,
        msg_flags: c_int,
    }
    #[repr(C)]
    struct cmsghdr {
        cmsg_len: usize,
        cmsg_level: c_int,
        cmsg_type: c_int,
    }
    unsafe extern "C" {
        fn sendmsg(sockfd: c_int, msg: *const msghdr, flags: c_int) -> isize;
    }
    const SOL_SOCKET: c_int = 1;
    const SCM_RIGHTS: c_int = 1;
    let mut iov = iovec {
        iov_base: data.as_ptr() as *mut c_void,
        iov_len: data.len(),
    };
    let fd_raw = fd as c_int;
    // CMSG_SPACE for one int, aligned to usize.
    let hdr_len = mem::size_of::<cmsghdr>();
    let cmsg_len = hdr_len + mem::size_of::<c_int>();
    let space = (cmsg_len + mem::size_of::<usize>() - 1) & !(mem::size_of::<usize>() - 1);
    let mut cmsg_buf = vec![0u8; space];
    let hdr = cmsghdr {
        cmsg_len,
        cmsg_level: SOL_SOCKET,
        cmsg_type: SCM_RIGHTS,
    };
    // Safety: copy the header as plain-old-data into the control buffer.
    cmsg_buf[..hdr_len].copy_from_slice(unsafe {
        std::slice::from_raw_parts(&hdr as *const cmsghdr as *const u8, hdr_len)
    });
    cmsg_buf[hdr_len..hdr_len + 4].copy_from_slice(&fd_raw.to_ne_bytes());
    let mh = msghdr {
        msg_name: std::ptr::null_mut(),
        msg_namelen: 0,
        msg_iov: &mut iov,
        msg_iovlen: 1,
        msg_control: cmsg_buf.as_mut_ptr() as *mut c_void,
        msg_controllen: cmsg_buf.len(),
        msg_flags: 0,
    };
    // Safety: the socket and fd are valid; buffers outlive the call.
    let ret = unsafe { sendmsg(socket, &mh as *const msghdr, 0) };
    if ret < 0 || ret as usize != data.len() {
        return Err(SylumoError::Platform("sendmsg SCM_RIGHTS failed".into()));
    }
    Ok(())
}

/// Creates a close-on-exec pipe: `(read_fd, write_fd)`.
pub fn make_pipe() -> Result<(RawFd, RawFd)> {
    unsafe extern "C" {
        fn pipe2(fds: *mut c_int, flags: c_int) -> c_int;
    }
    let mut fds = [0 as c_int; 2];
    // Safety: `fds` has room for two ints; O_CLOEXEC = 0o2000000.
    if unsafe { pipe2(fds.as_mut_ptr(), 0o2000000) } != 0 {
        return Err(SylumoError::Platform("pipe2 failed".into()));
    }
    Ok((fds[0], fds[1]))
}

pub fn close_fd(fd: RawFd) {
    // Safety: the caller owns `fd`.
    unsafe {
        close(fd);
    }
}

/// Reads everything from `fd` until EOF or `timeout` (then `None`).
/// Takes ownership of (closes) `fd`. Caps the data at 16 MiB.
pub fn read_fd_to_end(fd: RawFd, timeout: std::time::Duration) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::io::FromRawFd;
    // Safety: we own `fd`; File closes it on drop.
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    let deadline = std::time::Instant::now() + timeout;
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return None;
        }
        let mut pfd = pollfd {
            fd,
            events: POLLIN,
            revents: 0,
        };
        // Safety: valid pollfd for the duration of the call.
        let n = unsafe { poll(&mut pfd, 1, left.as_millis().min(i32::MAX as u128) as c_int) };
        if n < 0 {
            return None;
        }
        if n == 0 {
            continue; // Re-check the deadline.
        }
        match file.read(&mut buf) {
            Ok(0) => return Some(out),
            Ok(k) => {
                out.extend_from_slice(&buf[..k]);
                if out.len() > 16 << 20 {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Anonymous SHM storage for wl_shm buffers.
pub struct ShmMapping {
    pub fd: RawFd,
    pub ptr: *mut u8,
    pub len: usize,
}

/// Arguments for `wl_shm_pool.create_buffer`.
pub struct ShmPoolBuffer {
    pub pool: u32,
    pub buffer_id: u32,
    pub offset: i32,
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub format: u32,
}

impl ShmMapping {
    pub fn create(len: usize) -> Result<Self> {
        let name = CString::new("sylumo-shm").unwrap();
        // Safety: memfd_create with MFD_CLOEXEC=1; the name is a valid C string.
        let fd = unsafe { memfd_create(name.as_ptr(), 1) };
        if fd < 0 {
            return Err(SylumoError::Platform("memfd_create failed".into()));
        }
        // Safety: fd is open, and `len` is the intended mapping size.
        if unsafe { ftruncate(fd, len as i64) } != 0 {
            unsafe {
                close(fd);
            }
            return Err(SylumoError::Platform("ftruncate memfd failed".into()));
        }
        // Safety: PROT_READ|PROT_WRITE MAP_SHARED on a memfd of size `len`.
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                0,
            )
        };
        if ptr == MAP_FAILED {
            unsafe {
                close(fd);
            }
            return Err(SylumoError::Platform("mmap shm failed".into()));
        }
        Ok(Self {
            fd,
            ptr: ptr as *mut u8,
            len,
        })
    }

    pub fn as_slice_mut(&mut self) -> &mut [u8] {
        // Safety: `ptr` maps `len` bytes from create().
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for ShmMapping {
    fn drop(&mut self) {
        // Safety: munmap/close match create().
        unsafe {
            munmap(self.ptr as *mut c_void, self.len);
            close(self.fd);
        }
    }
}
#[cfg(test)]
mod tests {
    //! Protocol tests against an in-process fake compositor on a socketpair.

    use super::*;
    use std::sync::mpsc;
    use sylumo_platform::{Platform, WindowHandle};

    fn msg(id: u32, opcode: u16, body: &[u8]) -> Vec<u8> {
        let mut m = Vec::new();
        write_u32(&mut m, id);
        write_u16(&mut m, opcode);
        write_u16(&mut m, (8 + body.len()) as u16);
        m.extend_from_slice(body);
        m
    }

    fn u32s(vals: &[u32]) -> Vec<u8> {
        vals.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn string_arg(s: &str) -> Vec<u8> {
        let mut b = Vec::new();
        write_string(&mut b, s);
        b
    }

    /// Next request from the client (blocks up to ~3 s).
    fn next_request(
        stream: &UnixStream,
        buf: &mut Vec<u8>,
        fds: &mut Vec<RawFd>,
    ) -> Option<(u32, u16, Vec<u8>)> {
        for _ in 0..30 {
            if let Some(m) = parse_one(buf, fds).ok().flatten() {
                return Some((m.id, m.opcode, m.body));
            }
            let mut pfd = pollfd {
                fd: stream.as_raw_fd(),
                events: POLLIN,
                revents: 0,
            };
            let n = unsafe { poll(&mut pfd, 1, 100) };
            if n > 0 {
                let mut tmp = [0u8; 4096];
                match recv_data(stream.as_raw_fd(), &mut tmp, fds) {
                    Ok(0) => return None,
                    Ok(k) => buf.extend_from_slice(&tmp[..k]),
                    Err(_) => {}
                }
            }
        }
        None
    }

    const OFFER_ID: u32 = 0xff00_0001;

    /// Fake compositor: registry globals, one scale-2 output, a clipboard selection (`"from wayland ✓"`), and support for client-owned selections.
    fn spawn_server(stream: UnixStream, tx: mpsc::Sender<String>, events_tx: mpsc::Sender<String>) {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let mut fds = Vec::new();
            let mut bound: HashMap<u32, String> = HashMap::new();
            let mut registry = 0u32;
            let mut seat = 0u32;
            let mut dev = 0u32;
            let mut sources: Vec<u32> = Vec::new();
            let mut w = &stream;
            while let Some((id, op, body)) = next_request(&stream, &mut buf, &mut fds) {
                let mut p = ArgParser::new(&body);
                match (id, op) {
                    (WL_DISPLAY_ID, 1) => {
                        registry = p.u32();
                        for (i, (iface, ver)) in [
                            ("wl_compositor", 4u32),
                            ("wl_shm", 1),
                            ("xdg_wm_base", 4),
                            ("wl_seat", 7),
                            ("wl_output", 3),
                            ("wl_data_device_manager", 3),
                        ]
                        .iter()
                        .enumerate()
                        {
                            let mut b = u32s(&[i as u32 + 1]);
                            write_string(&mut b, iface);
                            b.extend(u32s(&[*ver]));
                            w.write_all(&msg(registry, 0, &b)).unwrap();
                        }
                    }
                    (WL_DISPLAY_ID, 0) => {
                        let cb = p.u32();
                        w.write_all(&msg(cb, 0, &u32s(&[0]))).unwrap();
                    }
                    (r, 0) if r == registry => {
                        let _name = p.u32();
                        let iface = p.string().unwrap();
                        let _ver = p.u32();
                        let new_id = p.u32();
                        if iface == "wl_seat" {
                            seat = new_id;
                        }
                        if iface == "wl_output" {
                            w.write_all(&msg(new_id, 3, &u32s(&[2]))).unwrap(); // Scale 2.
                        }
                        bound.insert(new_id, iface);
                    }
                    (m, 1)
                        if bound.get(&m).map(String::as_str) == Some("wl_data_device_manager") =>
                    {
                        dev = p.u32();
                        assert_eq!(p.u32(), seat, "get_data_device(seat)");
                        w.write_all(&msg(dev, 0, &u32s(&[OFFER_ID]))).unwrap();
                        w.write_all(&msg(OFFER_ID, 0, &string_arg("text/uri-list")))
                            .unwrap();
                        w.write_all(&msg(OFFER_ID, 0, &string_arg("text/plain;charset=utf-8")))
                            .unwrap();
                        w.write_all(&msg(dev, 5, &u32s(&[OFFER_ID]))).unwrap();
                    }
                    (m, 0)
                        if bound.get(&m).map(String::as_str) == Some("wl_data_device_manager") =>
                    {
                        sources.push(p.u32()); // create_data_source
                    }
                    (OFFER_ID, 1) => {
                        let mime = p.string().unwrap();
                        let fd = fds.remove(0);
                        use std::os::unix::io::FromRawFd;
                        let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
                        f.write_all(format!("from wayland ✓ ({mime})").as_bytes())
                            .unwrap();
                    }
                    (d, 1) if d == dev && dev != 0 => {
                        let src = p.u32();
                        let serial = p.u32();
                        assert!(sources.contains(&src));
                        events_tx
                            .send(format!("set_selection serial={serial}"))
                            .unwrap();
                        let (rd, wr) = make_pipe().unwrap();
                        send_with_fd(
                            stream.as_raw_fd(),
                            &msg(src, 1, &string_arg("text/plain;charset=utf-8")),
                            wr,
                        )
                        .unwrap();
                        close_fd(wr);
                        let got = read_fd_to_end(rd, std::time::Duration::from_secs(3));
                        let _ =
                            tx.send(String::from_utf8_lossy(&got.unwrap_or_default()).into_owned());
                    }
                    _ => {}
                }
            }
        });
    }

    #[test]
    fn header_layout_is_opcode_then_size() {
        let m = msg(7, 3, &[1, 0, 0, 0]);
        assert_eq!(
            &m[4..6],
            &3u16.to_le_bytes(),
            "opcode in low half of word 2"
        );
        assert_eq!(
            &m[6..8],
            &12u16.to_le_bytes(),
            "size in high half of word 2"
        );
        let mut buf = m;
        let parsed = parse_one(&mut buf, &mut Vec::new()).unwrap().unwrap();
        assert_eq!((parsed.id, parsed.opcode, parsed.body.len()), (7, 3, 4));
    }

    #[test]
    fn scale_and_clipboard_against_fake_compositor() {
        let (client, server) = UnixStream::pair().unwrap();
        let (tx, rx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        spawn_server(server, tx, etx);
        let conn = Connection::from_stream(client).expect("setup against fake compositor");

        assert_eq!(conn.outputs.values().copied().collect::<Vec<_>>(), vec![2]);
        assert_eq!(conn.selection_offer, Some(OFFER_ID));
        assert_eq!(
            conn.offers[&OFFER_ID],
            ["text/uri-list", "text/plain;charset=utf-8"]
        );

        let mut p = super::super::WaylandPlatform::from_connection(conn);
        assert_eq!(p.scale(WindowHandle(999)).dpi, 2.0);

        let pasted = p.clipboard_get().expect("clipboard text");
        assert_eq!(pasted, "from wayland ✓ (text/plain;charset=utf-8)");

        p.clipboard_set("hello out ✓");
        assert_eq!(p.clipboard_get().as_deref(), Some("hello out ✓"));
        let mut served = None;
        for _ in 0..200 {
            p.poll_events();
            if let Ok(v) = rx.try_recv() {
                served = Some(v);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(served.as_deref(), Some("hello out ✓"));
        assert!(erx.try_recv().unwrap().starts_with("set_selection serial="));
    }

    // ------------------------------------------------------------------
    // Scriptable fake compositor for optional protocols.
    // ------------------------------------------------------------------

    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use sylumo_core::style::Cursor;
    use sylumo_core::window::WindowOptions;
    use sylumo_draw::gfx::Framebuffer;
    use sylumo_ui::event::Event;

    /// Request sent by the client, with the interface of its target object.
    #[derive(Clone, Debug)]
    struct Req {
        iface: String,
        op: u16,
        body: Vec<u8>,
    }

    impl Req {
        fn arg(&self, i: usize) -> u32 {
            u32::from_le_bytes(self.body[i * 4..i * 4 + 4].try_into().unwrap())
        }
    }

    struct Fake {
        log: Arc<Mutex<Vec<Req>>>,
        inject: mpsc::Sender<Vec<u8>>,
        /// MIME -> data served for `wl_data_offer.receive`.
        payload: Arc<Mutex<HashMap<String, String>>>,
    }

    impl Fake {
        fn send(&self, bytes: Vec<u8>) {
            self.inject.send(bytes).unwrap();
        }

        /// The `n`th (0-based) request matching `iface`/`op`, waiting up to 3 s.
        fn wait_req(&self, iface: &str, op: u16, n: usize) -> Req {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let hit = self
                    .log
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|r| r.iface == iface && r.op == op)
                    .nth(n)
                    .cloned();
                if let Some(r) = hit {
                    return r;
                }
                assert!(
                    Instant::now() < deadline,
                    "no {iface}#{op} request #{n} seen"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn count(&self, iface: &str, op: u16) -> usize {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.iface == iface && r.op == op)
                .count()
        }
    }

    fn child_of(parent: &str, op: u16) -> Option<&'static str> {
        Some(match (parent, op) {
            ("wl_compositor", 0) => "wl_surface",
            ("xdg_wm_base", 2) => "xdg_surface",
            ("xdg_surface", 1) => "xdg_toplevel",
            ("zxdg_decoration_manager_v1", 1) => "zxdg_toplevel_decoration_v1",
            ("wl_seat", 0) => "wl_pointer",
            ("wl_seat", 1) => "wl_keyboard",
            ("zwp_text_input_manager_v3", 1) => "zwp_text_input_v3",
            ("wp_fractional_scale_manager_v1", 1) => "wp_fractional_scale_v1",
            ("wp_viewporter", 1) => "wp_viewport",
            ("wl_shm", 0) => "wl_shm_pool",
            ("wl_shm_pool", 0) => "wl_buffer",
            ("wl_data_device_manager", 0) => "wl_data_source",
            ("wl_data_device_manager", 1) => "wl_data_device",
            _ => return None,
        })
    }

    const BASE_GLOBALS: [(&str, u32); 5] = [
        ("wl_compositor", 4),
        ("wl_shm", 1),
        ("xdg_wm_base", 4),
        ("wl_seat", 7),
        ("wl_output", 3),
    ];

    /// Starts a fake compositor advertising `BASE_GLOBALS` + `extra`, with every output at scale `scale`.
    /// Each new toplevel is answered with configure at `configure` (0*0 = "client decides") and its `xdg_surface.configure`.
    fn spawn_fake(
        stream: UnixStream,
        extra: &[(&'static str, u32)],
        scale: u32,
        configure: (i32, i32),
    ) -> Fake {
        let log = Arc::new(Mutex::new(Vec::new()));
        let payload: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let globals: Vec<(&'static str, u32)> =
            BASE_GLOBALS.iter().chain(extra.iter()).copied().collect();
        let (log2, payload2) = (log.clone(), payload.clone());
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let mut fds: Vec<RawFd> = Vec::new();
            let mut ifaces: HashMap<u32, String> = HashMap::new();
            let mut registry;
            let mut serial = 100u32;
            let mut w = &stream;
            loop {
                while let Ok(bytes) = rx.try_recv() {
                    if w.write_all(&bytes).is_err() {
                        return;
                    }
                }
                let mut pfd = pollfd {
                    fd: stream.as_raw_fd(),
                    events: POLLIN,
                    revents: 0,
                };
                if unsafe { poll(&mut pfd, 1, 10) } > 0 {
                    let mut tmp = [0u8; 4096];
                    match recv_data(stream.as_raw_fd(), &mut tmp, &mut fds) {
                        Ok(0) => return,
                        Ok(k) => buf.extend_from_slice(&tmp[..k]),
                        Err(_) => {}
                    }
                }
                while let Some(m) = parse_one(&mut buf, &mut Vec::new()).ok().flatten() {
                    let iface = if m.id == WL_DISPLAY_ID {
                        "wl_display".to_owned()
                    } else if m.id >= 0xff00_0000 {
                        "wl_data_offer".to_owned()
                    } else {
                        ifaces.get(&m.id).cloned().unwrap_or_default()
                    };
                    let mut p = ArgParser::new(&m.body);
                    match (iface.as_str(), m.opcode) {
                        ("wl_display", 1) => {
                            registry = p.u32();
                            ifaces.insert(registry, "wl_registry".into());
                            for (i, (name, ver)) in globals.iter().enumerate() {
                                let mut b = u32s(&[i as u32 + 1]);
                                write_string(&mut b, name);
                                b.extend(u32s(&[*ver]));
                                w.write_all(&msg(registry, 0, &b)).unwrap();
                            }
                        }
                        ("wl_display", 0) => {
                            let cb = p.u32();
                            w.write_all(&msg(cb, 0, &u32s(&[0]))).unwrap();
                        }
                        ("wl_registry", 0) => {
                            let _name = p.u32();
                            let name = p.string().unwrap();
                            let _ver = p.u32();
                            let new_id = p.u32();
                            if name == "wl_output" {
                                w.write_all(&msg(new_id, 3, &u32s(&[scale]))).unwrap();
                            }
                            ifaces.insert(new_id, name);
                        }
                        _ => {}
                    }
                    if let Some(child) = child_of(&iface, m.opcode) {
                        let new_id = u32::from_le_bytes(m.body[..4].try_into().unwrap());
                        ifaces.insert(new_id, child.to_owned());
                        if child == "xdg_toplevel" {
                            let mut b = u32s(&[configure.0 as u32, configure.1 as u32]);
                            b.extend(u32s(&[0])); // Empty states array.
                            w.write_all(&msg(new_id, 0, &b)).unwrap();
                            serial += 1;
                            w.write_all(&msg(m.id, 0, &u32s(&[serial]))).unwrap();
                        }
                    }
                    if iface == "wl_data_offer" && m.opcode == 1 {
                        let mime = p.string().unwrap();
                        let fd = fds.remove(0);
                        let data = payload2.lock().unwrap().get(&mime).cloned();
                        use std::os::unix::io::FromRawFd;
                        let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
                        if let Some(d) = data {
                            let _ = f.write_all(d.as_bytes());
                        }
                    } else if iface == "wl_shm" && m.opcode == 0 && !fds.is_empty() {
                        close_fd(fds.remove(0));
                    }
                    log2.lock().unwrap().push(Req {
                        iface,
                        op: m.opcode,
                        body: m.body,
                    });
                }
            }
        });
        Fake {
            log,
            inject: tx,
            payload,
        }
    }

    fn setup(extra: &[(&'static str, u32)], scale: u32) -> (super::super::WaylandPlatform, Fake) {
        setup_cfg(extra, scale, (0, 0))
    }

    fn setup_cfg(
        extra: &[(&'static str, u32)],
        scale: u32,
        configure: (i32, i32),
    ) -> (super::super::WaylandPlatform, Fake) {
        let (client, server) = UnixStream::pair().unwrap();
        let fake = spawn_fake(server, extra, scale, configure);
        let conn = Connection::from_stream(client).expect("setup");
        (super::super::WaylandPlatform::from_connection(conn), fake)
    }

    /// Pumps the platform until `want` accepts the events collected so far.
    fn pump(p: &mut super::super::WaylandPlatform, want: impl Fn(&[Event]) -> bool) -> Vec<Event> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut all = Vec::new();
        while Instant::now() < deadline {
            all.extend(p.wait_events(Some(20)));
            if want(&all) {
                return all;
            }
        }
        panic!("expected events never arrived; got {all:?}");
    }

    /// Pumps until `done()` is true (without waiting for events).
    fn pump_until(
        p: &mut super::super::WaylandPlatform,
        done: impl Fn(&super::super::WaylandPlatform) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            p.poll_events();
            if done(p) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("condition never became true");
    }

    fn fixed(v: f32) -> u32 {
        (v * 256.0) as i32 as u32
    }

    fn new_window(
        p: &mut super::super::WaylandPlatform,
        f: &Fake,
        opts: &WindowOptions,
    ) -> (WindowHandle, u32) {
        let h = p.create_window(opts).unwrap();
        let surface = f.wait_req("wl_compositor", 0, 0).arg(0);
        (h, surface)
    }

    #[test]
    fn uri_list_and_percent_decoding() {
        use super::super::{parse_uri_list, percent_decode};
        assert_eq!(percent_decode("/a%20b/%E2%9C%93%zz%"), "/a b/✓%zz%");
        let (paths, other) = parse_uri_list(
            "# comment\r\nfile:///tmp/a%20b.txt\r\n\r\nfile://localhost/x/y\r\nhttps://example.org/z\r\n",
        );
        assert_eq!(paths, ["/tmp/a b.txt", "/x/y"]);
        assert_eq!(other, ["https://example.org/z"]);
    }

    #[test]
    fn roundtrip_keeps_configure_and_it_gets_acked() {
        let (mut p, f) = setup_cfg(&[], 1, (300, 200));
        let (h, _) = new_window(&mut p, &f, &WindowOptions::default());
        let evs = pump(&mut p, |e| {
            e.iter().any(|e| matches!(e, Event::WindowResize { .. }))
        });
        assert!(evs.contains(&Event::WindowResize {
            size: sylumo_core::geometry::Size::new(300.0, 200.0)
        }));
        assert_eq!(
            f.wait_req("xdg_surface", 4, 0).arg(0),
            101,
            "ack_configure(serial)"
        );
        assert_eq!(p.size(h).width, 300.0);
    }

    #[test]
    fn decoration_prefers_server_side_and_reports_compositor_answer() {
        let (mut p, f) = setup(&[("zxdg_decoration_manager_v1", 1)], 1);
        assert!(p.has_decoration_protocol());
        let (h, _) = new_window(&mut p, &f, &WindowOptions::default());
        let deco = f.wait_req("zxdg_decoration_manager_v1", 1, 0).arg(0);
        assert_eq!(
            f.wait_req("zxdg_toplevel_decoration_v1", 1, 0).arg(0),
            2,
            "set_mode(server_side)"
        );
        assert_eq!(p.decoration_mode(h), None, "no answer yet");

        f.send(msg(deco, 0, &u32s(&[1]))); // configure(client_side), e.g. GNOME.
        pump_until(&mut p, |p| {
            p.decoration_mode(h) == Some(super::super::DecorationMode::ClientSide)
        });
        f.send(msg(deco, 0, &u32s(&[2])));
        pump_until(&mut p, |p| {
            p.decoration_mode(h) == Some(super::super::DecorationMode::ServerSide)
        });

        let opts = WindowOptions {
            decorated: false,
            ..WindowOptions::default()
        };
        p.create_window(&opts).unwrap();
        assert_eq!(f.wait_req("zxdg_toplevel_decoration_v1", 1, 1).arg(0), 1);
    }

    #[test]
    fn decoration_absent_is_client_drawn() {
        let (mut p, f) = setup(&[], 1);
        assert!(!p.has_decoration_protocol());
        let (h, _) = new_window(&mut p, &f, &WindowOptions::default());
        assert_eq!(p.decoration_mode(h), None);
        assert_eq!(f.count("zxdg_decoration_manager_v1", 1), 0);
    }

    #[test]
    fn text_input_v3_preedit_commit_and_position() {
        let (mut p, f) = setup(&[("zwp_text_input_manager_v3", 1)], 1);
        let ti = f.wait_req("zwp_text_input_manager_v3", 1, 0).arg(0);
        assert_ne!(
            f.wait_req("zwp_text_input_manager_v3", 1, 0).arg(1),
            0,
            "get_text_input(seat)"
        );
        let (h, surface) = new_window(&mut p, &f, &WindowOptions::default());

        p.set_ime_position(h, sylumo_core::geometry::Point::new(5.0, 6.0));
        f.send(msg(ti, 0, &u32s(&[surface]))); // enter
        pump_until(&mut p, |_| f.count("zwp_text_input_v3", 7) > 0);
        let rect = f.wait_req("zwp_text_input_v3", 6, 0);
        assert_eq!(
            [rect.arg(0), rect.arg(1), rect.arg(2), rect.arg(3)],
            [5, 6, 1, 1]
        );
        f.wait_req("zwp_text_input_v3", 1, 0); // enable
        f.wait_req("zwp_text_input_v3", 7, 0); // commit

        p.set_ime_position(h, sylumo_core::geometry::Point::new(10.0, 20.0));
        let rect = f.wait_req("zwp_text_input_v3", 6, 1);
        assert_eq!([rect.arg(0), rect.arg(1)], [10, 20]);
        f.wait_req("zwp_text_input_v3", 7, 1);

        let mut b = string_arg("ni");
        b.extend(u32s(&[0, 2]));
        f.send(msg(ti, 2, &b));
        f.send(msg(ti, 5, &u32s(&[1])));
        let evs = pump(&mut p, |e| {
            e.iter().any(|e| matches!(e, Event::ImePreedit { .. }))
        });
        assert_eq!(evs, [Event::ImePreedit { text: "ni".into() }]);

        f.send(msg(ti, 3, &string_arg("你")));
        f.send(msg(ti, 5, &u32s(&[2])));
        let evs = pump(&mut p, |e| {
            e.iter().any(|e| matches!(e, Event::ImeCommit { .. }))
        });
        assert_eq!(
            evs,
            [
                Event::ImePreedit {
                    text: String::new()
                },
                Event::ImeCommit { text: "你".into() }
            ]
        );

        let mut b = string_arg("x");
        b.extend(u32s(&[0, 1]));
        f.send(msg(ti, 2, &b));
        f.send(msg(ti, 5, &u32s(&[3])));
        pump(&mut p, |e| {
            e.contains(&Event::ImePreedit { text: "x".into() })
        });
        f.send(msg(ti, 1, &u32s(&[surface]))); // leave
        let evs = pump(&mut p, |e| !e.is_empty());
        assert_eq!(
            evs,
            [Event::ImePreedit {
                text: String::new()
            }]
        );
        f.wait_req("zwp_text_input_v3", 2, 0); // disable
    }

    const DEV_OFFER: u32 = 0xff00_0001;
    const DEV_OFFER2: u32 = 0xff00_0002;

    #[test]
    fn dnd_files_enter_over_drop_and_text_leave() {
        let (mut p, f) = setup(&[("wl_data_device_manager", 3)], 1);
        f.payload.lock().unwrap().insert(
            "text/uri-list".into(),
            "# c\r\nfile:///tmp/a%20b.txt\r\nfile://localhost/home/x/%E2%9C%93.png\r\n".into(),
        );
        f.payload
            .lock()
            .unwrap()
            .insert("text/plain;charset=utf-8".into(), "hello text".into());
        let (_h, surface) = new_window(&mut p, &f, &WindowOptions::default());
        let dev = f.wait_req("wl_data_device_manager", 1, 0).arg(0);

        f.send(msg(dev, 0, &u32s(&[DEV_OFFER])));
        f.send(msg(DEV_OFFER, 0, &string_arg("text/plain")));
        f.send(msg(DEV_OFFER, 0, &string_arg("text/uri-list")));
        f.send(msg(
            dev,
            1,
            &u32s(&[5, surface, fixed(10.5), fixed(20.0), DEV_OFFER]),
        ));
        let evs = pump(&mut p, |e| !e.is_empty());
        let paths = vec!["/tmp/a b.txt".to_string(), "/home/x/✓.png".to_string()];
        assert_eq!(
            evs,
            [Event::DragEnter {
                pos: sylumo_core::geometry::Point::new(10.5, 20.0),
                paths: paths.clone(),
                text: String::new()
            }]
        );
        let accept = f.wait_req("wl_data_offer", 0, 0);
        assert_eq!(accept.arg(0), 5, "accept(serial)");
        assert!(
            accept.body.windows(13).any(|w| w == b"text/uri-list"),
            "accepts the uri list"
        );
        let acts = f.wait_req("wl_data_offer", 4, 0);
        assert_eq!(
            (acts.arg(0), acts.arg(1)),
            (1, 1),
            "set_actions(copy, copy)"
        );

        f.send(msg(dev, 3, &u32s(&[0, fixed(30.0), fixed(40.0)])));
        let evs = pump(&mut p, |e| !e.is_empty());
        assert_eq!(
            evs,
            [Event::DragOver {
                pos: sylumo_core::geometry::Point::new(30.0, 40.0)
            }]
        );

        f.send(msg(DEV_OFFER, 2, &u32s(&[1])));
        f.send(msg(dev, 4, &[]));
        let evs = pump(&mut p, |e| !e.is_empty());
        assert_eq!(
            evs,
            [Event::Drop {
                pos: sylumo_core::geometry::Point::new(30.0, 40.0),
                paths,
                text: String::new()
            }]
        );
        f.wait_req("wl_data_offer", 3, 0); // finish
        f.wait_req("wl_data_offer", 2, 0); // destroy

        f.send(msg(dev, 0, &u32s(&[DEV_OFFER2])));
        f.send(msg(DEV_OFFER2, 0, &string_arg("text/plain;charset=utf-8")));
        f.send(msg(
            dev,
            1,
            &u32s(&[6, surface, fixed(1.0), fixed(2.0), DEV_OFFER2]),
        ));
        let evs = pump(&mut p, |e| !e.is_empty());
        assert_eq!(
            evs,
            [Event::DragEnter {
                pos: sylumo_core::geometry::Point::new(1.0, 2.0),
                paths: vec![],
                text: "hello text".into()
            }]
        );
        f.send(msg(dev, 2, &[]));
        let evs = pump(&mut p, |e| !e.is_empty());
        assert_eq!(evs, [Event::DragLeave]);
        f.wait_req("wl_data_offer", 2, 1); // The second offer is destroyed too.
        assert_eq!(f.count("wl_data_offer", 2), 2, "both offers destroyed");
        assert_eq!(
            f.count("wl_data_offer", 3),
            1,
            "finish only after a real drop"
        );
    }

    #[test]
    fn fractional_scale_uses_viewport_and_falls_back_to_integer() {
        let globals = [("wp_viewporter", 1), ("wp_fractional_scale_manager_v1", 1)];
        let (mut p, f) = setup(&globals, 2);
        let opts = WindowOptions {
            size: sylumo_core::geometry::Size::new(100.0, 50.0),
            ..WindowOptions::default()
        };
        let (h, _) = new_window(&mut p, &f, &opts);
        let vp = f.wait_req("wp_viewporter", 1, 0).arg(0);
        let frac = f.wait_req("wp_fractional_scale_manager_v1", 1, 0).arg(0);
        assert_eq!(p.scale(h).dpi, 2.0);

        f.send(msg(frac, 0, &u32s(&[150]))); // 1.25
        pump(&mut p, |e| e.contains(&Event::RedrawRequested));
        assert_eq!(p.scale(h).dpi, 1.25);

        let fb = Framebuffer::new(125, 63);
        p.present(h, &fb).unwrap();
        let dest = f.wait_req("wp_viewport", 2, 0);
        assert_eq!((dest.arg(0), dest.arg(1)), (100, 50), "logical destination");
        let buf = f.wait_req("wl_shm_pool", 0, 0);
        assert_eq!(
            (buf.arg(2), buf.arg(3)),
            (125, 63),
            "round(logical * 1.25) buffer"
        );
        assert_eq!(f.wait_req("wl_surface", 8, 0).arg(0), 1, "buffer_scale 1");
        let _ = vp;

        let (mut p2, f2) = setup(&[], 2);
        let (h2, _) = new_window(&mut p2, &f2, &opts);
        assert_eq!(p2.scale(h2).dpi, 2.0);
        p2.present(h2, &Framebuffer::new(200, 100)).unwrap();
        let buf = f2.wait_req("wl_shm_pool", 0, 0);
        assert_eq!((buf.arg(2), buf.arg(3)), (200, 100));
        assert_eq!(f2.wait_req("wl_surface", 8, 0).arg(0), 2);
        assert_eq!(f2.count("wp_viewport", 2), 0);
    }

    #[test]
    fn cursor_is_attached_with_the_pointer_enter_serial() {
        let (mut p, f) = setup(&[], 2);
        let (h, surface) = new_window(&mut p, &f, &WindowOptions::default());
        let pointer = f.wait_req("wl_seat", 0, 0).arg(0);

        p.set_cursor(h, Cursor::Text);
        assert_eq!(f.count("wl_pointer", 0), 0);

        f.send(msg(
            pointer,
            0,
            &u32s(&[77, surface, fixed(3.0), fixed(4.0)]),
        )); // enter
        pump(&mut p, |e| {
            e.contains(&Event::WindowFocus { focused: true })
        });
        let set = f.wait_req("wl_pointer", 0, 0);
        assert_eq!(set.arg(0), 77, "pointer-enter serial");
        assert_eq!((set.arg(2), set.arg(3)), (12, 12), "I-beam hotspot");
        let cursor_surface = set.arg(1);
        assert_ne!(cursor_surface, surface);

        let pool = f.wait_req("wl_shm_pool", 0, 0);
        assert_eq!(
            (pool.arg(2), pool.arg(3), pool.arg(4), pool.arg(5)),
            (48, 48, 192, 0)
        );
        assert_eq!(f.count("wl_shm_pool", 0), 6);
        assert_eq!(
            f.wait_req("wl_surface", 8, 0).arg(0),
            2,
            "cursor buffer_scale"
        );

        p.set_cursor(h, Cursor::Pointer);
        let set = f.wait_req("wl_pointer", 0, 1);
        assert_eq!(
            (set.arg(0), set.arg(1), set.arg(2), set.arg(3)),
            (77, cursor_surface, 8, 2)
        );
        p.set_cursor(h, Cursor::Pointer);
        p.poll_events();
        assert_eq!(f.count("wl_pointer", 0), 2);

        f.send(msg(pointer, 1, &u32s(&[78, surface])));
        f.send(msg(
            pointer,
            0,
            &u32s(&[79, surface, fixed(1.0), fixed(1.0)]),
        ));
        pump_until(&mut p, |_| f.count("wl_pointer", 0) == 3);
        assert_eq!(f.wait_req("wl_pointer", 0, 2).arg(0), 79);
    }
}
