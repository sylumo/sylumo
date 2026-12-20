//! Objective-C runtime + UIKit / CoreGraphics / QuartzCore FFI.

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

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGPoint {
    pub x: c_double,
    pub y: c_double,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGSize {
    pub width: c_double,
    pub height: c_double,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct UIEdgeInsets {
    pub top: c_double,
    pub left: c_double,
    pub bottom: c_double,
    pub right: c_double,
}

#[link(name = "objc", kind = "framework")]
unsafe extern "C-unwind" {
    pub fn objc_getClass(name: *const u8) -> Class;
    pub fn sel_registerName(name: *const u8) -> Sel;
    pub fn objc_allocateClassPair(superclass: Class, name: *const u8, extra_bytes: usize) -> Class;
    pub fn objc_registerClassPair(cls: Class);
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
    pub fn msg_send_id_id(receiver: Id, sel: Sel, arg: Id) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_f64(receiver: Id, sel: Sel) -> c_double;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_i64(receiver: Id, sel: Sel) -> i64;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_bool(receiver: Id, sel: Sel) -> bool;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_rect(receiver: Id, sel: Sel) -> CGRect;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_insets(receiver: Id, sel: Sel) -> UIEdgeInsets;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_rect(receiver: Id, sel: Sel, rect: CGRect);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_rect(receiver: Id, sel: Sel, rect: CGRect) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_point_id(receiver: Id, sel: Sel, view: Id) -> CGPoint;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_sel_id_bool(receiver: Id, sel: Sel, a: Sel, b: Id, c: bool) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_id_sel(receiver: Id, sel: Sel, a: Id, b: Sel) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_id_id(receiver: Id, sel: Sel, a: Id, b: Id);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_id_bool_id(receiver: Id, sel: Sel, a: Id, animated: bool, completion: Id);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_id_i64(receiver: Id, sel: Sel, a: Id, mode: i64) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_id_sel_u64(receiver: Id, sel: Sel, target: Id, action: Sel, events: u64);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_id_sel_id_id(receiver: Id, sel: Sel, a: Id, b: Sel, c: Id, d: Id);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_id_i64(receiver: Id, sel: Sel, arg: i64) -> Id;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_bool_id(receiver: Id, sel: Sel, a: bool, b: Id);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_u64(receiver: Id, sel: Sel) -> u64;
    #[link_name = "objc_msgSend"]
    pub fn msg_send_void_u64(receiver: Id, sel: Sel, arg: u64);
    #[link_name = "objc_msgSend"]
    pub fn msg_send_i64_id(receiver: Id, sel: Sel, arg: Id) -> i64;
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    pub fn UIApplicationMain(
        argc: c_int,
        argv: *mut *mut c_char,
        principal: Id,
        delegate: Id,
    ) -> c_int;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    pub fn CGBitmapContextCreateImage(ctx: *mut c_void) -> *mut c_void;
    pub fn CGContextDrawImage(ctx: *mut c_void, rect: CGRect, image: *mut c_void);
    pub fn CGImageRelease(image: *mut c_void);
    pub fn CGContextRelease(ctx: *mut c_void);
    pub fn CGColorSpaceRelease(space: *mut c_void);
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    pub fn UIGraphicsGetCurrentContext() -> *mut c_void;
    pub fn UIAccessibilityConvertFrameToScreenCoordinates(rect: CGRect, view: Id) -> CGRect;
    pub fn UIAccessibilityPostNotification(notification: u32, argument: Id);
}

pub const UI_ACCESSIBILITY_LAYOUT_CHANGED: u32 = 1001;
pub const UI_ACCESSIBILITY_TRAIT_BUTTON: u64 = 1 << 0;
pub const UI_ACCESSIBILITY_TRAIT_LINK: u64 = 1 << 1;
pub const UI_ACCESSIBILITY_TRAIT_IMAGE: u64 = 1 << 2;
pub const UI_ACCESSIBILITY_TRAIT_STATIC_TEXT: u64 = 1 << 6;
pub const UI_ACCESSIBILITY_TRAIT_NOT_ENABLED: u64 = 1 << 8;
pub const OBJC_ASSOCIATION_RETAIN_NONATOMIC: c_uint = 1;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    pub fn NSTemporaryDirectory() -> Id;
}

pub const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
pub const K_CG_BITMAP_BYTE_ORDER_32_BIG: u32 = 4 << 12;
