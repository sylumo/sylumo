//! Objective-C runtime + AppKit/Cocoa FFI (no `objc` / `cocoa` crates). Linked to the system frameworks.
//!
//! # Safety
//! All symbols follow Apple calling conventions; callers must retain/release correctly and send messages only to valid objects.

#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    improper_ctypes,
    clashing_extern_declarations
)]

use std::os::raw::{c_char, c_double, c_int, c_uint, c_void};

pub type Id = *mut c_void;
pub type Class = *mut c_void;
pub type Sel = *const c_char;
pub type IMP = usize;

pub const YES: bool = true;
pub const NO: bool = false;

// `objc_msgSend` is declared per signature via `#[link_name = "objc_msgSend"]`.
#[link(name = "objc", kind = "framework")]
unsafe extern "C-unwind" {
    pub fn objc_getProtocol(name: *const u8) -> *mut c_void;
    pub fn class_addProtocol(cls: Class, protocol: *mut c_void) -> bool;
    pub fn objc_getClass(name: *const u8) -> Class;
    pub fn sel_registerName(name: *const u8) -> Sel;
    pub fn objc_allocateClassPair(superclass: Class, name: *const u8, extra_bytes: usize) -> Class;
    pub fn objc_registerClassPair(cls: Class);
    /// `types` is a NUL-terminated Objective-C type-encoding string.
    pub fn class_addMethod(cls: Class, name: Sel, imp: IMP, types: *const u8) -> bool;
    pub fn objc_setAssociatedObject(object: Id, key: *const c_void, value: Id, policy: c_uint);
    pub fn objc_getAssociatedObject(object: Id, key: *const c_void) -> Id;
}

#[link(name = "objc", kind = "framework")]
unsafe extern "C-unwind" {
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id(receiver: Id, sel: Sel) -> Id;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void(receiver: Id, sel: Sel);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_bool(receiver: Id, sel: Sel, arg: bool);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_id(receiver: Id, sel: Sel, arg: Id);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_sel(receiver: Id, sel: Sel, arg: Sel);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_u64(receiver: Id, sel: Sel, arg: u64);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_u64_u64(receiver: Id, sel: Sel, a: u64, b: u64);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_rect(receiver: Id, sel: Sel, rect: NSRect);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_f64_f64(receiver: Id, sel: Sel, w: c_double, h: c_double);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_u64(receiver: Id, sel: Sel) -> u64;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_isize(receiver: Id, sel: Sel) -> isize;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_id(receiver: Id, sel: Sel, arg: Id) -> Id;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_sel(receiver: Id, sel: Sel, a: Sel, b: Id) -> Id;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_point(receiver: Id, sel: Sel) -> NSPoint;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_point(receiver: Id, sel: Sel, point: NSPoint);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_event(receiver: Id, sel: Sel, event: Id);

    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_id_id(receiver: Id, sel: Sel, a: Id, b: Id) -> Id;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_bool_id(receiver: Id, sel: Sel, arg: Id) -> bool;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_f64(receiver: Id, sel: Sel, arg: c_double) -> Id;

    /// `-[NSWindow convertRectToScreen:]`: returning a struct larger than 16 bytes uses the `_stret` entry point only on x86_64.
    #[cfg_attr(target_arch = "x86_64", link_name = "objc_msgSend_stret")]
    #[cfg_attr(not(target_arch = "x86_64"), link_name = "objc_msgSend")]
    pub fn msg_send_rect_rect(receiver: Id, sel: Sel, rect: NSRect) -> NSRect;

    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_u64_id_id(
        receiver: Id,
        sel: Sel,
        mask: u64,
        until: Id,
        mode: Id,
        dequeue: bool,
    ) -> Id;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSPoint {
    pub x: c_double,
    pub y: c_double,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSSize {
    pub width: c_double,
    pub height: c_double,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSRect {
    pub origin: NSPoint,
    pub size: NSSize,
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C-unwind" {
    pub fn NSMakeRect(x: c_double, y: c_double, w: c_double, h: c_double) -> NSRect;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C-unwind" {
    pub fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const u8,
        size: usize,
        release: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize)>,
    ) -> *mut c_void;
    pub fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
        provider: *mut c_void,
        decode: *const c_double,
        should_interpolate: bool,
        intent: c_int,
    ) -> *mut c_void;
    pub fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    pub fn CGContextDrawImage(c: *mut c_void, rect: CGRect, image: *mut c_void);
    pub fn CGContextSaveGState(c: *mut c_void);
    pub fn CGContextRestoreGState(c: *mut c_void);
    pub fn CGContextTranslateCTM(c: *mut c_void, tx: c_double, ty: c_double);
    pub fn CGContextScaleCTM(c: *mut c_void, sx: c_double, sy: c_double);
    pub fn CGImageRelease(image: *mut c_void);
    pub fn CGColorSpaceRelease(space: *mut c_void);
    pub fn CGDataProviderRelease(provider: *mut c_void);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CGPoint {
    pub x: c_double,
    pub y: c_double,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CGSize {
    pub width: c_double,
    pub height: c_double,
}

pub const NSBackingStoreBuffered: u64 = 2;
pub const NSWindowStyleMaskTitled: u64 = 1 << 0;
pub const NSWindowStyleMaskClosable: u64 = 1 << 1;
pub const NSWindowStyleMaskMiniaturizable: u64 = 1 << 2;
pub const NSWindowStyleMaskResizable: u64 = 1 << 3;

pub const NSApplicationActivationPolicyRegular: isize = 0;

pub const NSEventMaskAny: u64 = u64::MAX;
pub const NSEventMaskKeyDown: u64 = 1 << 10;
pub const NSEventMaskKeyUp: u64 = 1 << 11;
pub const NSEventMaskLeftMouseDown: u64 = 1 << 1;
pub const NSEventMaskLeftMouseUp: u64 = 1 << 2;
pub const NSEventMaskRightMouseDown: u64 = 1 << 3;
pub const NSEventMaskRightMouseUp: u64 = 1 << 4;
pub const NSEventMaskOtherMouseDown: u64 = 1 << 25;
pub const NSEventMaskOtherMouseUp: u64 = 1 << 26;
pub const NSEventMaskMouseMoved: u64 = 1 << 5;
pub const NSEventMaskScrollWheel: u64 = 1 << 22;
pub const NSEventMaskLeftMouseDragged: u64 = 1 << 6;

/// `NSRange` (location, length) as `NSUInteger`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSRange {
    pub location: usize,
    pub length: usize,
}

/// `NSNotFound`.
pub const NSNotFound: usize = isize::MAX as usize;

pub const NSUTF8StringEncoding: u64 = 4;
pub const OBJC_ASSOCIATION_ASSIGN: c_uint = 0;

pub const kCGImageAlphaPremultipliedLast: u32 = 1;
pub const kCGRenderingIntentDefault: c_int = 0;

pub const NSKeyDown: u64 = 10;
pub const NSKeyUp: u64 = 11;
pub const NSLeftMouseDown: u64 = 1;
pub const NSLeftMouseUp: u64 = 2;
pub const NSRightMouseDown: u64 = 3;
pub const NSRightMouseUp: u64 = 4;
pub const NSOtherMouseDown: u64 = 25;
pub const NSOtherMouseUp: u64 = 26;
pub const NSMouseMoved: u64 = 5;
pub const NSScrollWheel: u64 = 22;
pub const NSLeftMouseDragged: u64 = 6;
