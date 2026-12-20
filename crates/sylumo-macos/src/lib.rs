//! macOS AppKit platform (a custom `NSView` plus CoreGraphics present).
//!
//! This crate compiles to an empty library on non-Apple targets so the workspace can be checked on Linux.
//!
//! Talks to AppKit and CoreGraphics through Objective-C FFI; Cargo `[dependencies]` is empty.
//!
//! Capabilities: multiple windows (events are tagged with the owning window),
//! `NSTextInputClient` IME (marked text -> [`Event::ImePreedit`], committed text -> [`Event::ImeCommit`]),
//! `NSPasteboard` text clipboard, `NSOpenPanel` (files and, with `canChooseDirectories`, folders) / `NSSavePanel`,
//! `NSDraggingDestination` file / text drops ([`Event::DragEnter`] / `DragOver` / `DragLeave` / `Drop`),
//! Retina `backingScaleFactor`, and dark-mode detection via `AppleInterfaceStyle`.
//!
//! Verification status: this module type-checks for `aarch64-apple-darwin` (`cargo check --target aarch64-apple-darwin`),
//! but was **not run** on a Mac.

#![cfg(target_os = "macos")]
#![allow(
    non_upper_case_globals,
    unsafe_op_in_unsafe_fn,
    clashing_extern_declarations
)]

mod ffi;

use ffi::*;
use std::collections::VecDeque;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Point, Scale, Size};
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{Event, KeyCode, Modifiers, MouseButton};

/// Address as a key for associated view state (the address itself is the unique key; the value is never read).
static VIEW_STATE_KEY_ANCHOR: u8 = 0;
static DELEGATE_PLATFORM_KEY_ANCHOR: u8 = 0;
static INIT_VIEW_CLASS: Once = Once::new();
/// Registered class pointers, stored as `usize` so the statics are `Send`.
static SYLUMO_VIEW_CLASS: Mutex<Option<usize>> = Mutex::new(None);
static SYLUMO_DELEGATE_CLASS: Mutex<Option<usize>> = Mutex::new(None);
static SYLUMO_VIEW: &[u8] = b"sylumoContentView\0";
static SYLUMO_DELEGATE: &[u8] = b"sylumoWindowDelegate\0";

fn view_state_key() -> *const c_void {
    &VIEW_STATE_KEY_ANCHOR as *const u8 as *const c_void
}

fn delegate_platform_key() -> *const c_void {
    &DELEGATE_PLATFORM_KEY_ANCHOR as *const u8 as *const c_void
}

fn sel(name: &[u8]) -> Sel {
    // Safety: NUL-terminated UTF-8 selector.
    unsafe { sel_registerName(name.as_ptr()) }
}

fn class(name: &[u8]) -> Class {
    // Safety: NUL-terminated class name.
    unsafe { objc_getClass(name.as_ptr()) }
}

struct ViewState {
    handle: WindowHandle,
    platform: *mut MacosPlatform,
    width: u32,
    height: u32,
    /// Last presented RGBA image and its size.
    pixels: Vec<u8>,
    img_w: u32,
    img_h: u32,
    /// IME: text currently being composed (marked text).
    marked: String,
    /// IME: caret anchor in view coordinates (set by the focused widget).
    ime_pos: Point,
    /// A drag with usable content is over the view (`draggingEntered:` accepted it); drives `DragOver` / `DragLeave` events.
    drag_active: bool,
}

struct MacWindow {
    handle: WindowHandle,
    window: Id,
    view: Id,
    width: u32,
    height: u32,
}

pub struct MacosPlatform {
    app: Id,
    windows: Vec<MacWindow>,
    next_id: u64,
    pending: VecDeque<(Option<WindowHandle>, Event)>,
}

// ----- Extra `objc_msgSend` signatures -----

#[link(name = "objc", kind = "framework")]
unsafe extern "C-unwind" {
    #[link_name = "objc_msgSend"]
    fn msg_send_void_isize(receiver: Id, sel: Sel, arg: isize);

    #[link_name = "objc_msgSend"]
    fn msg_send_f64(receiver: Id, sel: Sel) -> c_double;

    #[link_name = "objc_msgSend"]
    fn msg_send_id_u64(receiver: Id, sel: Sel, arg: u64) -> Id;

    #[link_name = "objc_msgSend"]
    fn msg_send_id_rect(receiver: Id, sel: Sel, rect: NSRect) -> Id;

    #[link_name = "objc_msgSend"]
    fn msg_send_id_u64_rect_bool(
        receiver: Id,
        sel: Sel,
        rect: NSRect,
        style: u64,
        backing: u64,
        defer: bool,
    ) -> Id;

    #[link_name = "objc_msgSend"]
    fn msg_send_void_nssize(receiver: Id, sel: Sel, size: NSSize);

    #[link_name = "objc_msgSend"]
    fn msg_send_point_point_id(receiver: Id, sel: Sel, point: NSPoint, view: Id) -> NSPoint;

    /// `-[NSView bounds]`: returning a 32-byte struct (`_stret` on x86_64).
    #[cfg_attr(target_arch = "x86_64", link_name = "objc_msgSend_stret")]
    #[cfg_attr(not(target_arch = "x86_64"), link_name = "objc_msgSend")]
    fn msg_send_nsrect(receiver: Id, sel: Sel) -> NSRect;
}

/// Autoreleased `NSString` from UTF-8 (copied and NUL-terminated).
unsafe fn nsstring(s: &str) -> Id {
    // Interior NULs cannot be represented; drop them.
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    msg_send_id_id(
        class(b"NSString\0"),
        sel(b"stringWithUTF8String:\0"),
        c.as_ptr() as Id,
    )
}

/// Reads an `NSString` (or `NSAttributedString`) as a Rust `String`.
unsafe fn ns_to_string(mut obj: Id) -> String {
    if obj.is_null() {
        return String::new();
    }
    let attributed = class(b"NSAttributedString\0");
    if msg_send_bool_id(obj, sel(b"isKindOfClass:\0"), attributed) {
        obj = msg_send_id(obj, sel(b"string\0"));
        if obj.is_null() {
            return String::new();
        }
    }
    let cstr = msg_send_id(obj, sel(b"UTF8String\0"));
    if cstr.is_null() {
        return String::new();
    }
    CStr::from_ptr(cstr as *const c_char)
        .to_string_lossy()
        .into_owned()
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Registers one Objective-C method on `cls`.
unsafe fn add_method(cls: Class, name: &[u8], imp: usize, types: &[u8]) {
    class_addMethod(cls, sel(name), imp, types.as_ptr());
}

impl MacosPlatform {
    fn register_view_class() {
        INIT_VIEW_CLASS.call_once(|| {
            let nsview = class(b"NSView\0");
            // Safety: the runtime allocates a new subclass.
            let content_cls = unsafe { objc_allocateClassPair(nsview, SYLUMO_VIEW.as_ptr(), 0) };
            if content_cls.is_null() {
                return;
            }
            unsafe {
                add_method(
                    content_cls,
                    b"drawRect:\0",
                    draw_rect as *const () as usize,
                    b"v@:{CGRect={CGPoint=dd}{CGSize=dd}}\0",
                );
                for (name, imp) in [
                    (&b"mouseMoved:\0"[..], mouse_moved as *const () as usize),
                    (b"mouseDragged:\0", mouse_moved as *const () as usize),
                    (b"rightMouseDragged:\0", mouse_moved as *const () as usize),
                    (b"otherMouseDragged:\0", mouse_moved as *const () as usize),
                    (b"mouseDown:\0", mouse_down as *const () as usize),
                    (b"mouseUp:\0", mouse_up as *const () as usize),
                    (b"rightMouseDown:\0", right_mouse_down as *const () as usize),
                    (b"rightMouseUp:\0", right_mouse_up as *const () as usize),
                    (b"otherMouseDown:\0", other_mouse_down as *const () as usize),
                    (b"otherMouseUp:\0", other_mouse_up as *const () as usize),
                    (b"scrollWheel:\0", scroll_wheel as *const () as usize),
                    (b"keyDown:\0", key_down as *const () as usize),
                    (b"keyUp:\0", key_up as *const () as usize),
                ] {
                    add_method(content_cls, name, imp, b"v@:@\0");
                }
                add_method(
                    content_cls,
                    b"acceptsFirstResponder\0",
                    accepts_first_responder as *const () as usize,
                    b"B@:\0",
                );
                add_method(
                    content_cls,
                    b"isFlipped\0",
                    is_flipped as *const () as usize,
                    b"B@:\0",
                );
                add_method(
                    content_cls,
                    b"acceptsFirstMouse:\0",
                    accepts_first_mouse as *const () as usize,
                    b"B@:@\0",
                );

                // NSTextInputClient (IME).
                add_method(
                    content_cls,
                    b"insertText:replacementRange:\0",
                    insert_text as *const () as usize,
                    b"v@:@{_NSRange=QQ}\0",
                );
                add_method(
                    content_cls,
                    b"setMarkedText:selectedRange:replacementRange:\0",
                    set_marked_text as *const () as usize,
                    b"v@:@{_NSRange=QQ}{_NSRange=QQ}\0",
                );
                add_method(
                    content_cls,
                    b"unmarkText\0",
                    unmark_text as *const () as usize,
                    b"v@:\0",
                );
                add_method(
                    content_cls,
                    b"hasMarkedText\0",
                    has_marked_text as *const () as usize,
                    b"B@:\0",
                );
                add_method(
                    content_cls,
                    b"markedRange\0",
                    marked_range as *const () as usize,
                    b"{_NSRange=QQ}@:\0",
                );
                add_method(
                    content_cls,
                    b"selectedRange\0",
                    selected_range as *const () as usize,
                    b"{_NSRange=QQ}@:\0",
                );
                add_method(
                    content_cls,
                    b"attributedSubstringForProposedRange:actualRange:\0",
                    attributed_substring as *const () as usize,
                    b"@@:{_NSRange=QQ}^{_NSRange=QQ}\0",
                );
                add_method(
                    content_cls,
                    b"validAttributesForMarkedText\0",
                    valid_attributes as *const () as usize,
                    b"@@:\0",
                );
                add_method(
                    content_cls,
                    b"firstRectForCharacterRange:actualRange:\0",
                    first_rect as *const () as usize,
                    b"{CGRect={CGPoint=dd}{CGSize=dd}}@:{_NSRange=QQ}^{_NSRange=QQ}\0",
                );
                add_method(
                    content_cls,
                    b"characterIndexForPoint:\0",
                    character_index_for_point as *const () as usize,
                    b"Q@:{CGPoint=dd}\0",
                );
                add_method(
                    content_cls,
                    b"doCommandBySelector:\0",
                    do_command as *const () as usize,
                    b"v@::\0",
                );
                // NSDraggingDestination (file / text drops).
                add_method(
                    content_cls,
                    b"draggingEntered:\0",
                    dragging_entered as *const () as usize,
                    b"Q@:@\0",
                );
                add_method(
                    content_cls,
                    b"draggingUpdated:\0",
                    dragging_updated as *const () as usize,
                    b"Q@:@\0",
                );
                add_method(
                    content_cls,
                    b"draggingExited:\0",
                    dragging_exited as *const () as usize,
                    b"v@:@\0",
                );
                add_method(
                    content_cls,
                    b"prepareForDragOperation:\0",
                    prepare_for_drag as *const () as usize,
                    b"B@:@\0",
                );
                add_method(
                    content_cls,
                    b"performDragOperation:\0",
                    perform_drag as *const () as usize,
                    b"B@:@\0",
                );
                let proto = objc_getProtocol(b"NSTextInputClient\0".as_ptr());
                if !proto.is_null() {
                    class_addProtocol(content_cls, proto);
                }
                objc_registerClassPair(content_cls);
            }
            if let Ok(mut g) = SYLUMO_VIEW_CLASS.lock() {
                *g = Some(content_cls as usize);
            }

            let nsobj = class(b"NSObject\0");
            let del = unsafe { objc_allocateClassPair(nsobj, SYLUMO_DELEGATE.as_ptr(), 0) };
            if !del.is_null() {
                unsafe {
                    for (name, imp) in [
                        (
                            &b"windowWillClose:\0"[..],
                            window_will_close as *const () as usize,
                        ),
                        (
                            b"windowDidResize:\0",
                            window_did_resize as *const () as usize,
                        ),
                        (
                            b"windowDidBecomeKey:\0",
                            window_did_become_key as *const () as usize,
                        ),
                        (
                            b"windowDidResignKey:\0",
                            window_did_resign_key as *const () as usize,
                        ),
                        (
                            b"windowDidChangeBackingProperties:\0",
                            window_did_change_backing as *const () as usize,
                        ),
                    ] {
                        add_method(del, name, imp, b"v@:@\0");
                    }
                    objc_registerClassPair(del);
                }
                if let Ok(mut g) = SYLUMO_DELEGATE_CLASS.lock() {
                    *g = Some(del as usize);
                }
            }
        });
    }

    /// Connects to AppKit (the shared `NSApplication`).
    pub fn new() -> Result<Self> {
        Self::register_view_class();
        let app_cls = class(b"NSApplication\0");
        // Safety: standard access to the shared application.
        let app = unsafe { msg_send_id(app_cls, sel(b"sharedApplication\0")) };
        if app.is_null() {
            return Err(SylumoError::Platform("NSApplication unavailable".into()));
        }
        unsafe {
            msg_send_void_isize(
                app,
                sel(b"setActivationPolicy:\0"),
                NSApplicationActivationPolicyRegular,
            );
            msg_send_void(app, sel(b"finishLaunching\0"));
        }
        Ok(Self {
            app,
            windows: Vec::new(),
            next_id: 1,
            pending: VecDeque::new(),
        })
    }

    fn find(&self, handle: WindowHandle) -> Option<&MacWindow> {
        self.windows.iter().find(|w| w.handle == handle)
    }

    fn find_mut(&mut self, handle: WindowHandle) -> Option<&mut MacWindow> {
        self.windows.iter_mut().find(|w| w.handle == handle)
    }

    fn find_by_nswindow_mut(&mut self, window: Id) -> Option<&mut MacWindow> {
        self.windows.iter_mut().find(|w| w.window == window)
    }

    fn view_state(view: Id) -> Option<&'static mut ViewState> {
        // Safety: the pointer is stored when the view is set up and lives until the view is destroyed.
        let raw = unsafe { objc_getAssociatedObject(view, view_state_key()) };
        if raw.is_null() {
            return None;
        }
        Some(unsafe { &mut *(raw as *mut ViewState) })
    }

    fn set_view_state(view: Id, state: Box<ViewState>) {
        let ptr = Box::into_raw(state);
        unsafe {
            objc_setAssociatedObject(view, view_state_key(), ptr as Id, OBJC_ASSOCIATION_ASSIGN);
        }
    }

    fn clear_view_state(view: Id) {
        if let Some(state) = Self::view_state(view) {
            let ptr = state as *mut ViewState;
            unsafe {
                drop(Box::from_raw(ptr));
                objc_setAssociatedObject(
                    view,
                    view_state_key(),
                    ptr::null_mut(),
                    OBJC_ASSOCIATION_ASSIGN,
                );
            }
        }
    }

    /// Queues an event for a window (`None` = unknown / focused window).
    fn push(platform: *mut MacosPlatform, window: Option<WindowHandle>, event: Event) {
        if platform.is_null() {
            return;
        }
        // Safety: AppKit callbacks run on the platform thread.
        unsafe { (*platform).pending.push_back((window, event)) };
    }

    fn modifiers_from_event(event: Id) -> Modifiers {
        unsafe {
            let flags = msg_send_u64(event, sel(b"modifierFlags\0"));
            Modifiers {
                shift: flags & (1 << 17) != 0,
                ctrl: flags & (1 << 18) != 0,
                alt: flags & (1 << 19) != 0,
                meta: flags & (1 << 20) != 0,
            }
        }
    }

    fn map_key(event: Id) -> KeyCode {
        unsafe {
            let key_code = msg_send_u64(event, sel(b"keyCode\0"));
            match key_code {
                53 => KeyCode::Escape,
                36 => KeyCode::Enter,
                48 => KeyCode::Tab,
                51 => KeyCode::Backspace,
                117 => KeyCode::Delete,
                123 => KeyCode::Left,
                124 => KeyCode::Right,
                125 => KeyCode::Down,
                126 => KeyCode::Up,
                115 => KeyCode::Home,
                119 => KeyCode::End,
                116 => KeyCode::PageUp,
                121 => KeyCode::PageDown,
                49 => KeyCode::Space,
                c if (122..=131).contains(&c) => KeyCode::F((c - 121) as u8),
                _ => {
                    let txt =
                        ns_to_string(msg_send_id(event, sel(b"charactersIgnoringModifiers\0")));
                    match txt.chars().next() {
                        Some(ch) => KeyCode::Char(ch.to_ascii_lowercase()),
                        None => KeyCode::Unknown,
                    }
                }
            }
        }
    }

    /// Fetches and handles at most one AppKit event, waiting up to `wait_secs` (0 = do not wait).
    fn pump_events(&mut self, wait_secs: f64) {
        let until = unsafe {
            let date_cls = class(b"NSDate\0");
            if wait_secs <= 0.0 {
                msg_send_id(date_cls, sel(b"distantPast\0"))
            } else if wait_secs.is_infinite() {
                msg_send_id(date_cls, sel(b"distantFuture\0"))
            } else {
                msg_send_id_f64(date_cls, sel(b"dateWithTimeIntervalSinceNow:\0"), wait_secs)
            }
        };
        // `NSDefaultRunLoopMode` is the string "kCFRunLoopDefaultMode".
        let mode = unsafe { nsstring("kCFRunLoopDefaultMode") };
        // Safety: standard fetch of `[NSApp nextEventMatchingMask:...]`.
        let event = unsafe {
            msg_send_id_u64_id_id(
                self.app,
                sel(b"nextEventMatchingMask:untilDate:inMode:dequeue:\0"),
                NSEventMaskAny,
                until,
                mode,
                true,
            )
        };
        if event.is_null() {
            return;
        }
        unsafe {
            msg_send_void_event(self.app, sel(b"sendEvent:\0"), event);
            msg_send_void(self.app, sel(b"updateWindows\0"));
        }
    }

    /// Shows `NSOpenPanel` / `NSSavePanel` modally. `folders`: an open panel that chooses a directory (`canChooseDirectories`, no files).
    fn run_panel(&mut self, save: bool, folders: bool, suggested: &str) -> Option<PathBuf> {
        unsafe {
            let panel = if save {
                msg_send_id(class(b"NSSavePanel\0"), sel(b"savePanel\0"))
            } else {
                msg_send_id(class(b"NSOpenPanel\0"), sel(b"openPanel\0"))
            };
            if panel.is_null() {
                return None;
            }
            if save && !suggested.is_empty() {
                msg_send_void_id(
                    panel,
                    sel(b"setNameFieldStringValue:\0"),
                    nsstring(suggested),
                );
            }
            if folders && !save {
                msg_send_void_bool(panel, sel(b"setCanChooseDirectories:\0"), true);
                msg_send_void_bool(panel, sel(b"setCanChooseFiles:\0"), false);
                msg_send_void_bool(panel, sel(b"setAllowsMultipleSelection:\0"), false);
                msg_send_void_bool(panel, sel(b"setCanCreateDirectories:\0"), true);
            }
            // NSModalResponseOK == 1 (NSModalResponseCancel == 0).
            if msg_send_isize(panel, sel(b"runModal\0")) != 1 {
                return None;
            }
            let url = msg_send_id(panel, sel(b"URL\0"));
            if url.is_null() {
                return None;
            }
            let path = ns_to_string(msg_send_id(url, sel(b"path\0")));
            (!path.is_empty()).then(|| PathBuf::from(path))
        }
    }
}

unsafe fn local_point(view: Id, event: Id) -> Point {
    let loc = msg_send_point(event, sel(b"locationInWindow\0"));
    let pt = msg_send_point_point_id(view, sel(b"convertPoint:fromView:\0"), loc, ptr::null_mut());
    Point::new(pt.x as f32, pt.y as f32)
}

unsafe extern "C-unwind" fn draw_rect(this: Id, _sel: Sel, _rect: NSRect) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let (w, h) = (state.img_w, state.img_h);
    if state.pixels.is_empty() || w == 0 || h == 0 {
        return;
    }
    let graphics = msg_send_id(class(b"NSGraphicsContext\0"), sel(b"currentContext\0"));
    if graphics.is_null() {
        return;
    }
    let cg_ctx = msg_send_id(graphics, sel(b"graphicsPort\0"));
    if cg_ctx.is_null() {
        return;
    }
    // Safety: `state.pixels` outlives this draw call (the provider is released below).
    let provider = CGDataProviderCreateWithData(
        ptr::null_mut(),
        state.pixels.as_ptr(),
        (w * h * 4) as usize,
        None,
    );
    if provider.is_null() {
        return;
    }
    let space = CGColorSpaceCreateDeviceRGB();
    let image = CGImageCreate(
        w as usize,
        h as usize,
        8,
        32,
        (w * 4) as usize,
        space,
        kCGImageAlphaPremultipliedLast,
        provider,
        ptr::null(),
        false,
        kCGRenderingIntentDefault,
    );
    if !image.is_null() {
        // The image is `size * backingScaleFactor` *pixels*; the destination is the view size in *points*, so Core Graphics maps it 1:1 onto the Retina buffer (no resampling at integer scales).
        let (pt_w, pt_h) = if state.width > 0 && state.height > 0 {
            (state.width as f64, state.height as f64)
        } else {
            (w as f64, h as f64)
        };
        let rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: pt_w,
                height: pt_h,
            },
        };
        // The view is flipped (origin at top-left, y down), but CGContextDrawImage assumes y up: flip locally so the image is not upside down.
        CGContextSaveGState(cg_ctx);
        CGContextTranslateCTM(cg_ctx, 0.0, pt_h);
        CGContextScaleCTM(cg_ctx, 1.0, -1.0);
        CGContextDrawImage(cg_ctx, rect, image);
        CGContextRestoreGState(cg_ctx);
        CGImageRelease(image);
    }
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
}

unsafe extern "C-unwind" fn mouse_moved(this: Id, _sel: Sel, event: Id) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::PointerMove {
            pos: local_point(this, event),
            modifiers: MacosPlatform::modifiers_from_event(event),
        },
    );
}

unsafe fn mouse_button(this: Id, event: Id, button: MouseButton, down: bool) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let pos = local_point(this, event);
    let modifiers = MacosPlatform::modifiers_from_event(event);
    let ev = if down {
        Event::PointerDown {
            pos,
            button,
            modifiers,
        }
    } else {
        Event::PointerUp {
            pos,
            button,
            modifiers,
        }
    };
    MacosPlatform::push(state.platform, Some(state.handle), ev);
}

unsafe extern "C-unwind" fn mouse_down(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, MouseButton::Left, true);
}

unsafe extern "C-unwind" fn mouse_up(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, MouseButton::Left, false);
}

unsafe extern "C-unwind" fn right_mouse_down(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, MouseButton::Right, true);
}

unsafe extern "C-unwind" fn right_mouse_up(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, MouseButton::Right, false);
}

unsafe fn other_button(event: Id) -> MouseButton {
    match msg_send_isize(event, sel(b"buttonNumber\0")) {
        2 => MouseButton::Middle,
        n => MouseButton::Other(n.clamp(0, 255) as u8),
    }
}

unsafe extern "C-unwind" fn other_mouse_down(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, other_button(event), true);
}

unsafe extern "C-unwind" fn other_mouse_up(this: Id, _sel: Sel, event: Id) {
    mouse_button(this, event, other_button(event), false);
}

unsafe extern "C-unwind" fn scroll_wheel(this: Id, _sel: Sel, event: Id) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let dy = msg_send_f64(event, sel(b"deltaY\0")) as f32 * 24.0;
    let dx = msg_send_f64(event, sel(b"deltaX\0")) as f32 * 24.0;
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::PointerScroll {
            pos: local_point(this, event),
            delta_x: dx,
            delta_y: dy,
            modifiers: MacosPlatform::modifiers_from_event(event),
        },
    );
}

unsafe extern "C-unwind" fn key_down(this: Id, _sel: Sel, event: Id) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let modifiers = MacosPlatform::modifiers_from_event(event);
    // While IME composition is in progress, the IME consumes the key (candidate selection, Enter to commit).
    if state.marked.is_empty() {
        let repeat = msg_send_u64(event, sel(b"isARepeat\0")) != 0;
        MacosPlatform::push(
            state.platform,
            Some(state.handle),
            Event::KeyDown {
                key: MacosPlatform::map_key(event),
                modifiers,
                repeat,
            },
        );
    }
    // Command shortcuts never produce text; everything else goes through the text input system so IME and dead keys work.
    // It calls back into `insert_text` / `set_marked_text` / `do_command`.
    if !modifiers.meta {
        let events = msg_send_id_id(class(b"NSArray\0"), sel(b"arrayWithObject:\0"), event);
        msg_send_void_id(this, sel(b"interpretKeyEvents:\0"), events);
    }
}

unsafe extern "C-unwind" fn key_up(this: Id, _sel: Sel, event: Id) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::KeyUp {
            key: MacosPlatform::map_key(event),
            modifiers: MacosPlatform::modifiers_from_event(event),
        },
    );
}

unsafe extern "C-unwind" fn accepts_first_responder(_this: Id, _sel: Sel) -> u8 {
    1
}

unsafe extern "C-unwind" fn accepts_first_mouse(_this: Id, _sel: Sel, _event: Id) -> u8 {
    1
}

unsafe extern "C-unwind" fn is_flipped(_this: Id, _sel: Sel) -> u8 {
    1
}

// ----- NSDraggingDestination -----

/// `NSPasteboardTypeFileURL`.
const PB_FILE_URL: &str = "public.file-url";
/// `NSPasteboardTypeString`.
const PB_TEXT: &str = "public.utf8-plain-text";
/// `NSDragOperationCopy`.
const NS_DRAG_OPERATION_COPY: u64 = 1;
const NS_DRAG_OPERATION_NONE: u64 = 0;

/// `(file paths, text)` on the drag pasteboard of `sender` (`id<NSDraggingInfo>`). Text is read only when there are no files.
unsafe fn drag_payload(sender: Id) -> (Vec<String>, String) {
    let pb = msg_send_id(sender, sel(b"draggingPasteboard\0"));
    if pb.is_null() {
        return (Vec::new(), String::new());
    }
    let mut paths = Vec::new();
    let items = msg_send_id(pb, sel(b"pasteboardItems\0"));
    if !items.is_null() {
        let n = msg_send_u64(items, sel(b"count\0"));
        for i in 0..n {
            let item = msg_send_id_u64(items, sel(b"objectAtIndex:\0"), i);
            if item.is_null() {
                continue;
            }
            // "file:///Users/me/a%20b.txt" -> NSURL -> decoded POSIX path.
            let url_str = msg_send_id_id(item, sel(b"stringForType:\0"), nsstring(PB_FILE_URL));
            if url_str.is_null() {
                continue;
            }
            let url = msg_send_id_id(class(b"NSURL\0"), sel(b"URLWithString:\0"), url_str);
            if url.is_null() {
                continue;
            }
            let path = ns_to_string(msg_send_id(url, sel(b"path\0")));
            if !path.is_empty() {
                paths.push(path);
            }
        }
    }
    if !paths.is_empty() {
        return (paths, String::new());
    }
    let text = msg_send_id_id(pb, sel(b"stringForType:\0"), nsstring(PB_TEXT));
    (paths, ns_to_string(text))
}

/// Cursor position of the drag session in (flipped) view space.
unsafe fn drag_point(view: Id, sender: Id) -> Point {
    let loc = msg_send_point(sender, sel(b"draggingLocation\0"));
    let pt = msg_send_point_point_id(view, sel(b"convertPoint:fromView:\0"), loc, ptr::null_mut());
    Point::new(pt.x as f32, pt.y as f32)
}

unsafe extern "C-unwind" fn dragging_entered(this: Id, _sel: Sel, sender: Id) -> u64 {
    let Some(state) = MacosPlatform::view_state(this) else {
        return NS_DRAG_OPERATION_NONE;
    };
    let (paths, text) = drag_payload(sender);
    if paths.is_empty() && text.is_empty() {
        state.drag_active = false;
        return NS_DRAG_OPERATION_NONE;
    }
    state.drag_active = true;
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::DragEnter {
            pos: drag_point(this, sender),
            paths,
            text,
        },
    );
    NS_DRAG_OPERATION_COPY
}

unsafe extern "C-unwind" fn dragging_updated(this: Id, _sel: Sel, sender: Id) -> u64 {
    let Some(state) = MacosPlatform::view_state(this) else {
        return NS_DRAG_OPERATION_NONE;
    };
    if !state.drag_active {
        return NS_DRAG_OPERATION_NONE;
    }
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::DragOver {
            pos: drag_point(this, sender),
        },
    );
    NS_DRAG_OPERATION_COPY
}

unsafe extern "C-unwind" fn dragging_exited(this: Id, _sel: Sel, _sender: Id) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    if std::mem::replace(&mut state.drag_active, false) {
        MacosPlatform::push(state.platform, Some(state.handle), Event::DragLeave);
    }
}

unsafe extern "C-unwind" fn prepare_for_drag(this: Id, _sel: Sel, _sender: Id) -> u8 {
    MacosPlatform::view_state(this).is_some_and(|s| s.drag_active) as u8
}

unsafe extern "C-unwind" fn perform_drag(this: Id, _sel: Sel, sender: Id) -> u8 {
    let Some(state) = MacosPlatform::view_state(this) else {
        return 0;
    };
    state.drag_active = false;
    let (paths, text) = drag_payload(sender);
    if paths.is_empty() && text.is_empty() {
        MacosPlatform::push(state.platform, Some(state.handle), Event::DragLeave);
        return 0;
    }
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::Drop {
            pos: drag_point(this, sender),
            paths,
            text,
        },
    );
    1
}

// ----- NSTextInputClient -----

unsafe extern "C-unwind" fn insert_text(this: Id, _sel: Sel, string: Id, _replace: NSRange) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let text = ns_to_string(string);
    let was_composing = !state.marked.is_empty();
    state.marked.clear();
    let (platform, handle) = (state.platform, Some(state.handle));
    if was_composing {
        MacosPlatform::push(
            platform,
            handle,
            Event::ImePreedit {
                text: String::new(),
            },
        );
        if !text.is_empty() {
            MacosPlatform::push(platform, handle, Event::ImeCommit { text });
        }
    } else {
        for ch in text.chars().filter(|c| !c.is_control()) {
            MacosPlatform::push(platform, handle, Event::TextInput { ch });
        }
    }
}

unsafe extern "C-unwind" fn set_marked_text(
    this: Id,
    _sel: Sel,
    string: Id,
    _selected: NSRange,
    _replace: NSRange,
) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    let text = ns_to_string(string);
    state.marked = text.clone();
    MacosPlatform::push(
        state.platform,
        Some(state.handle),
        Event::ImePreedit { text },
    );
}

unsafe extern "C-unwind" fn unmark_text(this: Id, _sel: Sel) {
    let Some(state) = MacosPlatform::view_state(this) else {
        return;
    };
    if state.marked.is_empty() {
        return;
    }
    // Unmarking accepts the composition as typed.
    let text = std::mem::take(&mut state.marked);
    let (platform, handle) = (state.platform, Some(state.handle));
    MacosPlatform::push(
        platform,
        handle,
        Event::ImePreedit {
            text: String::new(),
        },
    );
    MacosPlatform::push(platform, handle, Event::ImeCommit { text });
}

unsafe extern "C-unwind" fn has_marked_text(this: Id, _sel: Sel) -> u8 {
    MacosPlatform::view_state(this).is_some_and(|s| !s.marked.is_empty()) as u8
}

unsafe extern "C-unwind" fn marked_range(this: Id, _sel: Sel) -> NSRange {
    match MacosPlatform::view_state(this) {
        Some(s) if !s.marked.is_empty() => NSRange {
            location: 0,
            length: utf16_len(&s.marked),
        },
        _ => NSRange {
            location: NSNotFound,
            length: 0,
        },
    }
}

unsafe extern "C-unwind" fn selected_range(this: Id, _sel: Sel) -> NSRange {
    // The text belongs to the application; the IME only needs to know that the caret is after the marked text (or nowhere).
    match MacosPlatform::view_state(this) {
        Some(s) if !s.marked.is_empty() => NSRange {
            location: utf16_len(&s.marked),
            length: 0,
        },
        _ => NSRange {
            location: NSNotFound,
            length: 0,
        },
    }
}

unsafe extern "C-unwind" fn attributed_substring(
    _this: Id,
    _sel: Sel,
    _range: NSRange,
    _actual: *mut NSRange,
) -> Id {
    ptr::null_mut()
}

unsafe extern "C-unwind" fn valid_attributes(_this: Id, _sel: Sel) -> Id {
    msg_send_id(class(b"NSArray\0"), sel(b"array\0"))
}

/// Screen rectangle of the caret, for placing the candidate window.
unsafe extern "C-unwind" fn first_rect(
    this: Id,
    _sel: Sel,
    _range: NSRange,
    _actual: *mut NSRange,
) -> NSRect {
    let anchor = MacosPlatform::view_state(this)
        .map(|s| s.ime_pos)
        .unwrap_or(Point::ZERO);
    let in_view = NSPoint {
        x: anchor.x as f64,
        y: anchor.y as f64,
    };
    // View (flipped) -> window -> screen coordinates.
    let in_window = msg_send_point_point_id(
        this,
        sel(b"convertPoint:toView:\0"),
        in_view,
        ptr::null_mut(),
    );
    let window = msg_send_id(this, sel(b"window\0"));
    let rect = NSRect {
        origin: in_window,
        size: NSSize {
            width: 1.0,
            height: 1.0,
        },
    };
    if window.is_null() {
        return rect;
    }
    msg_send_rect_rect(window, sel(b"convertRectToScreen:\0"), rect)
}

unsafe extern "C-unwind" fn character_index_for_point(_this: Id, _sel: Sel, _pt: NSPoint) -> usize {
    NSNotFound
}

/// Editing commands (arrows, backspace, return, ...): the application already sees them as `KeyDown`, so the text-system translation is ignored.
unsafe extern "C-unwind" fn do_command(_this: Id, _sel: Sel, _command: Sel) {}

// ----- Window delegate -----

unsafe fn delegate_platform(this: Id) -> *mut MacosPlatform {
    objc_getAssociatedObject(this, delegate_platform_key()) as *mut MacosPlatform
}

/// `NSWindow` handle carried by a window notification.
unsafe fn notification_window(
    platform: *mut MacosPlatform,
    notification: Id,
) -> (Id, Option<WindowHandle>) {
    let window = msg_send_id(notification, sel(b"object\0"));
    if window.is_null() || platform.is_null() {
        return (window, None);
    }
    let handle = (*platform).find_by_nswindow_mut(window).map(|w| w.handle);
    (window, handle)
}

unsafe extern "C-unwind" fn window_will_close(this: Id, _sel: Sel, notification: Id) {
    let platform = delegate_platform(this);
    let (_, handle) = notification_window(platform, notification);
    MacosPlatform::push(platform, handle, Event::WindowClose);
}

unsafe extern "C-unwind" fn window_did_become_key(this: Id, _sel: Sel, notification: Id) {
    let platform = delegate_platform(this);
    let (_, handle) = notification_window(platform, notification);
    MacosPlatform::push(platform, handle, Event::WindowFocus { focused: true });
}

unsafe extern "C-unwind" fn window_did_resign_key(this: Id, _sel: Sel, notification: Id) {
    let platform = delegate_platform(this);
    let (_, handle) = notification_window(platform, notification);
    MacosPlatform::push(platform, handle, Event::WindowFocus { focused: false });
}

/// Move to a monitor with a different backing scale: redraw so the application re-queries `Platform::scale`.
unsafe extern "C-unwind" fn window_did_change_backing(this: Id, _sel: Sel, notification: Id) {
    let platform = delegate_platform(this);
    let (_, handle) = notification_window(platform, notification);
    MacosPlatform::push(platform, handle, Event::RedrawRequested);
}

unsafe extern "C-unwind" fn window_did_resize(this: Id, _sel: Sel, notification: Id) {
    let platform = delegate_platform(this);
    if platform.is_null() {
        return;
    }
    let window = msg_send_id(notification, sel(b"object\0"));
    if window.is_null() {
        return;
    }
    let content = msg_send_id(window, sel(b"contentView\0"));
    if content.is_null() {
        return;
    }
    let bounds = msg_send_nsrect(content, sel(b"bounds\0"));
    let w = bounds.size.width.max(1.0) as u32;
    let h = bounds.size.height.max(1.0) as u32;
    let platform_ref = &mut *platform;
    let mut tag = None;
    if let Some(win) = platform_ref.find_by_nswindow_mut(window) {
        win.width = w;
        win.height = h;
        tag = Some(win.handle);
        if let Some(state) = MacosPlatform::view_state(win.view) {
            state.width = w;
            state.height = h;
        }
    }
    MacosPlatform::push(
        platform,
        tag,
        Event::WindowResize {
            size: Size::new(w as f32, h as f32),
        },
    );
}

impl Drop for MacosPlatform {
    fn drop(&mut self) {
        for w in self.windows.drain(..) {
            MacosPlatform::clear_view_state(w.view);
            unsafe {
                msg_send_void(w.window, sel(b"close\0"));
            }
        }
    }
}

impl Platform for MacosPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        let view_cls = SYLUMO_VIEW_CLASS
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|c| c as Class)
            .filter(|c| !c.is_null())
            .ok_or_else(|| SylumoError::Platform("sylumoContentView class missing".into()))?;

        let width = opts.size.width.max(1.0);
        let height = opts.size.height.max(1.0);
        let rect = unsafe { NSMakeRect(0.0, 0.0, width as f64, height as f64) };

        let mut style =
            NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable;
        if opts.resizable {
            style |= NSWindowStyleMaskResizable;
        }

        let window = unsafe {
            let wcls = class(b"NSWindow\0");
            let w = msg_send_id(wcls, sel(b"alloc\0"));
            msg_send_id_u64_rect_bool(
                w,
                sel(b"initWithContentRect:styleMask:backing:defer:\0"),
                rect,
                style,
                NSBackingStoreBuffered,
                false,
            )
        };
        if window.is_null() {
            return Err(SylumoError::Platform("NSWindow init failed".into()));
        }

        unsafe {
            msg_send_void_id(window, sel(b"setTitle:\0"), nsstring(&opts.title));
        }

        let view = unsafe {
            let v = msg_send_id(view_cls, sel(b"alloc\0"));
            msg_send_id_rect(v, sel(b"initWithFrame:\0"), rect)
        };
        if view.is_null() {
            return Err(SylumoError::Platform("NSView init failed".into()));
        }

        let handle = WindowHandle(self.next_id);
        self.next_id += 1;
        let w_px = width as u32;
        let h_px = height as u32;

        MacosPlatform::set_view_state(
            view,
            Box::new(ViewState {
                handle,
                platform: self as *mut MacosPlatform,
                width: w_px,
                height: h_px,
                pixels: Vec::new(),
                img_w: 0,
                img_h: 0,
                marked: String::new(),
                ime_pos: Point::ZERO,
                drag_active: false,
            }),
        );

        unsafe {
            msg_send_void_id(window, sel(b"setContentView:\0"), view);
            msg_send_void_bool(window, sel(b"setReleasedWhenClosed:\0"), false);
            // Deliver `mouseMoved:` (not only drags) and route keys to the view.
            msg_send_void_bool(window, sel(b"setAcceptsMouseMovedEvents:\0"), true);
            msg_send_void_id(window, sel(b"makeFirstResponder:\0"), view);
            // Accept file and text drags (NSDraggingDestination on the view).
            let types = msg_send_id(class(b"NSMutableArray\0"), sel(b"array\0"));
            msg_send_void_id(types, sel(b"addObject:\0"), nsstring(PB_FILE_URL));
            msg_send_void_id(types, sel(b"addObject:\0"), nsstring(PB_TEXT));
            msg_send_void_id(view, sel(b"registerForDraggedTypes:\0"), types);
        }

        if let Some(del_cls) = SYLUMO_DELEGATE_CLASS.lock().ok().and_then(|g| *g) {
            let delegate = unsafe {
                let d = msg_send_id(del_cls as Class, sel(b"alloc\0"));
                msg_send_id(d, sel(b"init\0"))
            };
            unsafe {
                objc_setAssociatedObject(
                    delegate,
                    delegate_platform_key(),
                    self as *mut _ as Id,
                    OBJC_ASSOCIATION_ASSIGN,
                );
                msg_send_void_id(window, sel(b"setDelegate:\0"), delegate);
            }
        }

        // Register before showing: showing the window synchronously invokes delegate callbacks (`windowDidBecomeKey:`) that look it up.
        self.windows.push(MacWindow {
            handle,
            window,
            view,
            width: w_px,
            height: h_px,
        });

        if opts.visible {
            unsafe {
                msg_send_void_id(window, sel(b"makeKeyAndOrderFront:\0"), ptr::null_mut());
                msg_send_void_bool(self.app, sel(b"activateIgnoringOtherApps:\0"), true);
            }
        }
        Ok(handle)
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        if let Some(idx) = self.windows.iter().position(|w| w.handle == window) {
            let w = self.windows.remove(idx);
            MacosPlatform::clear_view_state(w.view);
            unsafe {
                msg_send_void(w.window, sel(b"close\0"));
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
        for _ in 0..32 {
            self.pump_events(0.0);
            if !self.pending.is_empty() {
                break;
            }
        }
        self.pending.drain(..).collect()
    }

    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        let deadline = timeout_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
        loop {
            if !self.pending.is_empty() {
                return self.pending.drain(..).collect();
            }
            let wait = match deadline {
                Some(d) => {
                    let left = d.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Vec::new();
                    }
                    left.as_secs_f64()
                }
                None => f64::INFINITY,
            };
            self.pump_events(wait);
        }
    }

    fn set_title(&mut self, window: WindowHandle, title: &str) {
        if let Some(w) = self.find(window) {
            unsafe {
                msg_send_void_id(w.window, sel(b"setTitle:\0"), nsstring(title));
            }
        }
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        if let Some(w) = self.find_mut(window) {
            w.width = size.width.max(1.0) as u32;
            w.height = size.height.max(1.0) as u32;
            if let Some(state) = MacosPlatform::view_state(w.view) {
                state.width = w.width;
                state.height = w.height;
            }
            let ns = NSSize {
                width: w.width as f64,
                height: w.height as f64,
            };
            unsafe {
                msg_send_void_nssize(w.window, sel(b"setContentSize:\0"), ns);
            }
        }
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let w = self
            .find(window)
            .ok_or_else(|| SylumoError::Invalid("unknown window".into()))?;
        let state = MacosPlatform::view_state(w.view)
            .ok_or_else(|| SylumoError::Platform("view state missing".into()))?;
        // `fb` is in physical pixels (`size * backingScaleFactor`); keep it whole.
        let width = fb.width().max(1);
        let height = fb.height().max(1);
        state.pixels.resize((width * height * 4) as usize, 0);
        state.img_w = width;
        state.img_h = height;
        copy_rgba(&mut state.pixels, fb.pixels(), width, height, fb.width());
        unsafe {
            msg_send_void_bool(w.view, sel(b"setNeedsDisplay:\0"), true);
            msg_send_void(w.view, sel(b"displayIfNeeded\0"));
        }
        Ok(())
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        if let Some(w) = self.find(window) {
            unsafe {
                msg_send_void_bool(w.view, sel(b"setNeedsDisplay:\0"), true);
            }
        }
        self.pending
            .push_back((Some(window), Event::RedrawRequested));
    }

    fn size(&self, window: WindowHandle) -> Size {
        self.find(window)
            .map(|w| Size::new(w.width as f32, w.height as f32))
            .unwrap_or(Size::ZERO)
    }

    /// AppKit already speaks logical points (window size, pointer); `present` takes a framebuffer of `size * backingScaleFactor` pixels, and `draw_rect` maps it onto the view rectangle in points.
    fn physical_framebuffer(&self) -> bool {
        true
    }

    /// `NSWindow.backingScaleFactor` (2.0 on Retina).
    fn scale(&self, window: WindowHandle) -> Scale {
        let factor = self
            .find(window)
            .map(|w| unsafe { msg_send_f64(w.window, sel(b"backingScaleFactor\0")) })
            .filter(|f| *f >= 1.0)
            .unwrap_or(1.0);
        Scale::new(factor as f32)
    }

    fn focus_window(&mut self, window: WindowHandle) {
        if let Some(w) = self.find(window) {
            unsafe {
                msg_send_void_id(w.window, sel(b"makeKeyAndOrderFront:\0"), ptr::null_mut());
                msg_send_void_bool(self.app, sel(b"activateIgnoringOtherApps:\0"), true);
            }
        }
    }

    fn set_ime_position(&mut self, window: WindowHandle, pos: Point) {
        let Some(w) = self.find(window) else { return };
        if let Some(state) = MacosPlatform::view_state(w.view) {
            state.ime_pos = pos;
        }
        // Asks the input method to query `firstRectForCharacterRange:` again.
        unsafe {
            let ctx = msg_send_id(w.view, sel(b"inputContext\0"));
            if !ctx.is_null() {
                msg_send_void(ctx, sel(b"invalidateCharacterCoordinates\0"));
            }
        }
    }

    fn clipboard_get(&mut self) -> Option<String> {
        unsafe {
            let pb = msg_send_id(class(b"NSPasteboard\0"), sel(b"generalPasteboard\0"));
            if pb.is_null() {
                return None;
            }
            // NSPasteboardTypeString == "public.utf8-plain-text".
            let ty = nsstring("public.utf8-plain-text");
            let s = msg_send_id_id(pb, sel(b"stringForType:\0"), ty);
            if s.is_null() {
                return None;
            }
            Some(ns_to_string(s))
        }
    }

    fn clipboard_set(&mut self, text: &str) {
        unsafe {
            let pb = msg_send_id(class(b"NSPasteboard\0"), sel(b"generalPasteboard\0"));
            if pb.is_null() {
                return;
            }
            let ty = nsstring("public.utf8-plain-text");
            msg_send_void(pb, sel(b"clearContents\0"));
            msg_send_id_id_id(pb, sel(b"setString:forType:\0"), nsstring(text), ty);
        }
    }

    fn open_file_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        self.run_panel(false, false, "")
    }

    fn open_folder_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        self.run_panel(false, true, "")
    }

    fn save_file_dialog(&mut self, _window: WindowHandle, suggested: &str) -> Option<PathBuf> {
        self.run_panel(true, false, suggested)
    }

    fn prefers_dark(&self) -> bool {
        // `AppleInterfaceStyle` equals "Dark" only in dark mode (it is absent in light mode).
        unsafe {
            let defaults = msg_send_id(class(b"NSUserDefaults\0"), sel(b"standardUserDefaults\0"));
            if defaults.is_null() {
                return false;
            }
            let v = msg_send_id_id(
                defaults,
                sel(b"stringForKey:\0"),
                nsstring("AppleInterfaceStyle"),
            );
            !v.is_null() && ns_to_string(v).eq_ignore_ascii_case("dark")
        }
    }
}

fn copy_rgba(dst: &mut [u8], src: &[u8], width: u32, height: u32, fb_width: u32) {
    for y in 0..height as usize {
        for x in 0..width as usize {
            let si = (y * fb_width as usize + x) * 4;
            let di = (y * width as usize + x) * 4;
            if si + 3 >= src.len() || di + 3 >= dst.len() {
                continue;
            }
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}
