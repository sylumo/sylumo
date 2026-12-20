//! iOS UIKit backend (software framebuffer via CoreGraphics).
//!
//! Compiles to an empty library on non-iOS targets.
//!
//! `CADisplayLink` drives the host `pump`. A hidden `UITextField` supplies IME
//! commit/preedit. Keyboard notifications update `ime_insets`. Document picker
//! results are copied into a temporary file.

#![cfg(target_os = "ios")]
#![allow(unsafe_op_in_unsafe_fn, non_snake_case)]

mod ffi;

use ffi::*;
use std::collections::VecDeque;
use std::ffi::CString;
use std::os::raw::{c_char, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use sylumo_core::error::Result;
use sylumo_core::geometry::{Insets, Point, Scale, Size};
use sylumo_core::util::WidgetId;
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{AppLifecycle, Event, MouseButton, TouchId};

static STATE: OnceLock<Mutex<IosState>> = OnceLock::new();
static LAUNCH_HOOK: Mutex<Option<fn()>> = Mutex::new(None);
static FRAME_HOOK: Mutex<Option<fn()>> = Mutex::new(None);

struct IosState {
    events: VecDeque<Event>,
    window: usize,
    view: usize,
    text_field: usize,
    delegate: usize,
    display_link: usize,
    width: f32,
    height: f32,
    scale: f32,
    safe: Insets,
    ime: Insets,
    pixels: Vec<u8>,
    img_w: u32,
    img_h: u32,
    dirty: Option<(i32, i32, i32, i32)>,
    dark: bool,
    clipboard: Option<String>,
    created: bool,
    file_widget: Option<WidgetId>,
    file_is_folder: bool,
    keyboard_visible: bool,
    a11y_elements: Vec<usize>,
}

fn state() -> &'static Mutex<IosState> {
    STATE.get_or_init(|| {
        Mutex::new(IosState {
            events: VecDeque::new(),
            window: 0,
            view: 0,
            text_field: 0,
            delegate: 0,
            display_link: 0,
            width: 390.0,
            height: 844.0,
            scale: 2.0,
            safe: Insets::ZERO,
            ime: Insets::ZERO,
            pixels: Vec::new(),
            img_w: 0,
            img_h: 0,
            dirty: None,
            dark: false,
            clipboard: None,
            created: false,
            file_widget: None,
            file_is_folder: false,
            keyboard_visible: false,
            a11y_elements: Vec::new(),
        })
    })
}

fn sel(name: &[u8]) -> Sel {
    unsafe { sel_registerName(name.as_ptr()) }
}

fn class(name: &[u8]) -> Class {
    unsafe { objc_getClass(name.as_ptr()) }
}

fn nsstring(s: &str) -> Id {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    unsafe {
        msg_send_id_id(
            class(b"NSString\0"),
            sel(b"stringWithUTF8String:\0"),
            c.as_ptr() as Id,
        )
    }
}

/// Registers a callback invoked once after the UIKit window exists.
pub fn set_launch_hook(hook: fn()) {
    *LAUNCH_HOOK.lock().unwrap() = Some(hook);
}

/// Registers the per-frame callback. `CADisplayLink` invokes it on the main thread.
pub fn set_frame_hook(hook: fn()) {
    *FRAME_HOOK.lock().unwrap() = Some(hook);
}

/// Connects to UIKit after `didFinishLaunching`.
pub struct IosPlatform;

impl IosPlatform {
    pub fn connect() -> Result<Self> {
        Ok(Self)
    }

    pub fn new() -> Result<Self> {
        Self::connect()
    }
}

impl Platform for IosPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        let mut st = state().lock().unwrap();
        if st.created {
            return Ok(WindowHandle(1));
        }
        st.created = true;
        if st.view == 0 {
            st.width = opts.size.width.max(1.0);
            st.height = opts.size.height.max(1.0);
        }
        Ok(WindowHandle(1))
    }

    fn destroy_window(&mut self, _window: WindowHandle) {}

    fn poll_events(&mut self) -> Vec<Event> {
        state().lock().unwrap().events.drain(..).collect()
    }

    fn wait_events(&mut self, _timeout_ms: Option<u64>) -> Vec<Event> {
        // The main thread is owned by UIKit. `CADisplayLink` calls `pump`, so
        // this poll must not sleep.
        self.poll_events()
    }

    fn set_title(&mut self, _window: WindowHandle, _title: &str) {}

    fn set_size(&mut self, _window: WindowHandle, size: Size) {
        let mut st = state().lock().unwrap();
        st.width = size.width;
        st.height = size.height;
    }

    fn present(&mut self, _window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let mut st = state().lock().unwrap();
        st.img_w = fb.width();
        st.img_h = fb.height();
        st.pixels = fb.pixels().to_vec();
        st.dirty = fb.dirty().map(|r| {
            (
                r.left().max(0.0) as i32,
                r.top().max(0.0) as i32,
                r.right().min(fb.width() as f32) as i32,
                r.bottom().min(fb.height() as f32) as i32,
            )
        });
        let view = st.view as Id;
        let scale = st.scale.max(0.5);
        let dirty = st.dirty;
        drop(st);
        if !view.is_null() {
            unsafe {
                if let Some((l, t, r, b)) = dirty {
                    let rect = CGRect {
                        origin: CGPoint {
                            x: l as f64 / scale as f64,
                            y: t as f64 / scale as f64,
                        },
                        size: CGSize {
                            width: ((r - l).max(1) as f64) / scale as f64,
                            height: ((b - t).max(1) as f64) / scale as f64,
                        },
                    };
                    msg_send_void_rect(view, sel(b"setNeedsDisplayInRect:\0"), rect);
                } else {
                    msg_send_void_bool(view, sel(b"setNeedsDisplay\0"), true);
                }
            }
        }
        Ok(())
    }

    fn request_redraw(&mut self, _window: WindowHandle) {
        state()
            .lock()
            .unwrap()
            .events
            .push_back(Event::RedrawRequested);
    }

    fn size(&self, _window: WindowHandle) -> Size {
        let st = state().lock().unwrap();
        Size::new(st.width, st.height)
    }

    fn scale(&self, _window: WindowHandle) -> Scale {
        Scale::new(state().lock().unwrap().scale)
    }

    fn physical_framebuffer(&self) -> bool {
        true
    }

    fn clipboard_get(&mut self) -> Option<String> {
        unsafe {
            let pb = msg_send_id(class(b"UIPasteboard\0"), sel(b"generalPasteboard\0"));
            let s = msg_send_id(pb, sel(b"string\0"));
            nsstring_to_rust(s)
        }
        .or_else(|| state().lock().unwrap().clipboard.clone())
    }

    fn clipboard_set(&mut self, text: &str) {
        state().lock().unwrap().clipboard = Some(text.to_string());
        unsafe {
            let pb = msg_send_id(class(b"UIPasteboard\0"), sel(b"generalPasteboard\0"));
            msg_send_void_id(pb, sel(b"setString:\0"), nsstring(text));
        }
    }

    fn prefers_dark(&self) -> bool {
        state().lock().unwrap().dark
    }

    fn prefers_reduced_motion(&self) -> bool {
        unsafe { msg_send_bool(class(b"UIAccessibility\0"), sel(b"isReduceMotionEnabled\0")) }
    }

    fn safe_insets(&self, _window: WindowHandle) -> Insets {
        state().lock().unwrap().safe
    }

    fn ime_insets(&self, _window: WindowHandle) -> Insets {
        state().lock().unwrap().ime
    }

    fn show_soft_keyboard(&mut self, _window: WindowHandle) {
        let field = state().lock().unwrap().text_field as Id;
        if !field.is_null() {
            unsafe {
                msg_send_void(field, sel(b"becomeFirstResponder\0"));
            }
        }
        state().lock().unwrap().keyboard_visible = true;
    }

    fn hide_soft_keyboard(&mut self, _window: WindowHandle) {
        let field = state().lock().unwrap().text_field as Id;
        if !field.is_null() {
            unsafe {
                msg_send_void(field, sel(b"resignFirstResponder\0"));
            }
        }
        let mut st = state().lock().unwrap();
        st.keyboard_visible = false;
        st.ime = Insets::ZERO;
    }

    fn open_url(&mut self, url: &str) -> bool {
        unsafe {
            let app = msg_send_id(class(b"UIApplication\0"), sel(b"sharedApplication\0"));
            let ns = nsstring(url);
            let nsurl = msg_send_id_id(class(b"NSURL\0"), sel(b"URLWithString:\0"), ns);
            // iOS 10+ prefers openURL:options:completionHandler:. Fall back to openURL:.
            msg_send_void_id(app, sel(b"openURL:\0"), nsurl);
        }
        true
    }

    fn note_file_widget(&mut self, widget: WidgetId) {
        state().lock().unwrap().file_widget = Some(widget);
    }

    fn open_file_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        unsafe { present_picker(PickerKind::File) };
        None
    }

    fn open_folder_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        unsafe { present_picker(PickerKind::Folder) };
        None
    }

    fn save_file_dialog(&mut self, _window: WindowHandle, _suggested: &str) -> Option<PathBuf> {
        unsafe { present_picker(PickerKind::Save) };
        None
    }

    fn set_ime_position(&mut self, _window: WindowHandle, _pos: Point) {}

    fn a11y_dump_path(&self) -> Option<PathBuf> {
        Some(std::env::temp_dir().join("sylumo-a11y.json"))
    }

    fn publish_a11y_label(&mut self, label: &str) {
        let view = state().lock().unwrap().view as Id;
        if view.is_null() {
            return;
        }
        unsafe {
            publish_voiceover(view, label);
        }
    }
}

fn nsstring_to_rust(s: Id) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        let utf = msg_send_id(s, sel(b"UTF8String\0")) as *const c_char;
        if utf.is_null() {
            None
        } else {
            Some(std::ffi::CStr::from_ptr(utf).to_string_lossy().into_owned())
        }
    }
}

struct DumpNode {
    role: String,
    label: String,
    value: String,
    disabled: bool,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

static A11Y_TAP_KEY: u8 = 0;

fn json_field<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let start = obj.find(&pat)? + pat.len();
    Some(obj[start..].trim_start())
}

fn json_string(raw: &str) -> Option<(String, &str)> {
    let raw = raw.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = raw.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &raw[i + 1..])),
            '\\' => match chars.next()?.1 {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            _ => out.push(c),
        }
    }
    None
}

fn json_bool(raw: &str) -> Option<bool> {
    if raw.starts_with("true") {
        Some(true)
    } else if raw.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_f32_list(raw: &str) -> Option<[f32; 4]> {
    let inner = raw.strip_prefix('[')?;
    let end = inner.find(']')?;
    let mut nums = [0.0; 4];
    for (i, part) in inner[..end].split(',').take(4).enumerate() {
        nums[i] = part.trim().parse().ok()?;
    }
    Some(nums)
}

fn parse_dump(raw: &str) -> Vec<DumpNode> {
    let Some(nodes_at) = raw.find("\"nodes\":") else {
        return Vec::new();
    };
    let rest = &raw[nodes_at..];
    let Some(arr_at) = rest.find('[') else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    let mut rest = &rest[arr_at + 1..];
    while let Some(obj_at) = rest.find('{') {
        let after = &rest[obj_at..];
        let Some(end) = after.find('}') else {
            break;
        };
        let obj = &after[..=end];
        let role = json_field(obj, "role")
            .and_then(json_string)
            .map(|(s, _)| s)
            .unwrap_or_else(|| "Generic".into());
        let label = json_field(obj, "label")
            .and_then(json_string)
            .map(|(s, _)| s)
            .unwrap_or_default();
        let value = json_field(obj, "value")
            .and_then(json_string)
            .map(|(s, _)| s)
            .unwrap_or_default();
        let disabled = json_field(obj, "disabled")
            .and_then(json_bool)
            .unwrap_or(false);
        let bounds = json_field(obj, "bounds")
            .and_then(json_f32_list)
            .unwrap_or([0.0, 0.0, 1.0, 1.0]);
        nodes.push(DumpNode {
            role,
            label,
            value,
            disabled,
            x: bounds[0],
            y: bounds[1],
            w: bounds[2].max(1.0),
            h: bounds[3].max(1.0),
        });
        rest = &after[end + 1..];
        if rest.trim_start().starts_with(']') {
            break;
        }
    }
    nodes
}

fn a11y_traits(role: &str, disabled: bool) -> u64 {
    let mut traits = match role {
        "Button" | "Checkbox" | "Radio" | "Switch" | "Tab" | "MenuItem" | "Navigation" => {
            UI_ACCESSIBILITY_TRAIT_BUTTON
        }
        "Link" => UI_ACCESSIBILITY_TRAIT_LINK,
        "Image" => UI_ACCESSIBILITY_TRAIT_IMAGE,
        _ => UI_ACCESSIBILITY_TRAIT_STATIC_TEXT,
    };
    if disabled {
        traits |= UI_ACCESSIBILITY_TRAIT_NOT_ENABLED;
    }
    traits
}

unsafe fn release_a11y_elements(st: &mut IosState) {
    for elem in st.a11y_elements.drain(..) {
        msg_send_void(elem as Id, sel(b"release\0"));
    }
}

unsafe fn publish_voiceover(view: Id, fallback: &str) {
    let dump =
        std::fs::read_to_string(std::env::temp_dir().join("sylumo-a11y.json")).unwrap_or_default();
    let mut nodes = parse_dump(&dump);
    if nodes.is_empty() {
        nodes.push(DumpNode {
            role: "Generic".into(),
            label: fallback.to_string(),
            value: String::new(),
            disabled: false,
            x: 0.0,
            y: 0.0,
            w: state().lock().unwrap().width.max(1.0),
            h: state().lock().unwrap().height.max(1.0),
        });
    }
    let mut st = state().lock().unwrap();
    release_a11y_elements(&mut st);
    let cls = class(b"sylumoA11yElement\0");
    for node in nodes {
        let elem = msg_send_id_id(
            msg_send_id(cls, sel(b"alloc\0")),
            sel(b"initWithAccessibilityContainer:\0"),
            view,
        );
        if elem.is_null() {
            continue;
        }
        let spoken = if node.value.is_empty() {
            node.label.clone()
        } else if node.label.is_empty() {
            node.value.clone()
        } else {
            format!("{} {}", node.label, node.value)
        };
        msg_send_void_id(elem, sel(b"setAccessibilityLabel:\0"), nsstring(&spoken));
        msg_send_void_u64(
            elem,
            sel(b"setAccessibilityTraits:\0"),
            a11y_traits(&node.role, node.disabled),
        );
        msg_send_void_bool(elem, sel(b"setIsAccessibilityElement:\0"), true);
        let local = CGRect {
            origin: CGPoint {
                x: node.x as f64,
                y: node.y as f64,
            },
            size: CGSize {
                width: node.w as f64,
                height: node.h as f64,
            },
        };
        let screen = UIAccessibilityConvertFrameToScreenCoordinates(local, view);
        msg_send_void_rect(elem, sel(b"setAccessibilityFrame:\0"), screen);
        let tap = format!("{},{}", node.x + node.w * 0.5, node.y + node.h * 0.5);
        objc_setAssociatedObject(
            elem,
            &A11Y_TAP_KEY as *const u8 as *const c_void,
            nsstring(&tap),
            OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
        st.a11y_elements.push(elem as usize);
    }
    drop(st);
    msg_send_void_bool(view, sel(b"setIsAccessibilityElement:\0"), false);
    UIAccessibilityPostNotification(UI_ACCESSIBILITY_LAYOUT_CHANGED, view);
}

unsafe extern "C" fn view_is_a11y(_this: Id, _sel: Sel) -> bool {
    false
}

unsafe extern "C" fn a11y_count(_this: Id, _sel: Sel) -> i64 {
    state().lock().unwrap().a11y_elements.len() as i64
}

unsafe extern "C" fn a11y_at(_this: Id, _sel: Sel, index: i64) -> Id {
    let st = state().lock().unwrap();
    st.a11y_elements
        .get(index as usize)
        .map(|e| *e as Id)
        .unwrap_or(ptr::null_mut())
}

unsafe extern "C" fn a11y_index(_this: Id, _sel: Sel, element: Id) -> i64 {
    let st = state().lock().unwrap();
    st.a11y_elements
        .iter()
        .position(|e| *e as Id == element)
        .map(|i| i as i64)
        .unwrap_or(-1)
}

unsafe extern "C" fn a11y_activate(this: Id, _sel: Sel) -> bool {
    let tap = objc_getAssociatedObject(this, &A11Y_TAP_KEY as *const u8 as *const c_void);
    let Some(raw) = nsstring_to_rust(tap) else {
        return false;
    };
    let mut parts = raw.split(',');
    let (Some(xs), Some(ys)) = (parts.next(), parts.next()) else {
        return false;
    };
    let Ok(x) = xs.parse::<f32>() else {
        return false;
    };
    let Ok(y) = ys.parse::<f32>() else {
        return false;
    };
    let pos = Point::new(x, y);
    let mut st = state().lock().unwrap();
    st.events.push_back(Event::PointerMove {
        pos,
        modifiers: Default::default(),
    });
    st.events.push_back(Event::PointerDown {
        pos,
        button: MouseButton::Left,
        modifiers: Default::default(),
    });
    st.events.push_back(Event::PointerUp {
        pos,
        button: MouseButton::Left,
        modifiers: Default::default(),
    });
    true
}

/// Called from the example to enter UIKit. Does not return.
pub fn run_uikit() {
    unsafe {
        let delegate = nsstring("SylumoIosAppDelegate");
        UIApplicationMain(0, ptr::null_mut(), ptr::null_mut(), delegate);
    }
}

/// Registers view / delegate classes and creates the fullscreen window.
pub unsafe fn launch_ui() {
    register_classes();
    let screen = msg_send_id(class(b"UIScreen\0"), sel(b"mainScreen\0"));
    let bounds = msg_send_rect(screen, sel(b"bounds\0"));
    let scale = msg_send_f64(screen, sel(b"scale\0")) as f32;
    let window = msg_send_id_rect(
        msg_send_id(class(b"UIWindow\0"), sel(b"alloc\0")),
        sel(b"initWithFrame:\0"),
        bounds,
    );
    let view = msg_send_id_rect(
        msg_send_id(class(b"sylumoIosView\0"), sel(b"alloc\0")),
        sel(b"initWithFrame:\0"),
        bounds,
    );
    let vc = msg_send_id(
        msg_send_id(class(b"UIViewController\0"), sel(b"alloc\0")),
        sel(b"init\0"),
    );
    msg_send_void_id(vc, sel(b"setView:\0"), view);
    msg_send_void_id(window, sel(b"setRootViewController:\0"), vc);
    msg_send_void(window, sel(b"makeKeyAndVisible\0"));

    let field = msg_send_id_rect(
        msg_send_id(class(b"UITextField\0"), sel(b"alloc\0")),
        sel(b"initWithFrame:\0"),
        CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: 120.0,
                height: 32.0,
            },
        },
    );
    msg_send_void_bool(field, sel(b"setHidden:\0"), true);
    msg_send_void_id(view, sel(b"addSubview:\0"), field);
    msg_send_void_bool(view, sel(b"setIsAccessibilityElement:\0"), false);

    let delegate = msg_send_id(
        msg_send_id(class(b"SylumoIosAppDelegate\0"), sel(b"alloc\0")),
        sel(b"init\0"),
    );
    let insets = msg_send_insets(view, sel(b"safeAreaInsets\0"));
    let dark = dark_from_view(view);
    {
        let mut st = state().lock().unwrap();
        st.window = window as usize;
        st.view = view as usize;
        st.text_field = field as usize;
        st.delegate = delegate as usize;
        st.scale = if scale > 0.0 { scale } else { 2.0 };
        st.width = bounds.size.width as f32;
        st.height = bounds.size.height as f32;
        st.dark = dark;
        st.safe = Insets {
            top: insets.top as f32,
            left: insets.left as f32,
            bottom: insets.bottom as f32,
            right: insets.right as f32,
        };
        st.events.push_back(Event::AppLifecycle {
            state: AppLifecycle::Active,
        });
    }
    observe_keyboard(delegate);
    start_display_link(delegate);
}

unsafe fn dark_from_view(view: Id) -> bool {
    let tc = msg_send_id(view, sel(b"traitCollection\0"));
    if tc.is_null() {
        return false;
    }
    msg_send_i64(tc, sel(b"userInterfaceStyle\0")) == 2
}

unsafe fn observe_keyboard(delegate: Id) {
    let center = msg_send_id(class(b"NSNotificationCenter\0"), sel(b"defaultCenter\0"));
    let name = nsstring("UIKeyboardWillChangeFrameNotification");
    msg_send_void_id_sel_id_id(
        center,
        sel(b"addObserver:selector:name:object:\0"),
        delegate,
        sel(b"keyboardChanged:\0"),
        name,
        ptr::null_mut(),
    );
}

unsafe fn start_display_link(delegate: Id) {
    let link = msg_send_id_id_sel(
        class(b"CADisplayLink\0"),
        sel(b"displayLinkWithTarget:selector:\0"),
        delegate,
        sel(b"tick:\0"),
    );
    let run_loop = msg_send_id(class(b"NSRunLoop\0"), sel(b"mainRunLoop\0"));
    let mode = nsstring("NSDefaultRunLoopMode");
    msg_send_void_id_id(link, sel(b"addToRunLoop:forMode:\0"), run_loop, mode);
    state().lock().unwrap().display_link = link as usize;
}

#[derive(Clone, Copy)]
enum PickerKind {
    File,
    Folder,
    Save,
}

unsafe fn present_picker(kind: PickerKind) {
    {
        state().lock().unwrap().file_is_folder = matches!(kind, PickerKind::Folder);
    }
    let window = state().lock().unwrap().window as Id;
    if window.is_null() {
        return;
    }
    let uti = match kind {
        PickerKind::Folder => "public.folder",
        PickerKind::File | PickerKind::Save => "public.item",
    };
    let types = msg_send_id_id(
        class(b"NSArray\0"),
        sel(b"arrayWithObject:\0"),
        nsstring(uti),
    );
    // 0 = import, 1 = open, 2 = export. Import copies into a readable URL.
    let mode = match kind {
        PickerKind::Save => 2,
        PickerKind::Folder => 1,
        PickerKind::File => 0,
    };
    let picker = document_picker(types, mode);
    let delegate = state().lock().unwrap().delegate as Id;
    msg_send_void_id(picker, sel(b"setDelegate:\0"), delegate);
    let vc = msg_send_id(window, sel(b"rootViewController\0"));
    msg_send_void_id_bool_id(
        vc,
        sel(b"presentViewController:animated:completion:\0"),
        picker,
        true,
        ptr::null_mut(),
    );
}

unsafe fn document_picker(types: Id, mode: i64) -> Id {
    let alloc = msg_send_id(class(b"UIDocumentPickerViewController\0"), sel(b"alloc\0"));
    msg_send_id_id_i64(alloc, sel(b"initWithDocumentTypes:inMode:\0"), types, mode)
}

unsafe fn register_classes() {
    let view_cls = objc_allocateClassPair(class(b"UIView\0"), b"sylumoIosView\0".as_ptr(), 0);
    if !view_cls.is_null() {
        class_addMethod(
            view_cls,
            sel(b"drawRect:\0"),
            draw_rect as *const () as IMP,
            b"v@:{CGRect}\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"layoutSubviews\0"),
            layout_subviews as *const () as IMP,
            b"v@:\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"touchesBegan:withEvent:\0"),
            touches_began as *const () as IMP,
            b"v@:@@\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"touchesMoved:withEvent:\0"),
            touches_moved as *const () as IMP,
            b"v@:@@\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"touchesEnded:withEvent:\0"),
            touches_ended as *const () as IMP,
            b"v@:@@\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"touchesCancelled:withEvent:\0"),
            touches_cancelled as *const () as IMP,
            b"v@:@@\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"canBecomeFirstResponder\0"),
            can_become as *const () as IMP,
            b"c@:\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"traitCollectionDidChange:\0"),
            trait_changed as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"isAccessibilityElement\0"),
            view_is_a11y as *const () as IMP,
            b"c@:\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"accessibilityElementCount\0"),
            a11y_count as *const () as IMP,
            b"q@:\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"accessibilityElementAtIndex:\0"),
            a11y_at as *const () as IMP,
            b"@@:q\0".as_ptr(),
        );
        class_addMethod(
            view_cls,
            sel(b"indexOfAccessibilityElement:\0"),
            a11y_index as *const () as IMP,
            b"q@:@\0".as_ptr(),
        );
        objc_registerClassPair(view_cls);
    }
    let a11y_cls = objc_allocateClassPair(
        class(b"UIAccessibilityElement\0"),
        b"sylumoA11yElement\0".as_ptr(),
        0,
    );
    if !a11y_cls.is_null() {
        class_addMethod(
            a11y_cls,
            sel(b"accessibilityActivate\0"),
            a11y_activate as *const () as IMP,
            b"c@:\0".as_ptr(),
        );
        objc_registerClassPair(a11y_cls);
    }
    let field = objc_allocateClassPair(class(b"UITextField\0"), b"sylumoIosField\0".as_ptr(), 0);
    if !field.is_null() {
        objc_registerClassPair(field);
    }
    let del = objc_allocateClassPair(
        class(b"UIResponder\0"),
        b"SylumoIosAppDelegate\0".as_ptr(),
        0,
    );
    if !del.is_null() {
        class_addMethod(
            del,
            sel(b"application:didFinishLaunchingWithOptions:\0"),
            did_finish as *const () as IMP,
            b"c@:@@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"applicationDidBecomeActive:\0"),
            did_become as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"applicationWillResignActive:\0"),
            will_resign as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"applicationDidEnterBackground:\0"),
            did_background as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"applicationWillEnterForeground:\0"),
            will_foreground as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"tick:\0"),
            tick as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"keyboardChanged:\0"),
            keyboard_changed as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"textChanged:\0"),
            text_changed as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"documentPicker:didPickDocumentsAtURLs:\0"),
            picker_picked as *const () as IMP,
            b"v@:@@\0".as_ptr(),
        );
        class_addMethod(
            del,
            sel(b"documentPickerWasCancelled:\0"),
            picker_cancelled as *const () as IMP,
            b"v@:@\0".as_ptr(),
        );
        objc_registerClassPair(del);
    }
}

unsafe extern "C" fn draw_rect(this: Id, _sel: Sel, _rect: CGRect) {
    let st = state().lock().unwrap();
    if st.pixels.is_empty() {
        return;
    }
    let w = st.img_w as usize;
    let h = st.img_h as usize;
    let pixels = st.pixels.clone();
    let scale = st.scale;
    drop(st);
    let space = CGColorSpaceCreateDeviceRGB();
    let ctx = CGBitmapContextCreate(
        pixels.as_ptr() as *mut c_void,
        w,
        h,
        8,
        w * 4,
        space,
        K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST | K_CG_BITMAP_BYTE_ORDER_32_BIG,
    );
    if ctx.is_null() {
        CGColorSpaceRelease(space);
        return;
    }
    let image = CGBitmapContextCreateImage(ctx);
    let dest = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: w as f64 / scale as f64,
            height: h as f64 / scale as f64,
        },
    };
    let current = UIGraphicsGetCurrentContext();
    if !current.is_null() && !image.is_null() {
        CGContextDrawImage(current, dest, image);
    }
    if !image.is_null() {
        CGImageRelease(image);
    }
    CGContextRelease(ctx);
    CGColorSpaceRelease(space);
    let _ = this;
}

unsafe extern "C" fn layout_subviews(this: Id, _sel: Sel) {
    let bounds = msg_send_rect(this, sel(b"bounds\0"));
    let insets = msg_send_insets(this, sel(b"safeAreaInsets\0"));
    let mut st = state().lock().unwrap();
    let size = Size::new(bounds.size.width as f32, bounds.size.height as f32);
    let resized = (size.width - st.width).abs() > 0.5 || (size.height - st.height).abs() > 0.5;
    st.width = size.width;
    st.height = size.height;
    st.safe = Insets {
        top: insets.top as f32,
        left: insets.left as f32,
        bottom: insets.bottom as f32,
        right: insets.right as f32,
    };
    st.dark = dark_from_view(this);
    if resized {
        st.events.push_back(Event::WindowResize { size });
        st.events.push_back(Event::Orientation {
            portrait: size.height >= size.width,
        });
    }
    let safe = st.safe;
    let ime = st.ime;
    st.events.push_back(Event::InsetsChanged { safe, ime });
}

unsafe fn push_touch(set: Id, view: Id, phase_end: bool, cancel: bool) {
    let touch = msg_send_id(set, sel(b"anyObject\0"));
    if touch.is_null() {
        return;
    }
    let loc = msg_send_point_id(touch, sel(b"locationInView:\0"), view);
    let pos = Point::new(loc.x as f32, loc.y as f32);
    let id = TouchId(touch as u64);
    let mut st = state().lock().unwrap();
    if cancel {
        st.events.push_back(Event::TouchCancel { id });
        st.events.push_back(Event::PointerUp {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        });
    } else if phase_end {
        st.events.push_back(Event::TouchEnd { id, pos });
        st.events.push_back(Event::PointerUp {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        });
    } else {
        st.events.push_back(Event::TouchStart {
            id,
            pos,
            pressure: 1.0,
        });
        st.events.push_back(Event::PointerMove {
            pos,
            modifiers: Default::default(),
        });
        st.events.push_back(Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        });
    }
}

unsafe extern "C" fn touches_began(this: Id, _sel: Sel, touches: Id, _event: Id) {
    push_touch(touches, this, false, false);
}

unsafe extern "C" fn touches_moved(this: Id, _sel: Sel, touches: Id, _event: Id) {
    let touch = msg_send_id(touches, sel(b"anyObject\0"));
    if touch.is_null() {
        return;
    }
    let loc = msg_send_point_id(touch, sel(b"locationInView:\0"), this);
    let pos = Point::new(loc.x as f32, loc.y as f32);
    let id = TouchId(touch as u64);
    let mut st = state().lock().unwrap();
    st.events.push_back(Event::TouchMove {
        id,
        pos,
        pressure: 1.0,
    });
    st.events.push_back(Event::PointerMove {
        pos,
        modifiers: Default::default(),
    });
}

unsafe extern "C" fn touches_ended(this: Id, _sel: Sel, touches: Id, _event: Id) {
    push_touch(touches, this, true, false);
}

unsafe extern "C" fn touches_cancelled(this: Id, _sel: Sel, touches: Id, _event: Id) {
    push_touch(touches, this, false, true);
}

unsafe extern "C" fn can_become(_this: Id, _sel: Sel) -> bool {
    true
}

unsafe extern "C" fn trait_changed(this: Id, _sel: Sel, _prev: Id) {
    let dark = dark_from_view(this);
    state().lock().unwrap().dark = dark;
    state()
        .lock()
        .unwrap()
        .events
        .push_back(Event::RedrawRequested);
}

unsafe extern "C" fn did_finish(_this: Id, _sel: Sel, _app: Id, _opts: Id) -> bool {
    launch_ui();
    let field = state().lock().unwrap().text_field as Id;
    let delegate = state().lock().unwrap().delegate as Id;
    if !field.is_null() && !delegate.is_null() {
        // UIControlEventEditingChanged = 1 << 17
        msg_send_void_id_sel_u64(
            field,
            sel(b"addTarget:action:forControlEvents:\0"),
            delegate,
            sel(b"textChanged:\0"),
            1 << 17,
        );
    }
    if let Some(hook) = *LAUNCH_HOOK.lock().unwrap() {
        hook();
    }
    true
}

unsafe extern "C" fn tick(_this: Id, _sel: Sel, _link: Id) {
    if let Some(hook) = *FRAME_HOOK.lock().unwrap() {
        hook();
    }
}

unsafe extern "C" fn keyboard_changed(_this: Id, _sel: Sel, note: Id) {
    let info = msg_send_id(note, sel(b"userInfo\0"));
    let key = nsstring("UIKeyboardFrameEndUserInfoKey");
    let value = msg_send_id_id(info, sel(b"objectForKey:\0"), key);
    if value.is_null() {
        return;
    }
    let frame = msg_send_rect(value, sel(b"CGRectValue\0"));
    let mut st = state().lock().unwrap();
    let overlap = (st.height as f64 - frame.origin.y).max(0.0) as f32;
    st.ime = Insets {
        bottom: overlap,
        ..Insets::ZERO
    };
    let safe = st.safe;
    let ime = st.ime;
    st.events.push_back(Event::InsetsChanged { safe, ime });
}

unsafe extern "C" fn text_changed(_this: Id, _sel: Sel, field: Id) {
    let text = nsstring_to_rust(msg_send_id(field, sel(b"text\0"))).unwrap_or_default();
    let marked = msg_send_id(field, sel(b"markedTextRange\0"));
    let mut st = state().lock().unwrap();
    if !marked.is_null() {
        st.events.push_back(Event::ImePreedit { text });
        return;
    }
    if !text.is_empty() {
        st.events.push_back(Event::ImeCommit { text });
        msg_send_void_id(field, sel(b"setText:\0"), nsstring(""));
        st.events.push_back(Event::ImePreedit {
            text: String::new(),
        });
    }
}

unsafe fn copy_picked_url(url: Id) -> Option<String> {
    if url.is_null() {
        return None;
    }
    msg_send_void(url, sel(b"startAccessingSecurityScopedResource\0"));
    let path = nsstring_to_rust(msg_send_id(url, sel(b"path\0")));
    if state().lock().unwrap().file_is_folder {
        msg_send_void(url, sel(b"stopAccessingSecurityScopedResource\0"));
        return path;
    }
    let tmp_dir = nsstring_to_rust(NSTemporaryDirectory()).unwrap_or_else(|| "/tmp".into());
    let dest = format!("{tmp_dir}/sylumo-picked");
    if let Some(src) = path {
        let _ = std::fs::copy(&src, &dest);
    }
    msg_send_void(url, sel(b"stopAccessingSecurityScopedResource\0"));
    if std::path::Path::new(&dest).exists() {
        Some(dest)
    } else {
        None
    }
}

unsafe extern "C" fn picker_picked(_this: Id, _sel: Sel, _picker: Id, urls: Id) {
    let url = msg_send_id_i64(urls, sel(b"objectAtIndex:\0"), 0);
    if let Some(path) = copy_picked_url(url) {
        let mut st = state().lock().unwrap();
        let widget = st.file_widget.unwrap_or(WidgetId(0));
        st.events.push_back(Event::FileDialog { widget, path });
    }
}

unsafe extern "C" fn picker_cancelled(_this: Id, _sel: Sel, _picker: Id) {}

unsafe extern "C" fn did_become(_this: Id, _sel: Sel, _app: Id) {
    state()
        .lock()
        .unwrap()
        .events
        .push_back(Event::AppLifecycle {
            state: AppLifecycle::Foreground,
        });
}

unsafe extern "C" fn will_resign(_this: Id, _sel: Sel, _app: Id) {
    state()
        .lock()
        .unwrap()
        .events
        .push_back(Event::AppLifecycle {
            state: AppLifecycle::Inactive,
        });
}

unsafe extern "C" fn did_background(_this: Id, _sel: Sel, _app: Id) {
    state()
        .lock()
        .unwrap()
        .events
        .push_back(Event::AppLifecycle {
            state: AppLifecycle::Background,
        });
}

unsafe extern "C" fn will_foreground(_this: Id, _sel: Sel, _app: Id) {
    state()
        .lock()
        .unwrap()
        .events
        .push_back(Event::AppLifecycle {
            state: AppLifecycle::Foreground,
        });
}
