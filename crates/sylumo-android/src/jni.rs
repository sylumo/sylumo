//! Minimal JNI helpers for IME, clipboard, insets, files, and URLs.

use crate::jni_sys::*;
use std::ffi::{CStr, CString};
use std::os::raw::c_void;
use std::ptr;

pub struct Jni {
    pub vm: JavaVM,
    pub activity: jobject,
}

impl Jni {
    /// `env` must be the JNI context of the calling thread, typically `ANativeActivity.env`.
    pub fn with_env(vm: JavaVM, env: JNIEnv, activity: jobject) -> Self {
        let activity = unsafe { promote_global_env(env, activity) }
            .or_else(|| unsafe { promote_global(vm, activity) })
            .unwrap_or(activity);
        Self { vm, activity }
    }

    pub unsafe fn env(&self) -> Option<JNIEnv> {
        if self.vm.is_null() {
            return None;
        }
        let invoke = *(self.vm as *mut *const JNIInvokeInterface);
        if invoke.is_null() {
            return None;
        }
        let mut env: JNIEnv = ptr::null_mut();
        let get_env = (*invoke).GetEnv;
        let rc = get_env(
            self.vm,
            &mut env as *mut JNIEnv as *mut *mut c_void,
            0x0001_0006,
        );
        if rc == 0 && !env.is_null() {
            return Some(env);
        }
        let attach = (*invoke).AttachCurrentThread;
        if attach(self.vm, &mut env, ptr::null_mut()) == 0 && !env.is_null() {
            Some(env)
        } else {
            None
        }
    }

    unsafe fn iface(env: JNIEnv) -> Option<&'static JNINativeInterface> {
        if env.is_null() {
            return None;
        }
        let table = *(env as *mut *const JNINativeInterface);
        if table.is_null() { None } else { Some(&*table) }
    }

    pub unsafe fn call_void(&self, name: &CStr, sig: &CStr) {
        let Some(env) = self.env() else { return };
        let Some(iface) = Self::iface(env) else {
            return;
        };
        let cls = (iface.GetObjectClass)(env, self.activity);
        if cls.is_null() {
            return;
        }
        let mid = (iface.GetMethodID)(env, cls, name.as_ptr(), sig.as_ptr());
        if mid.is_null() || (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
            (iface.DeleteLocalRef)(env, cls);
            return;
        }
        (iface.CallVoidMethod)(env, self.activity, mid);
        if (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
        }
        (iface.DeleteLocalRef)(env, cls);
    }

    pub unsafe fn call_void_string(&self, name: &CStr, sig: &CStr, value: &str) {
        let Some(env) = self.env() else { return };
        let Some(iface) = Self::iface(env) else {
            return;
        };
        let cls = (iface.GetObjectClass)(env, self.activity);
        if cls.is_null() {
            return;
        }
        let mid = (iface.GetMethodID)(env, cls, name.as_ptr(), sig.as_ptr());
        let c = CString::new(value).unwrap_or_else(|_| CString::new("").unwrap());
        let jstr = (iface.NewStringUTF)(env, c.as_ptr());
        if !mid.is_null() {
            (iface.CallVoidMethod)(env, self.activity, mid, jstr);
        }
        if (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
        }
        if !jstr.is_null() {
            (iface.DeleteLocalRef)(env, jstr);
        }
        (iface.DeleteLocalRef)(env, cls);
    }

    pub unsafe fn call_bool(&self, name: &CStr) -> bool {
        let Some(env) = self.env() else { return false };
        let Some(iface) = Self::iface(env) else {
            return false;
        };
        let cls = (iface.GetObjectClass)(env, self.activity);
        if cls.is_null() {
            return false;
        }
        let sig = CString::new("()Z").unwrap();
        let mid = (iface.GetMethodID)(env, cls, name.as_ptr(), sig.as_ptr());
        let mut out = false;
        if !mid.is_null() {
            out = (iface.CallBooleanMethod)(env, self.activity, mid) != 0;
        }
        if (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
        }
        (iface.DeleteLocalRef)(env, cls);
        out
    }

    pub unsafe fn call_int(&self, name: &CStr) -> i32 {
        let Some(env) = self.env() else { return 0 };
        let Some(iface) = Self::iface(env) else {
            return 0;
        };
        let cls = (iface.GetObjectClass)(env, self.activity);
        if cls.is_null() {
            return 0;
        }
        let sig = CString::new("()I").unwrap();
        let mid = (iface.GetMethodID)(env, cls, name.as_ptr(), sig.as_ptr());
        let mut out = 0;
        if !mid.is_null() {
            out = (iface.CallIntMethod)(env, self.activity, mid);
        }
        if (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
        }
        (iface.DeleteLocalRef)(env, cls);
        out
    }

    pub unsafe fn call_string(&self, name: &CStr) -> Option<String> {
        let Some(env) = self.env() else { return None };
        let Some(iface) = Self::iface(env) else {
            return None;
        };
        let cls = (iface.GetObjectClass)(env, self.activity);
        if cls.is_null() {
            return None;
        }
        let sig = CString::new("()Ljava/lang/String;").unwrap();
        let mid = (iface.GetMethodID)(env, cls, name.as_ptr(), sig.as_ptr());
        if mid.is_null() {
            (iface.ExceptionClear)(env);
            (iface.DeleteLocalRef)(env, cls);
            return None;
        }
        let obj = (iface.CallObjectMethod)(env, self.activity, mid);
        if (iface.ExceptionCheck)(env) != 0 {
            (iface.ExceptionClear)(env);
            (iface.DeleteLocalRef)(env, cls);
            return None;
        }
        let result = jstring_to_string(env, iface, obj);
        if !obj.is_null() {
            (iface.DeleteLocalRef)(env, obj);
        }
        (iface.DeleteLocalRef)(env, cls);
        result
    }
}

unsafe fn jstring_to_string(env: JNIEnv, iface: &JNINativeInterface, s: jstring) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let chars = (iface.GetStringUTFChars)(env, s, ptr::null_mut());
    if chars.is_null() {
        return None;
    }
    let out = CStr::from_ptr(chars).to_string_lossy().into_owned();
    (iface.ReleaseStringUTFChars)(env, s, chars);
    Some(out)
}

unsafe fn promote_global_env(env: JNIEnv, local: jobject) -> Option<jobject> {
    if env.is_null() || local.is_null() {
        return None;
    }
    let table = *(env as *mut *const JNINativeInterface);
    if table.is_null() {
        return None;
    }
    let global = ((*table).NewGlobalRef)(env, local);
    if global.is_null() { None } else { Some(global) }
}

unsafe fn promote_global(vm: JavaVM, local: jobject) -> Option<jobject> {
    if vm.is_null() || local.is_null() {
        return None;
    }
    let invoke = *(vm as *mut *const JNIInvokeInterface);
    if invoke.is_null() {
        return None;
    }
    let mut env: JNIEnv = ptr::null_mut();
    let get_env = (*invoke).GetEnv;
    if get_env(vm, &mut env as *mut JNIEnv as *mut *mut c_void, 0x0001_0006) != 0 || env.is_null() {
        return None;
    }
    promote_global_env(env, local)
}

pub fn jstring_owned(env: JNIEnv, s: jstring) -> Option<String> {
    unsafe {
        if env.is_null() {
            return None;
        }
        let table = *(env as *mut *const JNINativeInterface);
        if table.is_null() {
            return None;
        }
        jstring_to_string(env, &*table, s)
    }
}
