//! Win32 platform backend (GDI `StretchDIBits` present, classic message loop).
//!
//! Talks to `user32`, `gdi32`, `kernel32`, and related system DLLs through FFI. The crate has an empty Cargo `[dependencies]` table.

#![cfg(target_os = "windows")]
#![allow(non_upper_case_globals)]

mod ffi;
mod ole;

use ffi::*;
use std::collections::VecDeque;
use std::mem::{self, MaybeUninit};
use std::os::raw::{c_int, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::Once;
use std::time::{Duration, Instant};
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Point, Scale, Size};
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{Event, KeyCode, Modifiers, MouseButton};

/// Win32 desktop platform.
pub struct Win32Platform {
    instance: HINSTANCE,
    windows: Vec<Win32Window>,
    next_id: u64,
    pending: VecDeque<(Option<WindowHandle>, Event)>,
    /// Lazily resolved Windows 10 DPI entry points (missing on older systems).
    dpi: DpiApi,
    /// Pending UTF-16 high surrogate from `WM_CHAR`.
    high_surrogate: Option<u16>,
    /// `OleInitialize` succeeded (balanced in `Drop`); needed for DnD.
    ole: bool,
}

/// DPI functions are resolved at runtime so the binary still starts on Windows versions that do not know them.
#[derive(Clone, Copy, Default)]
struct DpiApi {
    get_dpi_for_window: Option<GetDpiForWindowFn>,
}

impl DpiApi {
    /// Enables Per-Monitor-V2 DPI awareness for the process (when possible) and resolves `GetDpiForWindow`.
    fn init() -> Self {
        let mut api = DpiApi::default();
        let user32 = utf16_z("user32.dll");
        // Safety: LoadLibraryW/GetProcAddress with NUL-terminated names; transmutes match the documented export signatures.
        unsafe {
            let module = LoadLibraryW(user32.as_ptr());
            if module.is_null() {
                return api;
            }
            let set_ctx = GetProcAddress(module, b"SetProcessDpiAwarenessContext\0".as_ptr());
            let mut aware = false;
            if !set_ctx.is_null() {
                let f: SetProcessDpiAwarenessContextFn = mem::transmute(set_ctx);
                aware = f(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != FALSE;
            }
            if !aware {
                // Pre-1703 fallback: system DPI awareness.
                let legacy = GetProcAddress(module, b"SetProcessDPIAware\0".as_ptr());
                if !legacy.is_null() {
                    let f: unsafe extern "system" fn() -> BOOL = mem::transmute(legacy);
                    f();
                }
            }
            let get = GetProcAddress(module, b"GetDpiForWindow\0".as_ptr());
            if !get.is_null() {
                api.get_dpi_for_window =
                    Some(mem::transmute::<*mut c_void, GetDpiForWindowFn>(get));
            }
        }
        api
    }

    /// DPI (96 = 100%) of the monitor `hwnd` is on.
    fn dpi_for(&self, hwnd: HWND) -> u32 {
        // Safety: valid HWND (or null, in which case the fallback applies).
        unsafe {
            if let Some(f) = self.get_dpi_for_window {
                let d = f(hwnd);
                if d != 0 {
                    return d;
                }
            }
            let hdc = GetDC(hwnd);
            if hdc.is_null() {
                return 96;
            }
            let d = GetDeviceCaps(hdc, LOGPIXELSX);
            ReleaseDC(hwnd, hdc);
            if d > 0 { d as u32 } else { 96 }
        }
    }
}

struct Win32Window {
    handle: WindowHandle,
    hwnd: HWND,
    width: u32,
    height: u32,
    hwnd_bits: Vec<u8>,
    needs_present: bool,
    /// OLE `IDropTarget` registered for this window (null if unavailable).
    drop_target: *mut ole::DropTarget,
}

static INIT_CLASS: Once = Once::new();

fn class_name() -> &'static [u16] {
    // "sylumoWin32Class\0"
    const NAME: &[u16] = &[
        0x73, 0x79, 0x6C, 0x75, 0x6D, 0x6F, 0x57, 0x69, 0x6E, 0x33, 0x32, 0x43, 0x6C, 0x61, 0x73,
        0x73, 0,
    ];
    NAME
}

fn utf16_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Win32Platform {
    /// Initializes Win32 (registers the window class once).
    pub fn new() -> Result<Self> {
        // Must happen before any window exists.
        let dpi = DpiApi::init();
        // Safety: standard module-handle query.
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        if instance.is_null() {
            return Err(SylumoError::Platform("GetModuleHandleW failed".into()));
        }
        INIT_CLASS.call_once(|| {
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as UINT,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name().as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            // Safety: `wc` is a valid class descriptor on the stack.
            let _ = unsafe { RegisterClassExW(&wc) };
        });
        Ok(Self {
            instance,
            windows: Vec::new(),
            next_id: 1,
            pending: VecDeque::new(),
            dpi,
            high_surrogate: None,
            // STA initialization on the UI thread: required for RegisterDragDrop.
            ole: ole::init(),
        })
    }

    fn find(&self, handle: WindowHandle) -> Option<&Win32Window> {
        self.windows.iter().find(|w| w.handle == handle)
    }

    fn find_mut(&mut self, handle: WindowHandle) -> Option<&mut Win32Window> {
        self.windows.iter_mut().find(|w| w.handle == handle)
    }

    fn find_by_hwnd(&mut self, hwnd: HWND) -> Option<&mut Win32Window> {
        self.windows.iter_mut().find(|w| w.hwnd == hwnd)
    }

    fn modifiers_from_msg(wparam: WPARAM) -> Modifiers {
        let shift = wparam & MK_SHIFT != 0 || unsafe { GetKeyState(VK_SHIFT) } < 0;
        let ctrl = wparam & MK_CONTROL != 0 || unsafe { GetKeyState(VK_CONTROL) } < 0;
        Modifiers {
            shift,
            ctrl,
            alt: unsafe { GetKeyState(VK_MENU) } < 0,
            meta: unsafe { GetKeyState(VK_LWIN) } < 0 || unsafe { GetKeyState(VK_RWIN) } < 0,
        }
    }

    fn map_vk(vk: i32) -> KeyCode {
        match vk {
            VK_ESCAPE => KeyCode::Escape,
            VK_RETURN => KeyCode::Enter,
            VK_TAB => KeyCode::Tab,
            VK_BACK => KeyCode::Backspace,
            VK_DELETE => KeyCode::Delete,
            VK_LEFT => KeyCode::Left,
            VK_UP => KeyCode::Up,
            VK_RIGHT => KeyCode::Right,
            VK_DOWN => KeyCode::Down,
            VK_HOME => KeyCode::Home,
            VK_END => KeyCode::End,
            VK_PRIOR => KeyCode::PageUp,
            VK_NEXT => KeyCode::PageDown,
            VK_SPACE => KeyCode::Space,
            vk if (VK_F1..VK_F1 + 24).contains(&vk) => KeyCode::F((vk - VK_F1 + 1) as u8),
            vk if (0x30..=0x39).contains(&vk) => {
                let ch = char::from_u32(vk as u32).unwrap_or('?');
                KeyCode::Char(ch)
            }
            vk if (0x41..=0x5A).contains(&vk) => {
                let ch = char::from_u32(vk as u32).unwrap_or('?');
                KeyCode::Char(ch.to_ascii_lowercase())
            }
            _ => KeyCode::Unknown,
        }
    }

    fn map_button(msg: UINT) -> MouseButton {
        match msg {
            WM_LBUTTONDOWN | WM_LBUTTONUP => MouseButton::Left,
            WM_MBUTTONDOWN | WM_MBUTTONUP => MouseButton::Middle,
            WM_RBUTTONDOWN | WM_RBUTTONUP => MouseButton::Right,
            _ => MouseButton::Other(0),
        }
    }

    /// Physical pixels per logical pixel (`dpi / 96`) for the monitor `hwnd` is on.
    fn scale_of(&self, hwnd: HWND) -> f32 {
        (self.dpi.dpi_for(hwnd) as f32 / 96.0).max(0.25)
    }

    /// Native client-area pixel position -> logical.
    fn logical_pos(&self, hwnd: HWND, x: f32, y: f32) -> Point {
        let s = self.scale_of(hwnd);
        Point::new(x / s, y / s)
    }

    /// Resizes the *client* area to `cx * cy` physical pixels (the outer frame is added).
    fn set_client_px(hwnd: HWND, cx: i32, cy: i32) {
        // Safety: valid HWND; RECT is plain data.
        unsafe {
            let mut frame = RECT {
                left: 0,
                top: 0,
                right: cx,
                bottom: cy,
            };
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as DWORD;
            AdjustWindowRectEx(&mut frame, style, FALSE, 0);
            SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                frame.right - frame.left,
                frame.bottom - frame.top,
                SWP_NOMOVE | SWP_NOZORDER,
            );
        }
    }

    fn push_event(platform: &mut Win32Platform, hwnd: HWND, event: Event) {
        let tag = platform.find_by_hwnd(hwnd).map(|w| w.handle);
        platform.pending.push_back((tag, event));
    }

    fn blit_hwnd(win: &Win32Window) {
        if win.hwnd.is_null() || win.hwnd_bits.is_empty() {
            return;
        }
        let width = win.width;
        let height = win.height;
        let mut bmi: BITMAPINFO = unsafe { mem::zeroed() };
        bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as DWORD;
        bmi.bmiHeader.biWidth = width as LONG;
        bmi.bmiHeader.biHeight = -(height as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        // Safety: ReleaseDC is paired with GetDC; the buffer is valid for the duration of the call.
        unsafe {
            let hdc = GetDC(win.hwnd);
            if hdc.is_null() {
                return;
            }
            StretchDIBits(
                hdc,
                0,
                0,
                width as c_int,
                height as c_int,
                0,
                0,
                width as c_int,
                height as c_int,
                win.hwnd_bits.as_ptr() as *const _,
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            ReleaseDC(win.hwnd, hdc);
        }
    }

    fn rgba_to_bgra(dst: &mut [u8], src: &[u8], width: u32, height: u32, fb_width: u32) {
        for y in 0..height as usize {
            for x in 0..width as usize {
                let si = (y * fb_width as usize + x) * 4;
                let di = (y * width as usize + x) * 4;
                if si + 3 >= src.len() || di + 3 >= dst.len() {
                    continue;
                }
                dst[di] = src[si + 2];
                dst[di + 1] = src[si + 1];
                dst[di + 2] = src[si];
                dst[di + 3] = src[si + 3];
            }
        }
    }

    /// Processes messages from the queue. With `wait`, first blocks until one message.
    fn pump_messages(&mut self, wait: bool) {
        let mut msg = MaybeUninit::<MSG>::uninit();
        if wait {
            // Safety: `msg` is a valid output pointer.
            let r = unsafe { GetMessageW(msg.as_mut_ptr(), ptr::null_mut(), 0, 0) };
            if r <= 0 {
                return;
            }
            let m = unsafe { &*msg.as_ptr() };
            unsafe {
                TranslateMessage(m);
                DispatchMessageW(m);
            }
        }
        loop {
            // Safety: same as above.
            let has = unsafe { PeekMessageW(msg.as_mut_ptr(), ptr::null_mut(), 0, 0, PM_REMOVE) };
            if has == FALSE {
                break;
            }
            let m = unsafe { &*msg.as_ptr() };
            unsafe {
                TranslateMessage(m);
                DispatchMessageW(m);
            }
        }
    }

    /// Reads an IME composition string (`GCS_*`) as UTF-16 -> `String`.
    fn ime_string(himc: HIMC, kind: DWORD) -> String {
        // Safety: query the size, then fill a buffer of the correct size.
        unsafe {
            let bytes = ImmGetCompositionStringW(himc, kind, ptr::null_mut(), 0);
            if bytes <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; bytes as usize / 2];
            let got = ImmGetCompositionStringW(
                himc,
                kind,
                buf.as_mut_ptr() as *mut c_void,
                bytes as DWORD,
            );
            if got <= 0 {
                return String::new();
            }
            buf.truncate(got as usize / 2);
            String::from_utf16_lossy(&buf)
        }
    }

    /// Handles `WM_IME_COMPOSITION`; returns `true` if the message was consumed.
    fn handle_ime_composition(platform: &mut Win32Platform, hwnd: HWND, flags: DWORD) -> bool {
        // Safety: ImmGetContext / ImmReleaseContext pair.
        let himc = unsafe { ImmGetContext(hwnd) };
        if himc.is_null() {
            return false;
        }
        let mut handled = false;
        if flags & GCS_RESULTSTR != 0 {
            let text = Self::ime_string(himc, GCS_RESULTSTR);
            // Composition finished: clear preedit, then insert the result.
            Self::push_event(
                platform,
                hwnd,
                Event::ImePreedit {
                    text: String::new(),
                },
            );
            if !text.is_empty() {
                Self::push_event(platform, hwnd, Event::ImeCommit { text });
            }
            handled = true;
        }
        if flags & GCS_COMPSTR != 0 {
            let text = Self::ime_string(himc, GCS_COMPSTR);
            Self::push_event(platform, hwnd, Event::ImePreedit { text });
            handled = true;
        } else if flags & (GCS_RESULTSTR | GCS_COMPSTR) == 0 {
            // Composition cancelled / emptied.
            Self::push_event(
                platform,
                hwnd,
                Event::ImePreedit {
                    text: String::new(),
                },
            );
        }
        unsafe { ImmReleaseContext(hwnd, himc) };
        handled
    }

    /// Runs a common-dialog call with a 32K-character path buffer.
    fn file_dialog(&mut self, owner: HWND, save: bool, suggested: &str) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        let mut file = vec![0u16; 32768];
        for (i, c) in suggested.encode_utf16().take(file.len() - 1).enumerate() {
            file[i] = c;
        }
        // "All files\0*.*\0\0"
        let filter: Vec<u16> = "All files\0*.*\0"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut ofn: OPENFILENAMEW = unsafe { mem::zeroed() };
        ofn.lStructSize = mem::size_of::<OPENFILENAMEW>() as DWORD;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as DWORD;
        ofn.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        // Safety: `ofn` points at buffers that outlive the (modal) call.
        let ok = unsafe {
            if save {
                GetSaveFileNameW(&mut ofn)
            } else {
                GetOpenFileNameW(&mut ofn)
            }
        };
        if ok == FALSE {
            return None; // Cancelled (or CommDlgExtendedError; both -> None).
        }
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        if len == 0 {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(&file[..len])))
    }

    /// `HWND` used as the clipboard / dialog owner.
    fn owner_hwnd(&self) -> HWND {
        self.windows
            .first()
            .map(|w| w.hwnd)
            .unwrap_or(ptr::null_mut())
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let user = unsafe { (*cs).lpCreateParams as isize };
            // Safety: lpCreateParams was set by CreateWindowExW in this module.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, user) };
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let user = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    let Some(platform_ptr) = (user != 0).then_some(user as *mut Win32Platform) else {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    // Safety: GWLP_USERDATA points at `Win32Platform` for the entire lifetime of the HWND.
    let platform = unsafe { &mut *platform_ptr };

    match msg {
        WM_CLOSE => {
            Win32Platform::push_event(platform, hwnd, Event::WindowClose);
            0
        }
        WM_DESTROY => {
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            0
        }
        WM_DPICHANGED => {
            // lParam: suggested window rectangle for the new monitor DPI.
            let r = lparam as *const RECT;
            if !r.is_null() {
                // Safety: Win32 passes a valid RECT for WM_DPICHANGED.
                let r = unsafe { *r };
                unsafe {
                    SetWindowPos(
                        hwnd,
                        ptr::null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            // The application re-queries `Platform::scale` on the next event.
            Win32Platform::push_event(platform, hwnd, Event::RedrawRequested);
            0
        }
        WM_IME_SETCONTEXT => {
            // We draw preedit ourselves: suppress the native composition window.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam & !ISC_SHOWUICOMPOSITIONWINDOW) }
        }
        WM_IME_STARTCOMPOSITION => 0,
        WM_IME_ENDCOMPOSITION => {
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::ImePreedit {
                    text: String::new(),
                },
            );
            0
        }
        WM_IME_COMPOSITION => {
            if Win32Platform::handle_ime_composition(platform, hwnd, lparam as DWORD) {
                0 // Consumed: DefWindowProc would synthesize WM_IME_CHAR/WM_CHAR.
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_SIZE => {
            let w = LOWORD(lparam as usize).max(1) as u32;
            let h = HIWORD(lparam as usize).max(1) as u32;
            if let Some(win) = platform.find_by_hwnd(hwnd) {
                if win.width != w || win.height != h {
                    win.width = w;
                    win.height = h;
                    win.hwnd_bits.resize((w * h * 4) as usize, 0);
                }
            }
            // Logical size (the framebuffer stays in physical client pixels).
            let sc = platform.scale_of(hwnd);
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::WindowResize {
                    size: Size::new(w as f32 / sc, h as f32 / sc),
                },
            );
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SETFOCUS => {
            Win32Platform::push_event(platform, hwnd, Event::WindowFocus { focused: true });
            0
        }
        WM_KILLFOCUS => {
            Win32Platform::push_event(platform, hwnd, Event::WindowFocus { focused: false });
            0
        }
        WM_MOUSEMOVE => {
            let pos = platform.logical_pos(
                hwnd,
                GET_X_LPARAM(lparam) as f32,
                GET_Y_LPARAM(lparam) as f32,
            );
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::PointerMove {
                    pos,
                    modifiers: Win32Platform::modifiers_from_msg(wparam),
                },
            );
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            // Keep receiving moves/releases while dragging outside the window.
            unsafe { SetCapture(hwnd) };
            let pos = platform.logical_pos(
                hwnd,
                GET_X_LPARAM(lparam) as f32,
                GET_Y_LPARAM(lparam) as f32,
            );
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::PointerDown {
                    pos,
                    button: Win32Platform::map_button(msg),
                    modifiers: Win32Platform::modifiers_from_msg(wparam),
                },
            );
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            if wparam & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON) == 0 {
                unsafe { ReleaseCapture() };
            }
            let pos = platform.logical_pos(
                hwnd,
                GET_X_LPARAM(lparam) as f32,
                GET_Y_LPARAM(lparam) as f32,
            );
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::PointerUp {
                    pos,
                    button: Win32Platform::map_button(msg),
                    modifiers: Win32Platform::modifiers_from_msg(wparam),
                },
            );
            0
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            // Wheel coordinates are in *screen* space.
            let mut pt = POINT {
                x: GET_X_LPARAM(lparam) as i32,
                y: GET_Y_LPARAM(lparam) as i32,
            };
            unsafe { ScreenToClient(hwnd, &mut pt) };
            let pos = platform.logical_pos(hwnd, pt.x as f32, pt.y as f32);
            let delta = HIWORD(wparam) as i16 as f32 / 120.0 * 24.0;
            let (delta_x, delta_y) = if msg == WM_MOUSEHWHEEL {
                (delta, 0.0)
            } else {
                (0.0, delta)
            };
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::PointerScroll {
                    pos,
                    delta_x,
                    delta_y,
                    modifiers: Win32Platform::modifiers_from_msg(LOWORD(wparam) as usize),
                },
            );
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam as i32;
            let repeat = (lparam & 0x4000_0000) != 0;
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::KeyDown {
                    key: Win32Platform::map_vk(vk),
                    modifiers: Win32Platform::modifiers_from_msg(0),
                    repeat,
                },
            );
            if msg == WM_SYSKEYDOWN {
                // Keep Alt+F4 / the system menu working.
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            0
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let vk = wparam as i32;
            Win32Platform::push_event(
                platform,
                hwnd,
                Event::KeyUp {
                    key: Win32Platform::map_vk(vk),
                    modifiers: Win32Platform::modifiers_from_msg(0),
                },
            );
            if msg == WM_SYSKEYUP {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            0
        }
        WM_CHAR => {
            let unit = wparam as u16;
            let ch = match unit {
                0xD800..=0xDBFF => {
                    platform.high_surrogate = Some(unit);
                    None
                }
                0xDC00..=0xDFFF => platform
                    .high_surrogate
                    .take()
                    .and_then(|hi| char::decode_utf16([hi, unit]).next().and_then(|r| r.ok())),
                _ => {
                    platform.high_surrogate = None;
                    char::from_u32(unit as u32)
                }
            };
            if let Some(ch) = ch {
                if !ch.is_control() {
                    Win32Platform::push_event(platform, hwnd, Event::TextInput { ch });
                }
            }
            0
        }
        WM_PAINT => {
            if let Some(win) = platform.find_by_hwnd(hwnd) {
                Win32Platform::blit_hwnd(win);
                win.needs_present = false;
            }
            // Safety: validates the update region without drawing into an HDC.
            unsafe { ValidateRect(hwnd, ptr::null()) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

impl Drop for Win32Platform {
    fn drop(&mut self) {
        let hwnds: Vec<(HWND, *mut ole::DropTarget)> = self
            .windows
            .iter()
            .map(|w| (w.hwnd, w.drop_target))
            .collect();
        for (hwnd, target) in hwnds {
            ole::unregister(hwnd, target);
            if !hwnd.is_null() {
                // Safety: destroys windows created by this platform.
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
        }
        self.windows.clear();
        if self.ole {
            ole::shutdown();
        }
    }
}

impl Platform for Win32Platform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        let title = utf16_z(&opts.title);
        let style = if opts.resizable {
            WS_OVERLAPPEDWINDOW
        } else {
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
        };
        let style = if opts.visible {
            style | WS_VISIBLE
        } else {
            style
        };
        // `opts.size` is the *client* area: grow the outer rectangle by the frame.
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: opts.size.width.max(1.0) as i32,
            bottom: opts.size.height.max(1.0) as i32,
        };
        // Safety: valid RECT; the style matches the CreateWindowExW call below.
        unsafe { AdjustWindowRectEx(&mut frame, style & !WS_VISIBLE, FALSE, 0) };
        let width = frame.right - frame.left;
        let height = frame.bottom - frame.top;

        let platform_ptr = self as *mut Win32Platform;
        // Safety: the window class is registered; the UTF-16 title is NUL-terminated.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name().as_ptr(),
                title.as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                width,
                height,
                ptr::null_mut(),
                ptr::null_mut(),
                self.instance,
                platform_ptr as *mut _,
            )
        };
        if hwnd.is_null() {
            return Err(SylumoError::Platform("CreateWindowExW failed".into()));
        }
        if opts.visible {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                UpdateWindow(hwnd);
            }
        }
        let handle = WindowHandle(self.next_id);
        self.next_id += 1;
        // `opts.size` is logical: the window is created 1:1, then scaled to the monitor DPI once the HWND (and therefore its DPI) exists.
        let sc = self.scale_of(hwnd);
        let w = (opts.size.width * sc).round().max(1.0) as u32;
        let h = (opts.size.height * sc).round().max(1.0) as u32;
        if (sc - 1.0).abs() > f32::EPSILON {
            Self::set_client_px(hwnd, w as i32, h as i32);
        }
        // Accept file / text drops (Explorer -> HDROP) via OLE.
        let drop_target = if self.ole {
            ole::register(platform_ptr, hwnd)
        } else {
            ptr::null_mut()
        };
        self.windows.push(Win32Window {
            handle,
            hwnd,
            width: w,
            height: h,
            hwnd_bits: vec![0; (w * h * 4) as usize],
            needs_present: false,
            drop_target,
        });
        Ok(handle)
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        if let Some(idx) = self.windows.iter().position(|w| w.handle == window) {
            let w = self.windows.remove(idx);
            ole::unregister(w.hwnd, w.drop_target);
            if !w.hwnd.is_null() {
                unsafe {
                    DestroyWindow(w.hwnd);
                }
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
        self.pump_messages(false);
        self.pending.drain(..).collect()
    }

    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        self.pump_messages(false);
        if !self.pending.is_empty() {
            return self.pending.drain(..).collect();
        }
        let deadline = timeout_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
        loop {
            let wait_ms = match deadline {
                Some(d) => {
                    let left = d.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Vec::new();
                    }
                    left.as_millis().clamp(1, (INFINITE - 1) as u128) as DWORD
                }
                None => INFINITE,
            };
            // Sleep until a message arrives or the timeout elapses.
            // Safety: no handles; wake on any queued input.
            unsafe {
                MsgWaitForMultipleObjects(0, ptr::null(), FALSE, wait_ms, QS_ALLINPUT);
            }
            self.pump_messages(false);
            if !self.pending.is_empty() {
                return self.pending.drain(..).collect();
            }
        }
    }

    fn set_title(&mut self, window: WindowHandle, title: &str) {
        if let Some(w) = self.find(window) {
            let title = utf16_z(title);
            // Safety: valid HWND from create_window.
            unsafe {
                SetWindowTextW(w.hwnd, title.as_ptr());
            }
        }
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        // `size` is logical; the client area is `size * dpi` physical pixels.
        let sc = match self.find(window) {
            Some(w) => self.scale_of(w.hwnd),
            None => return,
        };
        if let Some(w) = self.find_mut(window) {
            let cx = (size.width * sc).round().max(1.0) as i32;
            let cy = (size.height * sc).round().max(1.0) as i32;
            w.width = cx as u32;
            w.height = cy as u32;
            w.hwnd_bits.resize((w.width * w.height * 4) as usize, 0);
            Win32Platform::set_client_px(w.hwnd, cx, cy);
        }
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let win = self
            .find_mut(window)
            .ok_or_else(|| SylumoError::Invalid("unknown window".into()))?;
        let width = fb.width().min(win.width);
        let height = fb.height().min(win.height);
        let needed = (width * height * 4) as usize;
        win.hwnd_bits.resize(needed, 0);
        Self::rgba_to_bgra(&mut win.hwnd_bits, fb.pixels(), width, height, fb.width());
        win.needs_present = true;
        Self::blit_hwnd(win);
        Ok(())
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        if let Some(w) = self.find(window) {
            // Safety: valid HWND.
            unsafe {
                InvalidateRect(w.hwnd, ptr::null(), FALSE);
            }
        }
        self.pending
            .push_back((Some(window), Event::RedrawRequested));
    }

    fn clipboard_set(&mut self, text: &str) {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let owner = self.owner_hwnd();
        // Safety: Win32 clipboard contract - open, empty, alloc, lock, copy, set, unlock, close.
        unsafe {
            // The owner must be a real window, otherwise SetClipboardData fails after EmptyClipboard.
            if OpenClipboard(owner) == FALSE {
                return;
            }
            let _ = EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if h.is_null() {
                let _ = CloseClipboard();
                return;
            }
            let p = GlobalLock(h);
            if p.is_null() {
                let _ = GlobalFree(h);
                let _ = CloseClipboard();
                return;
            }
            ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, p as *mut u8, bytes);
            let _ = GlobalUnlock(h);
            if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                // Ownership was not transferred: free it ourselves.
                let _ = GlobalFree(h);
            }
            let _ = CloseClipboard();
        }
    }

    fn clipboard_get(&mut self) -> Option<String> {
        let owner = self.owner_hwnd();
        unsafe {
            if OpenClipboard(owner) == FALSE {
                return None;
            }
            let result = if IsClipboardFormatAvailable(CF_UNICODETEXT) == FALSE {
                None
            } else {
                let h = GetClipboardData(CF_UNICODETEXT);
                if h.is_null() {
                    None
                } else {
                    let p = GlobalLock(h);
                    if p.is_null() {
                        None
                    } else {
                        let mut len = 0usize;
                        let ptr16 = p as *const u16;
                        while *ptr16.add(len) != 0 {
                            len += 1;
                        }
                        let slice = std::slice::from_raw_parts(ptr16, len);
                        let s = String::from_utf16_lossy(slice);
                        let _ = GlobalUnlock(h);
                        Some(s)
                    }
                }
            };
            let _ = CloseClipboard();
            result
        }
    }

    fn size(&self, window: WindowHandle) -> Size {
        self.find(window)
            .map(|w| {
                let s = self.scale_of(w.hwnd);
                Size::new(w.width as f32 / s, w.height as f32 / s)
            })
            .unwrap_or(Size::ZERO)
    }

    /// Logical coordinates plus a physical-pixel framebuffer: `present` receives `size * scale` pixels,
    /// and `StretchDIBits`/`SetDIBitsToDevice` maps them 1:1 onto the client area (with Per-Monitor-V2 DPI).
    fn physical_framebuffer(&self) -> bool {
        true
    }

    fn scale(&self, window: WindowHandle) -> Scale {
        let hwnd = self.find(window).map(|w| w.hwnd).unwrap_or(ptr::null_mut());
        Scale::new(self.dpi.dpi_for(hwnd) as f32 / 96.0)
    }

    fn focus_window(&mut self, window: WindowHandle) {
        if let Some(w) = self.find(window) {
            // Safety: valid HWND.
            unsafe {
                SetForegroundWindow(w.hwnd);
                SetFocus(w.hwnd);
            }
        }
    }

    fn set_ime_position(&mut self, window: WindowHandle, pos: Point) {
        let Some(w) = self.find(window) else { return };
        let hwnd = w.hwnd;
        // `pos` is logical; IMM expects physical client pixels.
        let sc = self.scale_of(hwnd);
        let pt = POINT {
            x: (pos.x * sc).round() as i32,
            y: (pos.y * sc).round() as i32,
        };
        let zero = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // Safety: ImmGetContext / ImmReleaseContext pair; the forms are plain data.
        unsafe {
            let himc = ImmGetContext(hwnd);
            if himc.is_null() {
                return;
            }
            let comp = COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: pt,
                rcArea: zero,
            };
            ImmSetCompositionWindow(himc, &comp);
            let cand = CANDIDATEFORM {
                dwIndex: 0,
                dwStyle: CFS_CANDIDATEPOS,
                ptCurrentPos: pt,
                rcArea: zero,
            };
            ImmSetCandidateWindow(himc, &cand);
            ImmReleaseContext(hwnd, himc);
        }
    }

    fn open_file_dialog(&mut self, window: WindowHandle) -> Option<PathBuf> {
        let owner = self.find(window).map(|w| w.hwnd).unwrap_or(ptr::null_mut());
        self.file_dialog(owner, false, "")
    }

    fn open_folder_dialog(&mut self, window: WindowHandle) -> Option<PathBuf> {
        let owner = self.find(window).map(|w| w.hwnd).unwrap_or(ptr::null_mut());
        ole::pick_folder(owner)
    }

    fn save_file_dialog(&mut self, window: WindowHandle, suggested: &str) -> Option<PathBuf> {
        let owner = self.find(window).map(|w| w.hwnd).unwrap_or(ptr::null_mut());
        self.file_dialog(owner, true, suggested)
    }

    fn prefers_dark(&self) -> bool {
        // HKCU\...\Themes\Personalize\AppsUseLightTheme == 0 means dark.
        let sub = utf16_z("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let val = utf16_z("AppsUseLightTheme");
        let mut data: DWORD = 1;
        let mut size = mem::size_of::<DWORD>() as DWORD;
        // Safety: output pointers refer to valid locals of the stated size.
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                ptr::null_mut(),
                &mut data as *mut DWORD as *mut c_void,
                &mut size,
            )
        };
        rc == 0 && data == 0
    }
}
