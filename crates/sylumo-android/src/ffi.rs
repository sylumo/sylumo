//! Hand-written NDK bindings. No `ndk` / `android-activity` crates.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use crate::jni_sys::{JNIEnv, JavaVM, jobject};
use std::os::raw::{c_char, c_int, c_void};

pub enum ANativeWindowOpaque {}
pub enum AInputQueueOpaque {}
pub enum AInputEventOpaque {}
pub enum ALooperOpaque {}
pub enum AConfigurationOpaque {}
pub enum AAssetManagerOpaque {}

pub type ANativeWindow = ANativeWindowOpaque;
pub type AInputQueue = AInputQueueOpaque;
pub type AInputEvent = AInputEventOpaque;
pub type ALooper = ALooperOpaque;
pub type AConfiguration = AConfigurationOpaque;
pub type AAssetManager = AAssetManagerOpaque;

#[repr(C)]
pub struct ARect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct ANativeWindow_Buffer {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub format: i32,
    pub bits: *mut c_void,
    pub reserved: [u32; 6],
}

pub type ALooper_callbackFunc =
    Option<unsafe extern "C" fn(fd: c_int, events: c_int, data: *mut c_void) -> c_int>;

#[repr(C)]
pub struct ANativeActivityCallbacks {
    pub onStart: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onResume: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onSaveInstanceState:
        Option<unsafe extern "C" fn(*mut ANativeActivity, *mut usize) -> *mut c_void>,
    pub onPause: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onStop: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onDestroy: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onWindowFocusChanged: Option<unsafe extern "C" fn(*mut ANativeActivity, c_int)>,
    pub onNativeWindowCreated:
        Option<unsafe extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    pub onNativeWindowResized:
        Option<unsafe extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    pub onNativeWindowRedrawNeeded:
        Option<unsafe extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    pub onNativeWindowDestroyed:
        Option<unsafe extern "C" fn(*mut ANativeActivity, *mut ANativeWindow)>,
    pub onInputQueueCreated: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut AInputQueue)>,
    pub onInputQueueDestroyed: Option<unsafe extern "C" fn(*mut ANativeActivity, *mut AInputQueue)>,
    pub onContentRectChanged: Option<unsafe extern "C" fn(*mut ANativeActivity, *const ARect)>,
    pub onConfigurationChanged: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
    pub onLowMemory: Option<unsafe extern "C" fn(*mut ANativeActivity)>,
}

#[repr(C)]
pub struct ANativeActivity {
    pub callbacks: *mut ANativeActivityCallbacks,
    pub vm: JavaVM,
    pub env: JNIEnv,
    pub clazz: jobject,
    pub internalDataPath: *const c_char,
    pub externalDataPath: *const c_char,
    pub sdkVersion: i32,
    pub instance: *mut c_void,
    pub assetManager: *mut AAssetManager,
    pub obbPath: *const c_char,
}

pub const WINDOW_FORMAT_RGBA_8888: i32 = 1;
pub const WINDOW_FORMAT_RGBX_8888: i32 = 2;
pub const AINPUT_EVENT_TYPE_KEY: i32 = 1;
pub const AINPUT_EVENT_TYPE_MOTION: i32 = 2;
pub const AKEY_EVENT_ACTION_DOWN: i32 = 0;
pub const AKEYCODE_BACK: i32 = 4;
pub const AMOTION_EVENT_ACTION_MASK: i32 = 0xff;
pub const AMOTION_EVENT_ACTION_POINTER_INDEX_SHIFT: i32 = 8;
pub const AMOTION_EVENT_ACTION_DOWN: i32 = 0;
pub const AMOTION_EVENT_ACTION_UP: i32 = 1;
pub const AMOTION_EVENT_ACTION_MOVE: i32 = 2;
pub const AMOTION_EVENT_ACTION_CANCEL: i32 = 3;
pub const AMOTION_EVENT_ACTION_POINTER_DOWN: i32 = 5;
pub const AMOTION_EVENT_ACTION_POINTER_UP: i32 = 6;
pub const ACONFIGURATION_ORIENTATION_PORT: i32 = 1;
pub const ACONFIGURATION_UI_MODE_NIGHT_YES: i32 = 2;
pub const ALOOPER_PREPARE_ALLOW_NON_CALLBACKS: i32 = 1;
pub const ANDROID_LOG_INFO: i32 = 4;
pub const ANDROID_LOG_ERROR: i32 = 6;
pub const INPUT_LOOPER_ID: i32 = 1;

#[link(name = "android")]
unsafe extern "C" {
    pub fn ANativeWindow_acquire(window: *mut ANativeWindow);
    pub fn ANativeWindow_release(window: *mut ANativeWindow);
    pub fn ANativeWindow_getWidth(window: *mut ANativeWindow) -> i32;
    pub fn ANativeWindow_getHeight(window: *mut ANativeWindow) -> i32;
    pub fn ANativeWindow_setBuffersGeometry(
        window: *mut ANativeWindow,
        width: i32,
        height: i32,
        format: i32,
    ) -> i32;
    pub fn ANativeWindow_lock(
        window: *mut ANativeWindow,
        out: *mut ANativeWindow_Buffer,
        dirty: *mut ARect,
    ) -> i32;
    pub fn ANativeWindow_unlockAndPost(window: *mut ANativeWindow) -> i32;

    pub fn AInputEvent_getType(event: *const AInputEvent) -> i32;
    pub fn AKeyEvent_getAction(event: *const AInputEvent) -> i32;
    pub fn AKeyEvent_getKeyCode(event: *const AInputEvent) -> i32;
    pub fn AMotionEvent_getAction(event: *const AInputEvent) -> i32;
    pub fn AMotionEvent_getPointerCount(event: *const AInputEvent) -> usize;
    pub fn AMotionEvent_getPointerId(event: *const AInputEvent, index: usize) -> i32;
    pub fn AMotionEvent_getX(event: *const AInputEvent, index: usize) -> f32;
    pub fn AMotionEvent_getY(event: *const AInputEvent, index: usize) -> f32;
    pub fn AMotionEvent_getPressure(event: *const AInputEvent, index: usize) -> f32;

    pub fn AInputQueue_attachLooper(
        queue: *mut AInputQueue,
        looper: *mut ALooper,
        ident: i32,
        callback: ALooper_callbackFunc,
        data: *mut c_void,
    );
    pub fn AInputQueue_detachLooper(queue: *mut AInputQueue);
    pub fn AInputQueue_getEvent(queue: *mut AInputQueue, out: *mut *mut AInputEvent) -> i32;
    pub fn AInputQueue_preDispatchEvent(queue: *mut AInputQueue, event: *mut AInputEvent) -> i32;
    pub fn AInputQueue_finishEvent(queue: *mut AInputQueue, event: *mut AInputEvent, handled: i32);

    pub fn ALooper_prepare(opts: i32) -> *mut ALooper;
    pub fn ALooper_forThread() -> *mut ALooper;
    pub fn ALooper_pollOnce(
        timeout_ms: i32,
        out_fd: *mut i32,
        out_events: *mut i32,
        out_data: *mut *mut c_void,
    ) -> i32;

    pub fn AConfiguration_new() -> *mut AConfiguration;
    pub fn AConfiguration_delete(config: *mut AConfiguration);
    pub fn AConfiguration_fromAssetManager(out: *mut AConfiguration, am: *mut AAssetManager);
    pub fn AConfiguration_getDensity(config: *mut AConfiguration) -> i32;
    pub fn AConfiguration_getOrientation(config: *mut AConfiguration) -> i32;
    pub fn AConfiguration_getUiModeNight(config: *mut AConfiguration) -> i32;

    pub fn ANativeActivity_finish(activity: *mut ANativeActivity);
}

#[link(name = "log")]
unsafe extern "C" {
    pub fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}
