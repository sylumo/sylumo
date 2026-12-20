//! Android NativeActivity backend (software framebuffer via `ANativeWindow`).
//!
//! Compiles to an empty library on non-Android targets so the workspace can be checked on Linux.

#![cfg(target_os = "android")]
#![allow(non_snake_case, unsafe_op_in_unsafe_fn)]

mod ffi;
mod jni;
mod jni_sys;

use crate::ffi::*;
use crate::jni::{Jni, jstring_owned};
use std::collections::VecDeque;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use sylumo_core::error::{Result, SylumoError};
use sylumo_core::geometry::{Insets, Point, Scale, Size};
use sylumo_core::window::WindowOptions;
use sylumo_draw::gfx::Framebuffer;
use sylumo_platform::platform::{Platform, WindowHandle};
use sylumo_ui::event::{AppLifecycle, Event, Modifiers, MouseButton, TouchId};

static APP: OnceLock<Mutex<Option<AppHost>>> = OnceLock::new();

fn app_slot() -> &'static Mutex<Option<AppHost>> {
    APP.get_or_init(|| Mutex::new(None))
}

struct AppHost {
    shared: Arc<Shared>,
}

struct Shared {
    inner: Mutex<Inner>,
    cv: Condvar,
}

struct Inner {
    activity: *mut ANativeActivity,
    window: *mut ANativeWindow,
    queue: *mut AInputQueue,
    events: VecDeque<Event>,
    width_px: i32,
    height_px: i32,
    density: i32,
    safe: Insets,
    ime: Insets,
    dark: bool,
    clipboard: Option<String>,
    quit: bool,
    redraw: bool,
    jni: Option<Jni>,
    primary_down: bool,
    file_widget: Option<sylumo_core::util::WidgetId>,
    last_back: Option<Instant>,
}

unsafe impl Send for Inner {}

impl Shared {
    fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                activity: ptr::null_mut(),
                window: ptr::null_mut(),
                queue: ptr::null_mut(),
                events: VecDeque::new(),
                width_px: 0,
                height_px: 0,
                density: 160,
                safe: Insets::ZERO,
                ime: Insets::ZERO,
                dark: false,
                clipboard: None,
                quit: false,
                redraw: true,
                jni: None,
                primary_down: false,
                file_widget: None,
                last_back: None,
            }),
            cv: Condvar::new(),
        }
    }

    fn push(&self, ev: Event) {
        self.inner.lock().unwrap().events.push_back(ev);
        self.cv.notify_all();
    }

    fn push_back(&self) {
        let mut inner = self.inner.lock().unwrap();
        let now = Instant::now();
        if inner
            .last_back
            .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(80))
        {
            return;
        }
        inner.last_back = Some(now);
        inner.events.push_back(Event::Back);
        drop(inner);
        self.cv.notify_all();
    }
}

fn log(msg: &str) {
    let tag = CString::new("sylumo").unwrap();
    let text = CString::new(msg).unwrap_or_else(|_| CString::new("log").unwrap());
    unsafe {
        __android_log_write(ANDROID_LOG_INFO, tag.as_ptr(), text.as_ptr());
    }
}

fn scale_of(density: i32) -> f32 {
    let d = if density > 0 { density as f32 } else { 160.0 };
    (d / 160.0).max(0.5)
}

/// Installs NativeActivity callbacks. Call from `ANativeActivity_onCreate`.
pub unsafe fn on_create(activity: *mut ANativeActivity) {
    if activity.is_null() {
        return;
    }
    ALooper_prepare(ALOOPER_PREPARE_ALLOW_NON_CALLBACKS);
    let shared = Arc::new(Shared::new());
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.activity = activity;
        inner.jni = Some(Jni::with_env(
            (*activity).vm,
            (*activity).env,
            (*activity).clazz,
        ));
        refresh_config(&mut inner);
    }
    (*activity).instance = Arc::into_raw(shared.clone()) as *mut c_void;
    // NativeActivity keeps the callbacks table allocated before `ANativeActivity_onCreate`.
    // Fill that table in place, matching `android_native_app_glue`.
    let callbacks = (*activity).callbacks;
    if callbacks.is_null() {
        log("on_create: activity callbacks table is null");
        return;
    }
    (*callbacks).onStart = Some(on_start);
    (*callbacks).onResume = Some(on_resume);
    (*callbacks).onSaveInstanceState = None;
    (*callbacks).onPause = Some(on_pause);
    (*callbacks).onStop = Some(on_stop);
    (*callbacks).onDestroy = Some(on_destroy);
    (*callbacks).onWindowFocusChanged = Some(on_focus);
    (*callbacks).onNativeWindowCreated = Some(on_window_created);
    (*callbacks).onNativeWindowResized = Some(on_window_resized);
    (*callbacks).onNativeWindowRedrawNeeded = Some(on_redraw);
    (*callbacks).onNativeWindowDestroyed = Some(on_window_destroyed);
    (*callbacks).onInputQueueCreated = Some(on_queue_created);
    (*callbacks).onInputQueueDestroyed = Some(on_queue_destroyed);
    (*callbacks).onContentRectChanged = Some(on_content_rect);
    (*callbacks).onConfigurationChanged = Some(on_config);
    (*callbacks).onLowMemory = None;
    log("on_create: callbacks installed");
    *app_slot().lock().unwrap() = Some(AppHost { shared });
}

fn shared_from(activity: *mut ANativeActivity) -> Option<Arc<Shared>> {
    if activity.is_null() {
        return None;
    }
    unsafe {
        let ptr = (*activity).instance as *const Shared;
        if ptr.is_null() {
            None
        } else {
            Arc::increment_strong_count(ptr);
            Some(Arc::from_raw(ptr))
        }
    }
}

unsafe fn refresh_config(inner: &mut Inner) {
    if inner.activity.is_null() {
        return;
    }
    let cfg = AConfiguration_new();
    if cfg.is_null() {
        return;
    }
    AConfiguration_fromAssetManager(cfg, (*inner.activity).assetManager);
    inner.density = AConfiguration_getDensity(cfg);
    inner.dark = AConfiguration_getUiModeNight(cfg) == ACONFIGURATION_UI_MODE_NIGHT_YES;
    let portrait = AConfiguration_getOrientation(cfg) == ACONFIGURATION_ORIENTATION_PORT;
    AConfiguration_delete(cfg);
    inner.events.push_back(Event::Orientation { portrait });
}

unsafe extern "C" fn on_start(activity: *mut ANativeActivity) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::AppLifecycle {
            state: AppLifecycle::Active,
        });
    }
}

unsafe extern "C" fn on_resume(activity: *mut ANativeActivity) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::AppLifecycle {
            state: AppLifecycle::Foreground,
        });
    }
}

unsafe extern "C" fn on_pause(activity: *mut ANativeActivity) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::AppLifecycle {
            state: AppLifecycle::Inactive,
        });
    }
}

unsafe extern "C" fn on_stop(activity: *mut ANativeActivity) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::AppLifecycle {
            state: AppLifecycle::Background,
        });
    }
}

unsafe extern "C" fn on_destroy(activity: *mut ANativeActivity) {
    if let Some(s) = shared_from(activity) {
        s.inner.lock().unwrap().quit = true;
        s.cv.notify_all();
        let ptr = (*activity).instance as *const Shared;
        if !ptr.is_null() {
            drop(Arc::from_raw(ptr));
            (*activity).instance = ptr::null_mut();
        }
    }
}

unsafe extern "C" fn on_focus(activity: *mut ANativeActivity, focused: c_int) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::WindowFocus {
            focused: focused != 0,
        });
    }
}

unsafe extern "C" fn on_window_created(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
    let Some(s) = shared_from(activity) else {
        return;
    };
    ANativeWindow_acquire(window);
    {
        let mut inner = s.inner.lock().unwrap();
        inner.window = window;
        inner.width_px = ANativeWindow_getWidth(window);
        inner.height_px = ANativeWindow_getHeight(window);
        inner.redraw = true;
        log(&format!(
            "window created {}x{} density {}",
            inner.width_px, inner.height_px, inner.density
        ));
        let scale = scale_of(inner.density);
        let size = Size::new(
            inner.width_px as f32 / scale,
            inner.height_px as f32 / scale,
        );
        inner.events.push_back(Event::WindowResize { size });
    }
    s.cv.notify_all();
}

unsafe extern "C" fn on_window_resized(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
    let Some(s) = shared_from(activity) else {
        return;
    };
    let mut inner = s.inner.lock().unwrap();
    inner.window = window;
    inner.width_px = ANativeWindow_getWidth(window);
    inner.height_px = ANativeWindow_getHeight(window);
    let scale = scale_of(inner.density);
    let size = Size::new(
        inner.width_px as f32 / scale,
        inner.height_px as f32 / scale,
    );
    inner.events.push_back(Event::WindowResize { size });
    s.cv.notify_all();
}

unsafe extern "C" fn on_redraw(activity: *mut ANativeActivity, _window: *mut ANativeWindow) {
    if let Some(s) = shared_from(activity) {
        s.push(Event::RedrawRequested);
    }
}

unsafe extern "C" fn on_window_destroyed(
    activity: *mut ANativeActivity,
    window: *mut ANativeWindow,
) {
    if let Some(s) = shared_from(activity) {
        let mut inner = s.inner.lock().unwrap();
        if inner.window == window {
            inner.window = ptr::null_mut();
        }
        ANativeWindow_release(window);
    }
}

unsafe extern "C" fn on_queue_created(activity: *mut ANativeActivity, queue: *mut AInputQueue) {
    let Some(s) = shared_from(activity) else {
        return;
    };
    let looper = ALooper_forThread();
    let data = Arc::into_raw(s.clone()) as *mut c_void;
    AInputQueue_attachLooper(queue, looper, INPUT_LOOPER_ID, Some(input_cb), data);
    s.inner.lock().unwrap().queue = queue;
}

unsafe extern "C" fn on_queue_destroyed(activity: *mut ANativeActivity, queue: *mut AInputQueue) {
    AInputQueue_detachLooper(queue);
    if let Some(s) = shared_from(activity) {
        s.inner.lock().unwrap().queue = ptr::null_mut();
    }
}

unsafe extern "C" fn on_content_rect(activity: *mut ANativeActivity, rect: *const ARect) {
    let Some(s) = shared_from(activity) else {
        return;
    };
    if rect.is_null() {
        return;
    }
    let mut inner = s.inner.lock().unwrap();
    let scale = scale_of(inner.density);
    let r = &*rect;
    inner.safe = Insets {
        left: r.left as f32 / scale,
        top: r.top as f32 / scale,
        right: ((inner.width_px - r.right).max(0) as f32) / scale,
        bottom: ((inner.height_px - r.bottom).max(0) as f32) / scale,
    };
    let safe = inner.safe;
    let ime = inner.ime;
    inner.events.push_back(Event::InsetsChanged { safe, ime });
    s.cv.notify_all();
}

unsafe extern "C" fn on_config(activity: *mut ANativeActivity) {
    let Some(s) = shared_from(activity) else {
        return;
    };
    let mut inner = s.inner.lock().unwrap();
    refresh_config(&mut inner);
    s.cv.notify_all();
}

unsafe extern "C" fn input_cb(_fd: c_int, _events: c_int, data: *mut c_void) -> c_int {
    let ptr = data as *const Shared;
    if ptr.is_null() {
        return 1;
    }
    Arc::increment_strong_count(ptr);
    let shared = Arc::from_raw(ptr);
    let queue = shared.inner.lock().unwrap().queue;
    if queue.is_null() {
        return 1;
    }
    loop {
        let mut event: *mut AInputEvent = ptr::null_mut();
        if AInputQueue_getEvent(queue, &mut event) < 0 {
            break;
        }
        if AInputQueue_preDispatchEvent(queue, event) != 0 {
            continue;
        }
        handle_input(&shared, event);
        AInputQueue_finishEvent(queue, event, 1);
    }
    1
}

fn handle_input(shared: &Shared, event: *mut AInputEvent) {
    unsafe {
        let ty = AInputEvent_getType(event);
        if ty == AINPUT_EVENT_TYPE_KEY {
            // NativeActivity delivers Back on the input queue. Java also
            // reports Back while the IME is up; `push_back` drops duplicates.
            if AKeyEvent_getKeyCode(event) == AKEYCODE_BACK
                && AKeyEvent_getAction(event) == AKEY_EVENT_ACTION_DOWN
            {
                shared.push_back();
            }
            return;
        }
        if ty != AINPUT_EVENT_TYPE_MOTION {
            return;
        }
        let action = AMotionEvent_getAction(event);
        let masked = action & AMOTION_EVENT_ACTION_MASK;
        let index = ((action >> AMOTION_EVENT_ACTION_POINTER_INDEX_SHIFT) & 0xff) as usize;
        let count = AMotionEvent_getPointerCount(event);
        let scale = {
            let inner = shared.inner.lock().unwrap();
            scale_of(inner.density)
        };
        let idx = index.min(count.saturating_sub(1));
        let id = TouchId(AMotionEvent_getPointerId(event, idx) as u64);
        let pos = Point::new(
            AMotionEvent_getX(event, idx) / scale,
            AMotionEvent_getY(event, idx) / scale,
        );
        let pressure = AMotionEvent_getPressure(event, idx);
        match masked {
            AMOTION_EVENT_ACTION_DOWN | AMOTION_EVENT_ACTION_POINTER_DOWN => {
                shared.push(Event::TouchStart { id, pos, pressure });
                let primary = {
                    let mut inner = shared.inner.lock().unwrap();
                    if !inner.primary_down {
                        inner.primary_down = true;
                        true
                    } else {
                        false
                    }
                };
                if primary {
                    shared.push(Event::PointerMove {
                        pos,
                        modifiers: Modifiers::default(),
                    });
                    shared.push(Event::PointerDown {
                        pos,
                        button: MouseButton::Left,
                        modifiers: Modifiers::default(),
                    });
                }
            }
            AMOTION_EVENT_ACTION_MOVE => {
                for i in 0..count {
                    let pid = TouchId(AMotionEvent_getPointerId(event, i) as u64);
                    let p = Point::new(
                        AMotionEvent_getX(event, i) / scale,
                        AMotionEvent_getY(event, i) / scale,
                    );
                    let pr = AMotionEvent_getPressure(event, i);
                    shared.push(Event::TouchMove {
                        id: pid,
                        pos: p,
                        pressure: pr,
                    });
                    if i == 0 {
                        shared.push(Event::PointerMove {
                            pos: p,
                            modifiers: Modifiers::default(),
                        });
                    }
                }
            }
            AMOTION_EVENT_ACTION_UP | AMOTION_EVENT_ACTION_POINTER_UP => {
                shared.push(Event::TouchEnd { id, pos });
                let last = {
                    let mut inner = shared.inner.lock().unwrap();
                    if masked == AMOTION_EVENT_ACTION_UP || count <= 1 {
                        inner.primary_down = false;
                        true
                    } else {
                        false
                    }
                };
                if last {
                    shared.push(Event::PointerUp {
                        pos,
                        button: MouseButton::Left,
                        modifiers: Modifiers::default(),
                    });
                }
            }
            AMOTION_EVENT_ACTION_CANCEL => {
                shared.push(Event::TouchCancel { id });
                shared.inner.lock().unwrap().primary_down = false;
                shared.push(Event::PointerUp {
                    pos,
                    button: MouseButton::Left,
                    modifiers: Modifiers::default(),
                });
            }
            _ => {}
        }
    }
}

/// Platform implementation stored for the running activity.
pub struct AndroidPlatform {
    shared: Arc<Shared>,
}

impl AndroidPlatform {
    /// Connects to the activity installed by [`on_create`].
    pub fn connect() -> Result<Self> {
        Self::from_activity()
    }

    pub fn from_activity() -> Result<Self> {
        let host = app_slot().lock().unwrap();
        let Some(host) = host.as_ref() else {
            return Err(SylumoError::Platform(
                "android activity is not ready".into(),
            ));
        };
        Ok(Self {
            shared: host.shared.clone(),
        })
    }

    /// Blocks until the native window exists or the activity is destroyed.
    pub fn wait_for_window(&self) {
        let mut inner = self.shared.inner.lock().unwrap();
        while inner.window.is_null() && !inner.quit {
            inner = self.shared.cv.wait(inner).unwrap();
        }
    }

    /// Asks the activity to close after the Sylumo loop exits.
    pub fn finish(&self) {
        let activity = self.shared.inner.lock().unwrap().activity;
        if !activity.is_null() {
            unsafe { ANativeActivity_finish(activity) };
        }
    }
}

impl Platform for AndroidPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        self.wait_for_window();
        let inner = self.shared.inner.lock().unwrap();
        if inner.window.is_null() {
            return Err(SylumoError::Platform("native window is not created".into()));
        }
        let _ = opts;
        Ok(WindowHandle(1))
    }

    fn destroy_window(&mut self, _window: WindowHandle) {}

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
        let mut inner = self.shared.inner.lock().unwrap();
        inner
            .events
            .drain(..)
            .map(|e| (Some(WindowHandle(1)), e))
            .collect()
    }

    fn wait_window_events(
        &mut self,
        timeout_ms: Option<u64>,
    ) -> Vec<(Option<WindowHandle>, Event)> {
        let mut inner = self.shared.inner.lock().unwrap();
        if inner.events.is_empty() && !inner.quit {
            inner = match timeout_ms {
                Some(ms) => {
                    self.shared
                        .cv
                        .wait_timeout(inner, Duration::from_millis(ms))
                        .unwrap()
                        .0
                }
                None => self.shared.cv.wait(inner).unwrap(),
            };
        }
        if inner.quit {
            inner.events.push_back(Event::WindowClose);
        }
        inner
            .events
            .drain(..)
            .map(|e| (Some(WindowHandle(1)), e))
            .collect()
    }

    fn set_title(&mut self, _window: WindowHandle, _title: &str) {}

    fn set_size(&mut self, _window: WindowHandle, _size: Size) {}

    fn present(&mut self, _window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        let window = self.shared.inner.lock().unwrap().window;
        if window.is_null() {
            return Ok(());
        }
        unsafe {
            let w = fb.width() as i32;
            let h = fb.height() as i32;
            ANativeWindow_setBuffersGeometry(window, w, h, WINDOW_FORMAT_RGBA_8888);
            let mut buf = ANativeWindow_Buffer {
                width: 0,
                height: 0,
                stride: 0,
                format: 0,
                bits: ptr::null_mut(),
                reserved: [0; 6],
            };
            let mut dirty = ARect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            if let Some(d) = fb.dirty() {
                dirty.left = d.left().max(0.0) as i32;
                dirty.top = d.top().max(0.0) as i32;
                dirty.right = d.right().min(w as f32) as i32;
                dirty.bottom = d.bottom().min(h as f32) as i32;
            }
            if ANativeWindow_lock(window, &mut buf, &mut dirty) != 0 {
                return Err(SylumoError::Platform("ANativeWindow_lock failed".into()));
            }
            copy_rgba(fb, &buf, &dirty);
            ANativeWindow_unlockAndPost(window);
        }
        Ok(())
    }

    fn request_redraw(&mut self, _window: WindowHandle) {
        self.shared.push(Event::RedrawRequested);
    }

    fn size(&self, _window: WindowHandle) -> Size {
        let inner = self.shared.inner.lock().unwrap();
        let scale = scale_of(inner.density);
        Size::new(
            inner.width_px.max(1) as f32 / scale,
            inner.height_px.max(1) as f32 / scale,
        )
    }

    fn scale(&self, _window: WindowHandle) -> Scale {
        let inner = self.shared.inner.lock().unwrap();
        Scale::new(scale_of(inner.density))
    }

    fn physical_framebuffer(&self) -> bool {
        true
    }

    fn clipboard_get(&mut self) -> Option<String> {
        let jni = self.shared.inner.lock().unwrap().jni.as_ref().map(|j| Jni {
            vm: j.vm,
            activity: j.activity,
        });
        if let Some(j) = jni {
            let name = CString::new("sylumoClipboardGet").unwrap();
            if let Some(s) = unsafe { j.call_string(&name) } {
                return Some(s);
            }
        }
        self.shared.inner.lock().unwrap().clipboard.clone()
    }

    fn clipboard_set(&mut self, text: &str) {
        self.shared.inner.lock().unwrap().clipboard = Some(text.to_string());
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoClipboardSet").unwrap();
            let sig = CString::new("(Ljava/lang/String;)V").unwrap();
            unsafe { j.call_void_string(&name, &sig, text) };
        }
    }

    fn prefers_dark(&self) -> bool {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoPrefersDark").unwrap();
            if unsafe { j.call_bool(&name) } {
                return true;
            }
        }
        self.shared.inner.lock().unwrap().dark
    }

    fn safe_insets(&self, _window: WindowHandle) -> Insets {
        pull_insets(&self.shared);
        self.shared.inner.lock().unwrap().safe
    }

    fn ime_insets(&self, _window: WindowHandle) -> Insets {
        pull_insets(&self.shared);
        self.shared.inner.lock().unwrap().ime
    }

    fn show_soft_keyboard(&mut self, _window: WindowHandle) {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoShowKeyboard").unwrap();
            let sig = CString::new("()V").unwrap();
            unsafe { j.call_void(&name, &sig) };
        }
    }

    fn hide_soft_keyboard(&mut self, _window: WindowHandle) {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoHideKeyboard").unwrap();
            let sig = CString::new("()V").unwrap();
            unsafe { j.call_void(&name, &sig) };
        }
    }

    fn open_url(&mut self, url: &str) -> bool {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoOpenUrl").unwrap();
            let sig = CString::new("(Ljava/lang/String;)V").unwrap();
            unsafe { j.call_void_string(&name, &sig, url) };
            true
        } else {
            false
        }
    }

    fn note_file_widget(&mut self, widget: sylumo_core::util::WidgetId) {
        self.shared.inner.lock().unwrap().file_widget = Some(widget);
    }

    fn open_file_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoOpenFile").unwrap();
            let sig = CString::new("()V").unwrap();
            unsafe { j.call_void(&name, &sig) };
        }
        None
    }

    fn open_folder_dialog(&mut self, _window: WindowHandle) -> Option<PathBuf> {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoOpenFolder").unwrap();
            let sig = CString::new("()V").unwrap();
            unsafe { j.call_void(&name, &sig) };
        }
        None
    }

    fn save_file_dialog(&mut self, _window: WindowHandle, suggested: &str) -> Option<PathBuf> {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoSaveFile").unwrap();
            let sig = CString::new("(Ljava/lang/String;)V").unwrap();
            unsafe { j.call_void_string(&name, &sig, suggested) };
        }
        None
    }

    fn set_ime_position(&mut self, _window: WindowHandle, _pos: Point) {}

    fn a11y_dump_path(&self) -> Option<PathBuf> {
        let j = clone_jni(&self.shared)?;
        let name = CString::new("sylumoFilesDir").unwrap();
        let dir = unsafe { j.call_string(&name) }?;
        if dir.is_empty() {
            return None;
        }
        Some(PathBuf::from(dir).join("sylumo-a11y.json"))
    }

    fn publish_a11y_label(&mut self, label: &str) {
        if let Some(j) = clone_jni(&self.shared) {
            let name = CString::new("sylumoSetA11yLabel").unwrap();
            let sig = CString::new("(Ljava/lang/String;)V").unwrap();
            unsafe { j.call_void_string(&name, &sig, label) };
        }
    }
}

fn clone_jni(shared: &Shared) -> Option<Jni> {
    shared.inner.lock().unwrap().jni.as_ref().map(|j| Jni {
        vm: j.vm,
        activity: j.activity,
    })
}

fn pull_insets(shared: &Shared) {
    let Some(j) = clone_jni(shared) else { return };
    let top = unsafe { j.call_int(&CString::new("sylumoInsetTop").unwrap()) };
    let bottom = unsafe { j.call_int(&CString::new("sylumoInsetBottom").unwrap()) };
    let left = unsafe { j.call_int(&CString::new("sylumoInsetLeft").unwrap()) };
    let right = unsafe { j.call_int(&CString::new("sylumoInsetRight").unwrap()) };
    let ime = unsafe { j.call_int(&CString::new("sylumoImeBottom").unwrap()) };
    let mut inner = shared.inner.lock().unwrap();
    let scale = scale_of(inner.density);
    inner.safe = Insets {
        top: top as f32 / scale,
        bottom: bottom as f32 / scale,
        left: left as f32 / scale,
        right: right as f32 / scale,
    };
    inner.ime = Insets {
        bottom: ime as f32 / scale,
        ..Insets::ZERO
    };
}

unsafe fn copy_rgba(fb: &Framebuffer, buf: &ANativeWindow_Buffer, dirty: &ARect) {
    if buf.bits.is_null() {
        return;
    }
    let src = fb.pixels();
    let fw = fb.width() as i32;
    let fh = fb.height() as i32;
    let dst = buf.bits as *mut u8;
    let x0 = dirty.left.clamp(0, buf.width.min(fw));
    let y0 = dirty.top.clamp(0, buf.height.min(fh));
    let x1 = dirty.right.clamp(0, buf.width.min(fw));
    let y1 = dirty.bottom.clamp(0, buf.height.min(fh));
    for y in y0..y1 {
        for x in x0..x1 {
            let si = ((y * fw + x) * 4) as usize;
            let di = ((y * buf.stride + x) * 4) as usize;
            if si + 3 >= src.len() {
                continue;
            }
            let out = dst.add(di);
            if buf.format == WINDOW_FORMAT_RGBA_8888 || buf.format == WINDOW_FORMAT_RGBX_8888 {
                *out = src[si];
                *out.add(1) = src[si + 1];
                *out.add(2) = src[si + 2];
                *out.add(3) = if buf.format == WINDOW_FORMAT_RGBX_8888 {
                    255
                } else {
                    src[si + 3]
                };
            }
        }
    }
}

/// Keeps JNI entry points alive when linking the example cdylib.
pub fn keep_jni() {
    let _ = Java_dev_sylumo_SylumoActivity_nativeCommitText as unsafe extern "system" fn(_, _, _);
    let _ = Java_dev_sylumo_SylumoActivity_nativePreedit as unsafe extern "system" fn(_, _, _);
    let _ = Java_dev_sylumo_SylumoActivity_nativeFilePicked as unsafe extern "system" fn(_, _, _);
    let _ = Java_dev_sylumo_SylumoActivity_nativeInsetsChanged as unsafe extern "system" fn(_, _);
    let _ = Java_dev_sylumo_SylumoActivity_nativeBack as unsafe extern "system" fn(_, _);
    let _ =
        Java_dev_sylumo_SylumoActivity_nativeA11yActivate as unsafe extern "system" fn(_, _, _, _);
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativeCommitText(
    env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
    text: crate::jni_sys::jstring,
) {
    if let Some(s) = jstring_owned(env, text) {
        if let Some(host) = app_slot().lock().unwrap().as_ref() {
            host.shared.push(Event::ImeCommit { text: s });
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativePreedit(
    env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
    text: crate::jni_sys::jstring,
) {
    if let Some(s) = jstring_owned(env, text) {
        if let Some(host) = app_slot().lock().unwrap().as_ref() {
            host.shared.push(Event::ImePreedit { text: s });
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativeFilePicked(
    env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
    path: crate::jni_sys::jstring,
) {
    if let Some(s) = jstring_owned(env, path) {
        if let Some(host) = app_slot().lock().unwrap().as_ref() {
            let widget = host
                .shared
                .inner
                .lock()
                .unwrap()
                .file_widget
                .unwrap_or(sylumo_core::util::WidgetId(0));
            if !s.is_empty() {
                host.shared.push(Event::FileDialog { widget, path: s });
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativeInsetsChanged(
    _env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
) {
    if let Some(host) = app_slot().lock().unwrap().as_ref() {
        pull_insets(&host.shared);
        let inner = host.shared.inner.lock().unwrap();
        let ev = Event::InsetsChanged {
            safe: inner.safe,
            ime: inner.ime,
        };
        drop(inner);
        host.shared.push(ev);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativeBack(
    _env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
) {
    if let Some(host) = app_slot().lock().unwrap().as_ref() {
        host.shared.push_back();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_dev_sylumo_SylumoActivity_nativeA11yActivate(
    _env: crate::jni_sys::JNIEnv,
    _cls: crate::jni_sys::jobject,
    x: f32,
    y: f32,
) {
    if let Some(host) = app_slot().lock().unwrap().as_ref() {
        let pos = Point::new(x, y);
        host.shared.push(Event::PointerMove {
            pos,
            modifiers: Modifiers::default(),
        });
        host.shared.push(Event::PointerDown {
            pos,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
        host.shared.push(Event::PointerUp {
            pos,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
    }
}
