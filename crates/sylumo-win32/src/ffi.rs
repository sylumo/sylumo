//! Hand-written Win32 FFI (`user32`, `gdi32`, `kernel32`) - no `windows-sys` crate. Linked to the system libraries via FFI.
//!
//! # Safety
//! Raw system ABI; every caller must honor Win32 contracts (valid handles, correct message parameters, and so on).

#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code
)]

use std::os::raw::{c_int, c_long, c_uint, c_void};

pub type BOOL = i32;
pub type BYTE = u8;
pub type DWORD = u32;
pub type UINT = c_uint;
pub type WORD = u16;
pub type LONG = c_long;
pub type ULONG = c_uint;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type HRESULT = i32;

pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HDC = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HFONT = *mut c_void;

pub type WndProc =
    unsafe extern "system" fn(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

pub const CW_USEDEFAULT: i32 = 0x80000000_u32 as i32;

pub const WM_NULL: UINT = 0x0000;
pub const WM_CREATE: UINT = 0x0001;
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_SETFOCUS: UINT = 0x0007;
pub const WM_KILLFOCUS: UINT = 0x0008;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_RBUTTONDOWN: UINT = 0x0204;
pub const WM_RBUTTONUP: UINT = 0x0205;
pub const WM_MBUTTONDOWN: UINT = 0x0207;
pub const WM_MBUTTONUP: UINT = 0x0208;
pub const WM_MOUSEWHEEL: UINT = 0x020A;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_KEYUP: UINT = 0x0101;
pub const WM_SYSKEYDOWN: UINT = 0x0104;
pub const WM_SYSKEYUP: UINT = 0x0105;
pub const WM_CHAR: UINT = 0x0102;
pub const WM_NCCREATE: UINT = 0x0081;
pub const WM_MOUSEHWHEEL: UINT = 0x020E;
pub const WM_DPICHANGED: UINT = 0x02E0;
pub const WM_IME_STARTCOMPOSITION: UINT = 0x010D;
pub const WM_IME_ENDCOMPOSITION: UINT = 0x010E;
pub const WM_IME_COMPOSITION: UINT = 0x010F;
pub const WM_IME_SETCONTEXT: UINT = 0x0281;
pub const WM_SETTINGCHANGE: UINT = 0x001A;

// IME flags.
pub const GCS_COMPSTR: DWORD = 0x0008;
pub const GCS_CURSORPOS: DWORD = 0x0080;
pub const GCS_RESULTSTR: DWORD = 0x0800;
pub const ISC_SHOWUICOMPOSITIONWINDOW: LPARAM = (1u32 << 31) as usize as isize;
pub const CFS_POINT: DWORD = 0x0002;
pub const CFS_CANDIDATEPOS: DWORD = 0x0040;

pub const QS_ALLINPUT: DWORD = 0x04FF;
pub const INFINITE: DWORD = 0xFFFF_FFFF;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const LOGPIXELSX: c_int = 88;

// Common dialogs.
pub const OFN_OVERWRITEPROMPT: DWORD = 0x0000_0002;
pub const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;
pub const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
pub const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;
pub const OFN_EXPLORER: DWORD = 0x0008_0000;

// Registry (dark-mode query).
pub type HKEY = isize;
pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001_u32 as i32 as isize;
pub const RRF_RT_REG_DWORD: DWORD = 0x0000_0010;

/// `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` (`(HANDLE)-4`).
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

pub type SetProcessDpiAwarenessContextFn = unsafe extern "system" fn(isize) -> BOOL;
pub type GetDpiForWindowFn = unsafe extern "system" fn(HWND) -> UINT;

#[repr(C)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: *const u16,
    pub lpstrCustomFilter: *mut u16,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: *mut u16,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: *mut u16,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: *const u16,
    pub lpstrTitle: *const u16,
    pub Flags: DWORD,
    pub nFileOffset: WORD,
    pub nFileExtension: WORD,
    pub lpstrDefExt: *const u16,
    pub lCustData: LPARAM,
    pub lpfnHook: *mut c_void,
    pub lpTemplateName: *const u16,
    pub pvReserved: *mut c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}

pub type HIMC = *mut c_void;

#[repr(C)]
pub struct COMPOSITIONFORM {
    pub dwStyle: DWORD,
    pub ptCurrentPos: POINT,
    pub rcArea: RECT,
}

#[repr(C)]
pub struct CANDIDATEFORM {
    pub dwIndex: DWORD,
    pub dwStyle: DWORD,
    pub ptCurrentPos: POINT,
    pub rcArea: RECT,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn GetProcAddress(module: HMODULE, name: *const u8) -> *mut c_void;
    pub fn GlobalFree(handle: *mut c_void) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn AdjustWindowRectEx(rect: *mut RECT, style: DWORD, menu: BOOL, ex_style: DWORD) -> BOOL;
    pub fn ScreenToClient(hwnd: HWND, pt: *mut POINT) -> BOOL;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn MsgWaitForMultipleObjects(
        count: DWORD,
        handles: *const *mut c_void,
        wait_all: BOOL,
        ms: DWORD,
        wake_mask: DWORD,
    ) -> DWORD;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn GetDeviceCaps(hdc: HDC, index: c_int) -> c_int;
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    pub fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
    pub fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "imm32")]
unsafe extern "system" {
    pub fn ImmGetContext(hwnd: HWND) -> HIMC;
    pub fn ImmReleaseContext(hwnd: HWND, himc: HIMC) -> BOOL;
    pub fn ImmGetCompositionStringW(himc: HIMC, index: DWORD, buf: *mut c_void, len: DWORD)
    -> LONG;
    pub fn ImmSetCompositionWindow(himc: HIMC, form: *const COMPOSITIONFORM) -> BOOL;
    pub fn ImmSetCandidateWindow(himc: HIMC, form: *const CANDIDATEFORM) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(
        hkey: HKEY,
        subkey: *const u16,
        value: *const u16,
        flags: DWORD,
        ty: *mut DWORD,
        data: *mut c_void,
        size: *mut DWORD,
    ) -> LONG;
}

pub const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub const WS_CAPTION: DWORD = 0x00C0_0000;
pub const WS_SYSMENU: DWORD = 0x0008_0000;
pub const WS_THICKFRAME: DWORD = 0x0004_0000;
pub const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
pub const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
pub const WS_OVERLAPPEDWINDOW: DWORD =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
pub const WS_VISIBLE: DWORD = 0x1000_0000;

pub const CS_HREDRAW: UINT = 0x0002;
pub const CS_VREDRAW: UINT = 0x0001;

pub const GWLP_USERDATA: c_int = -21;
pub const GWL_STYLE: c_int = -16;

pub const PM_REMOVE: UINT = 0x0001;
pub const PM_NOREMOVE: UINT = 0x0000;

pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_LWIN: i32 = 0x5B;
pub const VK_RWIN: i32 = 0x5C;
pub const VK_ESCAPE: i32 = 0x1B;
pub const VK_RETURN: i32 = 0x0D;
pub const VK_TAB: i32 = 0x09;
pub const VK_BACK: i32 = 0x08;
pub const VK_DELETE: i32 = 0x2E;
pub const VK_LEFT: i32 = 0x25;
pub const VK_UP: i32 = 0x26;
pub const VK_RIGHT: i32 = 0x27;
pub const VK_DOWN: i32 = 0x28;
pub const VK_HOME: i32 = 0x24;
pub const VK_END: i32 = 0x23;
pub const VK_PRIOR: i32 = 0x21;
pub const VK_NEXT: i32 = 0x22;
pub const VK_SPACE: i32 = 0x20;
pub const VK_F1: i32 = 0x70;

pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: UINT = 0;
pub const SRCCOPY: DWORD = 0x00CC_0020;

pub const MK_LBUTTON: WPARAM = 0x0001;
pub const MK_RBUTTON: WPARAM = 0x0002;
pub const MK_MBUTTON: WPARAM = 0x0010;
pub const MK_SHIFT: WPARAM = 0x0004;
pub const MK_CONTROL: WPARAM = 0x0008;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: Option<WndProc>,
    pub cbClsExtra: c_int,
    pub cbWndExtra: c_int,
    pub hInstance: HINSTANCE,
    pub hIcon: HGDIOBJ,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HGDIOBJ,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [BYTE; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct CREATESTRUCTW {
    pub lpCreateParams: *mut c_void,
    pub hInstance: HINSTANCE,
    pub hMenu: *mut c_void,
    pub hwndParent: HWND,
    pub cy: c_int,
    pub cx: c_int,
    pub y: c_int,
    pub x: c_int,
    pub style: DWORD,
    pub lpszName: *const u16,
    pub lpszClass: *const u16,
    pub dwExStyle: DWORD,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [DWORD; 1],
}

#[inline]
pub fn LOWORD(x: usize) -> u16 {
    (x & 0xffff) as u16
}

#[inline]
pub fn HIWORD(x: usize) -> u16 {
    ((x >> 16) & 0xffff) as u16
}

#[inline]
pub fn GET_X_LPARAM(lp: LPARAM) -> i16 {
    (lp & 0xffff) as i16
}

#[inline]
pub fn GET_Y_LPARAM(lp: LPARAM) -> i16 {
    ((lp >> 16) & 0xffff) as i16
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(lp_module_name: *const u16) -> HMODULE;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(lp_wnd_class: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        dw_ex_style: DWORD,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: DWORD,
        x: c_int,
        y: c_int,
        n_width: c_int,
        n_height: c_int,
        hwnd_parent: HWND,
        h_menu: *mut c_void,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn ShowWindow(hwnd: HWND, n_cmd_show: c_int) -> BOOL;
    pub fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
    pub fn SetWindowPos(
        hwnd: HWND,
        hwnd_insert_after: HWND,
        x: c_int,
        y: c_int,
        cx: c_int,
        cy: c_int,
        flags: UINT,
    ) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    pub fn PeekMessageW(
        msg: *mut MSG,
        hwnd: HWND,
        w_msg_filter_min: UINT,
        w_msg_filter_max: UINT,
        w_remove_msg: UINT,
    ) -> BOOL;
    pub fn GetMessageW(
        msg: *mut MSG,
        hwnd: HWND,
        w_msg_filter_min: UINT,
        w_msg_filter_max: UINT,
    ) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(exit_code: c_int);
    pub fn SetWindowLongPtrW(hwnd: HWND, index: c_int, new_long: isize) -> isize;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: c_int) -> isize;
    pub fn GetKeyState(n_virt_key: c_int) -> i16;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> c_int;
    pub fn ValidateRect(hwnd: HWND, rect: *const RECT) -> BOOL;
    pub fn OpenClipboard(hwnd: HWND) -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(format: UINT, data: *mut c_void) -> *mut c_void;
    pub fn GetClipboardData(format: UINT) -> *mut c_void;
    pub fn IsClipboardFormatAvailable(format: UINT) -> BOOL;
    pub fn GlobalAlloc(flags: UINT, bytes: usize) -> *mut c_void;
    pub fn GlobalLock(handle: *mut c_void) -> *mut c_void;
    pub fn GlobalUnlock(handle: *mut c_void) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppv_bits: *mut *mut c_void,
        section: *mut c_void,
        offset: DWORD,
    ) -> HBITMAP;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn StretchDIBits(
        hdc: HDC,
        x_dest: c_int,
        y_dest: c_int,
        dest_width: c_int,
        dest_height: c_int,
        x_src: c_int,
        y_src: c_int,
        src_width: c_int,
        src_height: c_int,
        lp_bits: *const c_void,
        lp_bmi: *const BITMAPINFO,
        usage: UINT,
        rop: DWORD,
    ) -> c_int;
    pub fn BitBlt(
        hdc: HDC,
        x: c_int,
        y: c_int,
        cx: c_int,
        cy: c_int,
        hdc_src: HDC,
        x1: c_int,
        y1: c_int,
        rop: DWORD,
    ) -> BOOL;
}

pub const CF_UNICODETEXT: UINT = 13;
pub const GMEM_MOVEABLE: UINT = 0x0002;
pub const SW_SHOW: c_int = 5;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const HWND_TOP: HWND = 0 as HWND;
