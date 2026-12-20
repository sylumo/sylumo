//! Optional XInput2 smooth scrolling.
//!
//! `libXi` is **not linked**: it is opened at runtime via `dlopen` (`libXi.so.6`), so sylumo still builds and runs without it (and with an empty Cargo `[dependencies]` table).
//! When the library, `XInputExtension`, or XI ≥ 2.1 is missing - or `SYLUMO_NO_XI2` is set - [`Xi2::init`] returns `None`,
//! and the backend falls back to legacy core `Button4..7` wheel events (a fixed 24 px per notch; consecutive notches are merged).
//!
//! # How it works
//! * `XI_RawMotion` is selected on the root window for all master pointers. Raw events carry scroll valuators (vertical / horizontal axes) as fractional deltas in units of the axis `increment`, so one classic wheel notch is `1.0` and a touchpad / high-resolution wheel yields many small fractions.
//! * Scroll axes come from `XIQueryDevice` (`XIScrollClass`) and are keyed by the event *source* device; they are re-queried on `XI_HierarchyChanged` (hotplug).
//! * The server still emits legacy button events for the same wheel motion; the platform drops those whose timestamp matches an already-delivered XI2 scroll (see `X11Platform::xi_scroll_time`).
//!
//! The parsing core ([`scroll_notches`]) is pure and covered by unit tests; the live event path needs a smooth-scroll device and is checked manually.

#![allow(non_camel_case_types, dead_code)]

use super::ffi::*;
use std::os::raw::{c_char, c_double, c_int, c_uchar, c_ulong, c_void};

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}
const RTLD_NOW: c_int = 2;

// XI2.h constants.
const XI_ALL_DEVICES: c_int = 0;
const XI_ALL_MASTER_DEVICES: c_int = 1;
pub const XI_HIERARCHY_CHANGED: c_int = 11;
pub const XI_RAW_MOTION: c_int = 17;
const XI_SCROLL_CLASS: c_int = 3;
const XI_SCROLL_TYPE_VERTICAL: c_int = 1;
/// Mask bytes needed for the highest selectable event (`XI_LASTEVENT` ≤ 26).
const MASK_LEN: usize = (XI_RAW_MOTION as usize >> 3) + 1;

/// Logical pixels scrolled by one classic wheel notch. Matches the legacy button path so both feel the same.
pub const SCROLL_NOTCH_PX: f32 = 24.0;

#[repr(C)]
struct XIEventMask {
    deviceid: c_int,
    mask_len: c_int,
    mask: *mut c_uchar,
}

#[repr(C)]
struct XIAnyClassInfo {
    type_: c_int,
    sourceid: c_int,
}

#[repr(C)]
struct XIScrollClassInfo {
    type_: c_int,
    sourceid: c_int,
    number: c_int,
    scroll_type: c_int,
    increment: c_double,
    flags: c_int,
}

#[repr(C)]
struct XIDeviceInfo {
    deviceid: c_int,
    name: *mut c_char,
    use_: c_int,
    attachment: c_int,
    enabled: c_int,
    num_classes: c_int,
    classes: *mut *mut XIAnyClassInfo,
}

#[repr(C)]
pub struct XIValuatorState {
    pub mask_len: c_int,
    pub mask: *mut c_uchar,
    pub values: *mut c_double,
}

/// `XIRawEvent`.
#[repr(C)]
pub struct XIRawEvent {
    pub type_: c_int,
    pub serial: c_ulong,
    pub send_event: c_int,
    pub display: *mut Display,
    pub extension: c_int,
    pub evtype: c_int,
    pub time: Time,
    pub deviceid: c_int,
    pub sourceid: c_int,
    pub detail: c_int,
    pub flags: c_int,
    pub valuators: XIValuatorState,
    pub raw_values: *mut c_double,
}

type QueryVersionFn = unsafe extern "C" fn(*mut Display, *mut c_int, *mut c_int) -> c_int;
type SelectEventsFn = unsafe extern "C" fn(*mut Display, Window, *mut XIEventMask, c_int) -> c_int;
type QueryDeviceFn = unsafe extern "C" fn(*mut Display, c_int, *mut c_int) -> *mut XIDeviceInfo;
type FreeDeviceInfoFn = unsafe extern "C" fn(*mut XIDeviceInfo);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollAxis {
    /// Valuator number (bit index in the raw-event mask).
    pub number: i32,
    /// Vertical (`true`) or horizontal axis.
    pub vertical: bool,
    pub increment: f64,
}

/// Sums scroll valuators present in a raw event.
///
/// `mask` is the valuator bitmask, and `values` are the *packed* values (one per set bit, in ascending valuator order - the XI2 wire layout).
/// Returns `(horizontal, vertical)` in notches (value / increment); the sign follows XI2 (positive = right / down).
pub fn scroll_notches(axes: &[ScrollAxis], mask: &[u8], values: &[f64]) -> (f64, f64) {
    let is_set = |n: i32| -> bool {
        n >= 0
            && mask
                .get(n as usize >> 3)
                .is_some_and(|b| b & (1 << (n & 7)) != 0)
    };
    let index_of = |n: i32| -> usize {
        let byte = n as usize >> 3;
        let mut idx: usize = mask[..byte].iter().map(|b| b.count_ones() as usize).sum();
        idx += (mask[byte] & ((1u8 << (n & 7)) - 1)).count_ones() as usize;
        idx
    };
    let (mut h, mut v) = (0.0, 0.0);
    for axis in axes {
        if !is_set(axis.number) || !(axis.increment.is_finite() && axis.increment != 0.0) {
            continue;
        }
        let Some(&raw) = values.get(index_of(axis.number)) else {
            continue;
        };
        if !raw.is_finite() {
            continue;
        }
        let notches = raw / axis.increment;
        if axis.vertical {
            v += notches;
        } else {
            h += notches;
        }
    }
    (h, v)
}

/// Converts XI2 notches (positive = right / down) into sylumo scroll deltas (`delta_y > 0` = content scrolls up,
/// `delta_x > 0` = scrolls left), in logical pixels.
pub fn notches_to_delta(h: f64, v: f64) -> (f32, f32) {
    (-(h as f32) * SCROLL_NOTCH_PX, -(v as f32) * SCROLL_NOTCH_PX)
}

/// Live XI2 connection (scroll axes of each pointer device).
pub struct Xi2 {
    /// `XInputExtension` major opcode (matches `XGenericEventCookie::extension`).
    pub opcode: c_int,
    query_device: QueryDeviceFn,
    free_device_info: FreeDeviceInfoFn,
    devices: Vec<(i32, Vec<ScrollAxis>)>,
}

impl Xi2 {
    /// Tries to enable XI2 smooth scrolling. `None` when unavailable.
    pub fn init(display: *mut Display, root: Window) -> Option<Self> {
        if std::env::var_os("SYLUMO_NO_XI2").is_some() {
            return None;
        }
        let (mut opcode, mut ev, mut err) = (0, 0, 0);
        // Safety: valid display, NUL-terminated name, valid output pointers.
        let present = unsafe {
            XQueryExtension(
                display,
                c"XInputExtension".as_ptr(),
                &mut opcode,
                &mut ev,
                &mut err,
            )
        };
        if present == 0 {
            return None;
        }
        // Safety: dlopen/dlsym with NUL-terminated names; the library is never unloaded (Xlib keeps extension hooks pointing into it).
        unsafe {
            let mut lib = dlopen(c"libXi.so.6".as_ptr(), RTLD_NOW);
            if lib.is_null() {
                lib = dlopen(c"libXi.so".as_ptr(), RTLD_NOW);
            }
            if lib.is_null() {
                return None;
            }
            let sym = |name: &[u8]| dlsym(lib, name.as_ptr() as *const c_char);
            let (qv, se, qd, fd) = (
                sym(b"XIQueryVersion\0"),
                sym(b"XISelectEvents\0"),
                sym(b"XIQueryDevice\0"),
                sym(b"XIFreeDeviceInfo\0"),
            );
            if qv.is_null() || se.is_null() || qd.is_null() || fd.is_null() {
                dlclose(lib);
                return None;
            }
            let query_version: QueryVersionFn = std::mem::transmute(qv);
            let select_events: SelectEventsFn = std::mem::transmute(se);
            let query_device: QueryDeviceFn = std::mem::transmute(qd);
            let free_device_info: FreeDeviceInfoFn = std::mem::transmute(fd);

            // Smooth scrolling needs XI 2.1.
            let (mut major, mut minor) = (2, 1);
            if query_version(display, &mut major, &mut minor) != 0 || (major, minor) < (2, 1) {
                return None;
            }

            let mut raw_mask = [0u8; MASK_LEN];
            raw_mask[XI_RAW_MOTION as usize >> 3] |= 1 << (XI_RAW_MOTION & 7);
            let mut hier_mask = [0u8; MASK_LEN];
            hier_mask[XI_HIERARCHY_CHANGED as usize >> 3] |= 1 << (XI_HIERARCHY_CHANGED & 7);
            let mut masks = [
                XIEventMask {
                    deviceid: XI_ALL_MASTER_DEVICES,
                    mask_len: MASK_LEN as c_int,
                    mask: raw_mask.as_mut_ptr(),
                },
                XIEventMask {
                    deviceid: XI_ALL_DEVICES,
                    mask_len: MASK_LEN as c_int,
                    mask: hier_mask.as_mut_ptr(),
                },
            ];
            if select_events(display, root, masks.as_mut_ptr(), 2) != 0 {
                return None;
            }

            let mut this = Self {
                opcode,
                query_device,
                free_device_info,
                devices: Vec::new(),
            };
            this.refresh_devices(display);
            Some(this)
        }
    }

    /// Re-reads each device's scroll axes (call on hierarchy changes).
    pub fn refresh_devices(&mut self, display: *mut Display) {
        let mut ndevices: c_int = 0;
        // Safety: XIQueryDevice returns an array we free via XIFreeDeviceInfo; class pointers remain valid until then.
        unsafe {
            let info = (self.query_device)(display, XI_ALL_DEVICES, &mut ndevices);
            self.devices.clear();
            if info.is_null() {
                return;
            }
            for i in 0..ndevices.max(0) as usize {
                let dev = &*info.add(i);
                let mut axes = Vec::new();
                for c in 0..dev.num_classes.max(0) as usize {
                    let class = *dev.classes.add(c);
                    if class.is_null() || (*class).type_ != XI_SCROLL_CLASS {
                        continue;
                    }
                    let s = &*(class as *const XIScrollClassInfo);
                    axes.push(ScrollAxis {
                        number: s.number,
                        vertical: s.scroll_type == XI_SCROLL_TYPE_VERTICAL,
                        increment: s.increment,
                    });
                }
                if !axes.is_empty() {
                    self.devices.push((dev.deviceid, axes));
                }
            }
            (self.free_device_info)(info);
        }
    }

    /// Scroll axes of the device with this id (empty if none).
    pub fn axes(&self, deviceid: i32) -> &[ScrollAxis] {
        self.devices
            .iter()
            .find(|(id, _)| *id == deviceid)
            .map(|(_, a)| a.as_slice())
            .unwrap_or(&[])
    }

    /// Scroll notches `(horizontal, vertical)` of a raw event (see [`scroll_notches`]).
    ///
    /// # Safety
    /// `ev` must be a valid `XIRawEvent` obtained through `XGetEventData`.
    pub unsafe fn raw_scroll(&self, ev: &XIRawEvent) -> (f64, f64) {
        let mut axes = self.axes(ev.sourceid);
        if axes.is_empty() {
            axes = self.axes(ev.deviceid);
        }
        if axes.is_empty() || ev.valuators.mask.is_null() || ev.raw_values.is_null() {
            return (0.0, 0.0);
        }
        // Safety: per XI2, `mask_len` mask bytes and one value per set bit.
        unsafe {
            let mask = std::slice::from_raw_parts(
                ev.valuators.mask,
                ev.valuators.mask_len.max(0) as usize,
            );
            let n: usize = mask.iter().map(|b| b.count_ones() as usize).sum();
            let values = std::slice::from_raw_parts(ev.raw_values, n);
            scroll_notches(axes, mask, values)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: ScrollAxis = ScrollAxis {
        number: 2,
        vertical: true,
        increment: 15.0,
    };
    const H: ScrollAxis = ScrollAxis {
        number: 3,
        vertical: false,
        increment: 15.0,
    };

    #[test]
    fn packed_values_follow_mask_order() {
        let mask = [0b0000_1101u8];
        let values = [4.0, 30.0, -7.5];
        let (h, v) = scroll_notches(&[V, H], &mask, &values);
        assert_eq!(v, 2.0); // 30 / 15
        assert_eq!(h, -0.5); // -7.5 / 15
    }

    #[test]
    fn absent_axes_are_ignored() {
        let mask = [0b0000_0011u8];
        assert_eq!(scroll_notches(&[V, H], &mask, &[3.0, 1.0]), (0.0, 0.0));
        let mask = [0b0000_0100u8];
        assert_eq!(scroll_notches(&[V, H], &mask, &[15.0]), (0.0, 1.0));
    }

    #[test]
    fn fractional_deltas_and_bad_input() {
        let mask = [0b0000_0100u8];
        let (_, v) = scroll_notches(&[V], &mask, &[1.5]);
        assert!((v - 0.1).abs() < 1e-12);
        let bad = ScrollAxis {
            number: 2,
            vertical: true,
            increment: 0.0,
        };
        assert_eq!(scroll_notches(&[bad], &mask, &[1.0]), (0.0, 0.0));
        assert_eq!(scroll_notches(&[V], &mask, &[]), (0.0, 0.0));
        let far = ScrollAxis {
            number: 40,
            vertical: true,
            increment: 1.0,
        };
        assert_eq!(scroll_notches(&[far], &mask, &[1.0]), (0.0, 0.0));
    }

    #[test]
    fn mask_spanning_two_bytes() {
        let a = ScrollAxis {
            number: 9,
            vertical: true,
            increment: 1.0,
        };
        let mask = [0b0000_0010u8, 0b0000_0010u8];
        assert_eq!(scroll_notches(&[a], &mask, &[5.0, 2.0]), (0.0, 2.0));
    }

    #[test]
    fn xi2_sign_maps_to_sylumo_convention() {
        assert_eq!(notches_to_delta(0.0, 1.0), (0.0, -SCROLL_NOTCH_PX));
        assert_eq!(notches_to_delta(-0.5, 0.0), (0.5 * SCROLL_NOTCH_PX, 0.0));
    }
}
