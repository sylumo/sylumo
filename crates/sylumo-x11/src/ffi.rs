//! Minimal Xlib FFI bindings (no `x11` / `libc` crates). Linked to the system `libX11`.
//!
//! # Safety
//! Every function here is a raw C binding. Callers must honor Xlib contracts (valid Display pointers, correct event masks, and so on).

#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::upper_case_acronyms
)]

use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

pub type Display = c_void;
pub type Window = c_ulong;
pub type Drawable = c_ulong;
pub type Pixmap = c_ulong;
pub type Colormap = c_ulong;
pub type Atom = c_ulong;
pub type Time = c_ulong;
pub type XID = c_ulong;
pub type VisualID = c_ulong;
pub type GC = *mut c_void;
pub type KeySym = c_ulong;
pub type KeyCode = u8;

pub const InputOutput: c_uint = 1;
pub const AllocNone: c_int = 0;

pub const KeyPressMask: c_long = 1 << 0;
pub const KeyReleaseMask: c_long = 1 << 1;
pub const ButtonPressMask: c_long = 1 << 2;
pub const ButtonReleaseMask: c_long = 1 << 3;
pub const PointerMotionMask: c_long = 1 << 6;
pub const ExposureMask: c_long = 1 << 15;
pub const StructureNotifyMask: c_long = 1 << 17;
pub const FocusChangeMask: c_long = 1 << 21;
pub const PropertyChangeMask: c_long = 1 << 22;

pub const KeyPress: c_int = 2;
pub const KeyRelease: c_int = 3;
pub const ButtonPress: c_int = 4;
pub const ButtonRelease: c_int = 5;
pub const MotionNotify: c_int = 6;
pub const FocusIn: c_int = 9;
pub const FocusOut: c_int = 10;
pub const Expose: c_int = 12;
pub const ConfigureNotify: c_int = 22;
pub const ClientMessage: c_int = 33;
pub const PropertyNotify: c_int = 28;
pub const SelectionClear: c_int = 29;
pub const SelectionRequest: c_int = 30;
pub const SelectionNotify: c_int = 31;
/// Carrier for extension events (XInput2 and so on); data via `XGetEventData`.
pub const GenericEvent: c_int = 35;

pub type XCursor = XID;
/// `CurrentTime`.
pub const CurrentTime: Time = 0;
/// `None` for atoms / windows / properties.
pub const XNone: c_ulong = 0;
/// `AnyPropertyType`.
pub const AnyPropertyType: Atom = 0;
/// Predefined atoms `XA_ATOM` / `XA_STRING` / `XA_CARDINAL`.
pub const XA_ATOM: Atom = 4;
pub const XA_CARDINAL: Atom = 6;
pub const XA_STRING: Atom = 31;
/// Root-window property holding the X resource database (`Xft.dpi` lives here).
pub const XA_RESOURCE_MANAGER: Atom = 23;
/// `WM_NORMAL_HINTS` property atom.
pub const XA_WM_NORMAL_HINTS: Atom = 40;

// XSizeHints flags.
pub const USPosition: c_long = 1 << 0;
pub const USSize: c_long = 1 << 1;
pub const PPosition: c_long = 1 << 2;
pub const PSize: c_long = 1 << 3;
pub const PMinSize: c_long = 1 << 4;
pub const PMaxSize: c_long = 1 << 5;

// Font cursor shapes (cursorfont.h).
pub const XC_X_cursor: c_uint = 0;
pub const XC_hand2: c_uint = 60;
pub const XC_left_ptr: c_uint = 68;
pub const XC_sb_h_double_arrow: c_uint = 108;
pub const XC_sb_v_double_arrow: c_uint = 116;
pub const XC_xterm: c_uint = 152;

pub const ZPixmap: c_int = 2;
pub const XYBitmap: c_int = 0;

pub const PropModeReplace: c_int = 0;
pub const CWBackPixmap: c_ulong = 1 << 0;
pub const CWBackPixel: c_ulong = 1 << 1;
pub const CWBorderPixel: c_ulong = 1 << 3;
pub const CWBitGravity: c_ulong = 1 << 4;
pub const CWEventMask: c_ulong = 1 << 11;
pub const CWColormap: c_ulong = 1 << 13;
/// Do not clear the window on resize/expose (avoids flicker).
pub const PixmapNone: Pixmap = 0;
pub const NorthWestGravity: c_int = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XSetWindowAttributes {
    pub background_pixmap: Pixmap,
    pub background_pixel: c_ulong,
    pub border_pixmap: Pixmap,
    pub border_pixel: c_ulong,
    pub bit_gravity: c_int,
    pub win_gravity: c_int,
    pub backing_store: c_int,
    pub backing_planes: c_ulong,
    pub backing_pixel: c_ulong,
    pub save_under: c_int,
    pub event_mask: c_long,
    pub do_not_propagate_mask: c_long,
    pub override_redirect: c_int,
    pub colormap: Colormap,
    pub cursor: XID,
}

#[repr(C)]
pub struct Visual {
    pub ext_data: *mut c_void,
    pub visualid: VisualID,
    pub class: c_int,
    pub red_mask: c_ulong,
    pub green_mask: c_ulong,
    pub blue_mask: c_ulong,
    pub bits_per_rgb: c_int,
    pub map_entries: c_int,
}

#[repr(C)]
pub struct Depth {
    pub depth: c_int,
    pub nvisuals: c_int,
    pub visuals: *mut Visual,
}

#[repr(C)]
pub struct Screen {
    pub ext_data: *mut c_void,
    pub display: *mut Display,
    pub root: Window,
    pub width: c_int,
    pub height: c_int,
    pub mwidth: c_int,
    pub mheight: c_int,
    pub ndepths: c_int,
    pub depths: *mut Depth,
    pub root_depth: c_int,
    pub root_visual: *mut Visual,
    pub default_gc: GC,
    pub cmap: Colormap,
    pub white_pixel: c_ulong,
    pub black_pixel: c_ulong,
    // Remainder unused.
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XKeyEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub root: Window,
    pub subwindow: Window,
    pub time: Time,
    pub x: c_int,
    pub y: c_int,
    pub x_root: c_int,
    pub y_root: c_int,
    pub state: c_uint,
    pub keycode: c_uint,
    pub same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XButtonEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub root: Window,
    pub subwindow: Window,
    pub time: Time,
    pub x: c_int,
    pub y: c_int,
    pub x_root: c_int,
    pub y_root: c_int,
    pub state: c_uint,
    pub button: c_uint,
    pub same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XMotionEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub root: Window,
    pub subwindow: Window,
    pub time: Time,
    pub x: c_int,
    pub y: c_int,
    pub x_root: c_int,
    pub y_root: c_int,
    pub state: c_uint,
    pub is_hint: c_char,
    pub same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XConfigureEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub event: Window,
    pub window: Window,
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
    pub border_width: c_int,
    pub above: Window,
    pub override_redirect: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XClientMessageEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub message_type: Atom,
    pub format: c_int,
    pub data: [c_long; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XExposeEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
    pub count: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XFocusChangeEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub mode: c_int,
    pub detail: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XSelectionRequestEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub owner: Window,
    pub requestor: Window,
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
    pub time: Time,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XSelectionEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub requestor: Window,
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
    pub time: Time,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XSelectionClearEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub selection: Atom,
    pub time: Time,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XAspect {
    pub x: c_int,
    pub y: c_int,
}

/// ICCCM `XSizeHints`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XSizeHints {
    pub flags: c_long,
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
    pub min_width: c_int,
    pub min_height: c_int,
    pub max_width: c_int,
    pub max_height: c_int,
    pub width_inc: c_int,
    pub height_inc: c_int,
    pub min_aspect: XAspect,
    pub max_aspect: XAspect,
    pub base_width: c_int,
    pub base_height: c_int,
    pub win_gravity: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct XPropertyEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub window: Window,
    pub atom: Atom,
    pub time: Time,
    pub state: c_int,
}

/// `XGenericEventCookie` (`GenericEvent`, used by XInput2).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct XGenericEventCookie {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub extension: c_int,
    pub evtype: c_int,
    pub cookie: c_uint,
    pub data: *mut c_void,
}

#[repr(C)]
pub union XEvent {
    pub type_: c_int,
    pub xkey: XKeyEvent,
    pub xbutton: XButtonEvent,
    pub xmotion: XMotionEvent,
    pub xproperty: XPropertyEvent,
    pub xcookie: XGenericEventCookie,
    pub xconfigure: XConfigureEvent,
    pub xclient: XClientMessageEvent,
    pub xexpose: XExposeEvent,
    pub xfocus: XFocusChangeEvent,
    pub xselectionrequest: XSelectionRequestEvent,
    pub xselection: XSelectionEvent,
    pub xselectionclear: XSelectionClearEvent,
    pub pad: [c_long; 24],
}

#[repr(C)]
pub struct XImage {
    pub width: c_int,
    pub height: c_int,
    pub xoffset: c_int,
    pub format: c_int,
    pub data: *mut c_char,
    pub byte_order: c_int,
    pub bitmap_unit: c_int,
    pub bitmap_bit_order: c_int,
    pub bitmap_pad: c_int,
    pub depth: c_int,
    pub bytes_per_line: c_int,
    pub bits_per_pixel: c_int,
    pub red_mask: c_ulong,
    pub green_mask: c_ulong,
    pub blue_mask: c_ulong,
    pub obdata: *mut c_void,
    pub f: *mut c_void,
}

#[link(name = "X11")]
unsafe extern "C" {
    pub fn XOpenDisplay(display_name: *const c_char) -> *mut Display;
    pub fn XCloseDisplay(display: *mut Display) -> c_int;
    pub fn XDefaultScreen(display: *mut Display) -> c_int;
    pub fn XRootWindow(display: *mut Display, screen_number: c_int) -> Window;
    pub fn XDefaultVisual(display: *mut Display, screen_number: c_int) -> *mut Visual;
    pub fn XDefaultDepth(display: *mut Display, screen_number: c_int) -> c_int;
    pub fn XDefaultColormap(display: *mut Display, screen_number: c_int) -> Colormap;
    pub fn XBlackPixel(display: *mut Display, screen_number: c_int) -> c_ulong;
    pub fn XWhitePixel(display: *mut Display, screen_number: c_int) -> c_ulong;
    pub fn XCreateColormap(
        display: *mut Display,
        window: Window,
        visual: *mut Visual,
        alloc: c_int,
    ) -> Colormap;
    pub fn XCreateWindow(
        display: *mut Display,
        parent: Window,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        depth: c_int,
        class: c_uint,
        visual: *mut Visual,
        valuemask: c_ulong,
        attributes: *mut XSetWindowAttributes,
    ) -> Window;
    pub fn XMapWindow(display: *mut Display, window: Window) -> c_int;
    pub fn XDestroyWindow(display: *mut Display, window: Window) -> c_int;
    pub fn XStoreName(display: *mut Display, window: Window, window_name: *const c_char) -> c_int;
    pub fn XFlush(display: *mut Display) -> c_int;
    pub fn XSync(display: *mut Display, discard: c_int) -> c_int;
    pub fn XPending(display: *mut Display) -> c_int;
    pub fn XNextEvent(display: *mut Display, event_return: *mut XEvent) -> c_int;
    pub fn XPeekEvent(display: *mut Display, event_return: *mut XEvent) -> c_int;
    pub fn XInternAtom(
        display: *mut Display,
        atom_name: *const c_char,
        only_if_exists: c_int,
    ) -> Atom;
    pub fn XSetWMProtocols(
        display: *mut Display,
        window: Window,
        protocols: *mut Atom,
        count: c_int,
    ) -> c_int;
    pub fn XCreateGC(
        display: *mut Display,
        drawable: Drawable,
        valuemask: c_ulong,
        values: *mut c_void,
    ) -> GC;
    pub fn XFreeGC(display: *mut Display, gc: GC) -> c_int;
    pub fn XPutImage(
        display: *mut Display,
        drawable: Drawable,
        gc: GC,
        image: *mut XImage,
        src_x: c_int,
        src_y: c_int,
        dest_x: c_int,
        dest_y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    pub fn XCreateImage(
        display: *mut Display,
        visual: *mut Visual,
        depth: c_uint,
        format: c_int,
        offset: c_int,
        data: *mut c_char,
        width: c_uint,
        height: c_uint,
        bitmap_pad: c_int,
        bytes_per_line: c_int,
    ) -> *mut XImage;
    pub fn XDestroyImage(image: *mut XImage) -> c_int;
    pub fn XSelectInput(display: *mut Display, window: Window, event_mask: c_long) -> c_int;
    pub fn XLookupString(
        event_struct: *mut XKeyEvent,
        buffer_return: *mut c_char,
        bytes_buffer: c_int,
        keysym_return: *mut KeySym,
        status_in_out: *mut c_void,
    ) -> c_int;
    pub fn XResizeWindow(
        display: *mut Display,
        window: Window,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    pub fn XConnectionNumber(display: *mut Display) -> c_int;
    pub fn XCreateSimpleWindow(
        display: *mut Display,
        parent: Window,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> Window;
    pub fn XCreateFontCursor(display: *mut Display, shape: c_uint) -> XCursor;
    pub fn XDefineCursor(display: *mut Display, window: Window, cursor: XCursor) -> c_int;
    pub fn XFreeCursor(display: *mut Display, cursor: XCursor) -> c_int;
    pub fn XSetSelectionOwner(
        display: *mut Display,
        selection: Atom,
        owner: Window,
        time: Time,
    ) -> c_int;
    pub fn XGetSelectionOwner(display: *mut Display, selection: Atom) -> Window;
    pub fn XConvertSelection(
        display: *mut Display,
        selection: Atom,
        target: Atom,
        property: Atom,
        requestor: Window,
        time: Time,
    ) -> c_int;
    pub fn XSendEvent(
        display: *mut Display,
        window: Window,
        propagate: c_int,
        event_mask: c_long,
        event_send: *mut XEvent,
    ) -> c_int;
    pub fn XChangeProperty(
        display: *mut Display,
        window: Window,
        property: Atom,
        type_: Atom,
        format: c_int,
        mode: c_int,
        data: *const u8,
        nelements: c_int,
    ) -> c_int;
    pub fn XGetWindowProperty(
        display: *mut Display,
        window: Window,
        property: Atom,
        long_offset: c_long,
        long_length: c_long,
        delete: c_int,
        req_type: Atom,
        actual_type_return: *mut Atom,
        actual_format_return: *mut c_int,
        nitems_return: *mut c_ulong,
        bytes_after_return: *mut c_ulong,
        prop_return: *mut *mut u8,
    ) -> c_int;
    pub fn XDeleteProperty(display: *mut Display, window: Window, property: Atom) -> c_int;
    pub fn XFree(data: *mut c_void) -> c_int;
    pub fn XSetWMNormalHints(display: *mut Display, window: Window, hints: *mut XSizeHints);
    pub fn XResourceManagerString(display: *mut Display) -> *mut c_char;
    pub fn XMoveWindow(display: *mut Display, window: Window, x: c_int, y: c_int) -> c_int;
    pub fn XQueryExtension(
        display: *mut Display,
        name: *const c_char,
        major_opcode_return: *mut c_int,
        first_event_return: *mut c_int,
        first_error_return: *mut c_int,
    ) -> c_int;
    pub fn XGetEventData(display: *mut Display, cookie: *mut XGenericEventCookie) -> c_int;
    pub fn XFreeEventData(display: *mut Display, cookie: *mut XGenericEventCookie);
    pub fn XQueryPointer(
        display: *mut Display,
        window: Window,
        root_return: *mut Window,
        child_return: *mut Window,
        root_x_return: *mut c_int,
        root_y_return: *mut c_int,
        win_x_return: *mut c_int,
        win_y_return: *mut c_int,
        mask_return: *mut c_uint,
    ) -> c_int;
    pub fn XSetErrorHandler(
        handler: Option<unsafe extern "C" fn(*mut Display, *mut c_void) -> c_int>,
    ) -> Option<unsafe extern "C" fn(*mut Display, *mut c_void) -> c_int>;
    pub fn XWarpPointer(
        display: *mut Display,
        src_w: Window,
        dest_w: Window,
        src_x: c_int,
        src_y: c_int,
        src_width: c_uint,
        src_height: c_uint,
        dest_x: c_int,
        dest_y: c_int,
    ) -> c_int;
}

// `_MOTIF_WM_HINTS` (Motif window-manager hints; honored by essentially every WM).
/// `flags` bit: the `decorations` field is valid.
pub const MWM_HINTS_DECORATIONS: c_long = 1 << 1;

// KeySyms
pub const XK_BackSpace: KeySym = 0xff08;
pub const XK_Tab: KeySym = 0xff09;
pub const XK_Return: KeySym = 0xff0d;
pub const XK_Escape: KeySym = 0xff1b;
pub const XK_Delete: KeySym = 0xffff;
pub const XK_Home: KeySym = 0xff50;
pub const XK_Left: KeySym = 0xff51;
pub const XK_Up: KeySym = 0xff52;
pub const XK_Right: KeySym = 0xff53;
pub const XK_Down: KeySym = 0xff54;
pub const XK_Page_Up: KeySym = 0xff55;
pub const XK_Page_Down: KeySym = 0xff56;
pub const XK_End: KeySym = 0xff57;
pub const XK_space: KeySym = 0x20;
pub const XK_Shift_L: KeySym = 0xffe1;
pub const XK_Shift_R: KeySym = 0xffe2;
pub const XK_Control_L: KeySym = 0xffe3;
pub const XK_Control_R: KeySym = 0xffe4;
pub const XK_Alt_L: KeySym = 0xffe9;
pub const XK_Alt_R: KeySym = 0xffea;
pub const XK_Meta_L: KeySym = 0xffe7;
pub const XK_Meta_R: KeySym = 0xffe8;
pub const XK_F1: KeySym = 0xffbe;

pub const ShiftMask: c_uint = 1 << 0;
pub const LockMask: c_uint = 1 << 1;
pub const ControlMask: c_uint = 1 << 2;
pub const Mod1Mask: c_uint = 1 << 3;
pub const Mod4Mask: c_uint = 1 << 6;

// ---------------------------------------------------------------------------
// Selection / Xdnd helpers.
// ---------------------------------------------------------------------------

/// Predefined `PRIMARY` selection atom.
pub const XA_PRIMARY: Atom = 1;
pub const NoEventMask: c_long = 0;

unsafe extern "C" {
    pub fn XTranslateCoordinates(
        display: *mut Display,
        src_w: Window,
        dest_w: Window,
        src_x: c_int,
        src_y: c_int,
        dest_x_return: *mut c_int,
        dest_y_return: *mut c_int,
        child_return: *mut Window,
    ) -> c_int;
}

// ---------------------------------------------------------------------------
// XIM (X Input Method)
// ---------------------------------------------------------------------------

pub type XIM = *mut c_void;
pub type XIC = *mut c_void;
pub type XPointer = *mut c_char;
pub type XVaNestedList = *mut c_void;
pub type XFontSet = *mut c_void;

pub const XIMPreeditArea: c_ulong = 0x0001;
pub const XIMPreeditCallbacks: c_ulong = 0x0002;
pub const XIMPreeditPosition: c_ulong = 0x0004;
pub const XIMPreeditNothing: c_ulong = 0x0008;
pub const XIMPreeditNone: c_ulong = 0x0010;
pub const XIMStatusArea: c_ulong = 0x0100;
pub const XIMStatusCallbacks: c_ulong = 0x0200;
pub const XIMStatusNothing: c_ulong = 0x0400;
pub const XIMStatusNone: c_ulong = 0x0800;

// `Xutf8LookupString` status values.
pub const XBufferOverflow: c_int = -1;
pub const XLookupNone: c_int = 1;
pub const XLookupChars: c_int = 2;
pub const XLookupKeySym: c_int = 3;
pub const XLookupBoth: c_int = 4;

pub const XNInputStyle: &[u8] = b"inputStyle\0";
pub const XNClientWindow: &[u8] = b"clientWindow\0";
pub const XNFocusWindow: &[u8] = b"focusWindow\0";
pub const XNPreeditAttributes: &[u8] = b"preeditAttributes\0";
pub const XNSpotLocation: &[u8] = b"spotLocation\0";
pub const XNFontSet: &[u8] = b"fontSet\0";
pub const XNFilterEvents: &[u8] = b"filterEvents\0";
pub const XNQueryInputStyle: &[u8] = b"queryInputStyle\0";
pub const XNPreeditStartCallback: &[u8] = b"preeditStartCallback\0";
pub const XNPreeditDoneCallback: &[u8] = b"preeditDoneCallback\0";
pub const XNPreeditDrawCallback: &[u8] = b"preeditDrawCallback\0";
pub const XNPreeditCaretCallback: &[u8] = b"preeditCaretCallback\0";

#[repr(C)]
pub struct XIMStyles {
    pub count_styles: u16,
    pub supported_styles: *mut c_ulong,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XPoint {
    pub x: i16,
    pub y: i16,
}

/// `XIMCallback`: `callback` is `extern "C" fn(XIC, XPointer, XPointer)` (the start callback returns `int`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct XIMCallback {
    pub client_data: XPointer,
    pub callback: *const c_void,
}

#[repr(C)]
pub struct XIMText {
    pub length: u16,
    pub feedback: *mut c_ulong,
    pub encoding_is_wchar: c_int,
    /// Union of `char *multi_byte` / `wchar_t *wide_char`.
    pub string: *mut c_void,
}

#[repr(C)]
pub struct XIMPreeditDrawCallbackStruct {
    pub caret: c_int,
    pub chg_first: c_int,
    pub chg_length: c_int,
    pub text: *mut XIMText,
}

#[link(name = "X11")]
unsafe extern "C" {
    pub fn XSupportsLocale() -> c_int;
    pub fn XSetLocaleModifiers(modifiers: *const c_char) -> *mut c_char;
    pub fn XOpenIM(
        display: *mut Display,
        rdb: *mut c_void,
        res_name: *mut c_char,
        res_class: *mut c_char,
    ) -> XIM;
    pub fn XCloseIM(im: XIM) -> c_int;
    pub fn XGetIMValues(im: XIM, ...) -> *mut c_char;
    pub fn XCreateIC(im: XIM, ...) -> XIC;
    pub fn XDestroyIC(ic: XIC);
    pub fn XSetICValues(ic: XIC, ...) -> *mut c_char;
    pub fn XGetICValues(ic: XIC, ...) -> *mut c_char;
    pub fn XSetICFocus(ic: XIC);
    pub fn XUnsetICFocus(ic: XIC);
    pub fn XFilterEvent(event: *mut XEvent, window: Window) -> c_int;
    pub fn Xutf8LookupString(
        ic: XIC,
        event: *mut XKeyEvent,
        buffer_return: *mut c_char,
        bytes_buffer: c_int,
        keysym_return: *mut KeySym,
        status_return: *mut c_int,
    ) -> c_int;
    pub fn XVaCreateNestedList(unused: c_int, ...) -> XVaNestedList;
    pub fn XCreateFontSet(
        display: *mut Display,
        base_font_name_list: *const c_char,
        missing_charset_list_return: *mut *mut *mut c_char,
        missing_charset_count_return: *mut c_int,
        def_string_return: *mut *mut c_char,
    ) -> XFontSet;
    pub fn XFreeFontSet(display: *mut Display, font_set: XFontSet);
    pub fn XFreeStringList(list: *mut *mut c_char);
}

unsafe extern "C" {
    /// libc `setlocale` (needed so Xlib can pick the locale input method).
    pub fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
}
/// glibc `LC_CTYPE`.
pub const LC_CTYPE: c_int = 0;

unsafe extern "C" {
    pub fn XKeysymToKeycode(display: *mut Display, keysym: KeySym) -> KeyCode;
}
