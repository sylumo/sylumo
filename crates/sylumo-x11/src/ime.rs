//! XIM (X Input Method) support: per-window input context, key filtering, on-the-spot preedit via callbacks, and spot placement.
//!
//! The IME protocol is event-driven through Xlib, so the platform simply
//! (1) passes every event through `XFilterEvent`,
//! (2) uses [`Ic::lookup`] (`Xutf8LookupString`) instead of `XLookupString`, and
//! (3) drains [`Xim::take_events`] for preedit updates.

use super::ffi::*;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_ulong};
use std::ptr;
use sylumo_ui::event::Event;

/// State shared with the preedit callbacks (C ABI).
pub struct ImeShared {
    /// Current preedit string (characters, so `chg_first`/`chg_length` index correctly).
    pub preedit: Vec<char>,
    /// Events produced by the callbacks; drained by the platform.
    pub events: Vec<Event>,
}

/// Replaces `chg_length` characters starting at `chg_first` with `new` (`None` means delete only).
pub fn apply_preedit_change(
    buf: &mut Vec<char>,
    chg_first: i32,
    chg_length: i32,
    new: Option<&[char]>,
) {
    let first = (chg_first.max(0) as usize).min(buf.len());
    let end = (first + chg_length.max(0) as usize).min(buf.len());
    buf.splice(first..end, new.unwrap_or(&[]).iter().copied());
}

pub struct Xim {
    im: XIM,
    shared: *mut ImeShared,
    styles: Vec<c_ulong>,
}

pub struct Ic {
    ic: XIC,
    pub style: c_ulong,
    /// Event mask the IM needs for filtering (`XNFilterEvents`).
    pub filter_events: i64,
    fontset: XFontSet,
    display: *mut Display,
    // Keeps callback structs alive at stable addresses.
    _callbacks: Option<Box<[XIMCallback; 4]>>,
}

impl Xim {
    /// Tries to open the user's input method. `None` if unavailable.
    pub fn open(display: *mut Display) -> Option<Xim> {
        // Safety: simple libc / Xlib calls with NUL-terminated literals.
        unsafe {
            // Xlib selects the IM from the locale; the C locale has none.
            setlocale(LC_CTYPE, c"".as_ptr());
            if XSupportsLocale() == 0 {
                return None;
            }
            XSetLocaleModifiers(c"".as_ptr());
            let im = XOpenIM(display, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            if im.is_null() {
                return None;
            }
            let mut styles_ptr: *mut XIMStyles = ptr::null_mut();
            let bad = XGetIMValues(
                im,
                XNQueryInputStyle.as_ptr() as *const c_char,
                &mut styles_ptr as *mut *mut XIMStyles,
                ptr::null::<c_char>(),
            );
            let mut styles = Vec::new();
            if bad.is_null() && !styles_ptr.is_null() {
                let s = &*styles_ptr;
                for i in 0..s.count_styles as usize {
                    styles.push(*s.supported_styles.add(i));
                }
                XFree(styles_ptr as *mut _);
            }
            if styles.is_empty() {
                XCloseIM(im);
                return None;
            }
            let shared = Box::into_raw(Box::new(ImeShared {
                preedit: Vec::new(),
                events: Vec::new(),
            }));
            Some(Xim { im, shared, styles })
        }
    }

    /// Styles supported by the IM (diagnostics / tests).
    pub fn styles(&self) -> &[c_ulong] {
        &self.styles
    }

    fn supports(&self, style: c_ulong) -> bool {
        self.styles().contains(&style)
    }

    /// Drains IME events produced by the callbacks (preedit changes).
    pub fn take_events(&mut self) -> Vec<Event> {
        // Safety: `shared` is a live Box owned by `self`; callbacks run only synchronously inside Xlib calls on this thread.
        unsafe { std::mem::take(&mut (*self.shared).events) }
    }

    pub fn create_ic(&self, display: *mut Display, window: Window) -> Option<Ic> {
        // Preference order: on-the-spot (we draw preedit) > over-the-spot > root window > none. Status area is never requested.
        let candidates: [(c_ulong, bool); 4] = [
            (XIMPreeditCallbacks, true),
            (XIMPreeditPosition, false),
            (XIMPreeditNothing, false),
            (XIMPreeditNone, false),
        ];
        for (preedit, callbacks) in candidates {
            for status in [XIMStatusNothing, XIMStatusNone] {
                let style = preedit | status;
                if !self.supports(style) {
                    continue;
                }
                if let Some(ic) = self.try_create(display, window, style, callbacks) {
                    return Some(ic);
                }
            }
        }
        None
    }

    fn try_create(
        &self,
        display: *mut Display,
        window: Window,
        style: c_ulong,
        callbacks: bool,
    ) -> Option<Ic> {
        // Safety: variadic Xlib calls are NULL-terminated; all pointers outlive the calls (callback structs are stored in the returned `Ic`).
        unsafe {
            let mut cb_box: Option<Box<[XIMCallback; 4]>> = None;
            let mut fontset: XFontSet = ptr::null_mut();
            let nested: XVaNestedList = if callbacks {
                let client = self.shared as XPointer;
                let b = Box::new([
                    XIMCallback {
                        client_data: client,
                        callback: preedit_start as *const _,
                    },
                    XIMCallback {
                        client_data: client,
                        callback: preedit_done as *const _,
                    },
                    XIMCallback {
                        client_data: client,
                        callback: preedit_draw as *const _,
                    },
                    XIMCallback {
                        client_data: client,
                        callback: preedit_caret as *const _,
                    },
                ]);
                let p = b.as_ptr();
                let list = XVaCreateNestedList(
                    0,
                    XNPreeditStartCallback.as_ptr() as *const c_char,
                    p,
                    XNPreeditDoneCallback.as_ptr() as *const c_char,
                    p.add(1),
                    XNPreeditDrawCallback.as_ptr() as *const c_char,
                    p.add(2),
                    XNPreeditCaretCallback.as_ptr() as *const c_char,
                    p.add(3),
                    ptr::null::<c_char>(),
                );
                cb_box = Some(b);
                list
            } else if style & XIMPreeditPosition != 0 {
                let mut missing: *mut *mut c_char = ptr::null_mut();
                let mut count: c_int = 0;
                let mut def: *mut c_char = ptr::null_mut();
                let name = CString::new("-*-*-*-*-*-*-*-*-*-*-*-*-*-*").unwrap();
                fontset =
                    XCreateFontSet(display, name.as_ptr(), &mut missing, &mut count, &mut def);
                if !missing.is_null() {
                    XFreeStringList(missing);
                }
                if fontset.is_null() {
                    return None;
                }
                let mut pt = XPoint { x: 0, y: 0 };
                XVaCreateNestedList(
                    0,
                    XNSpotLocation.as_ptr() as *const c_char,
                    &mut pt as *mut XPoint,
                    XNFontSet.as_ptr() as *const c_char,
                    fontset,
                    ptr::null::<c_char>(),
                )
            } else {
                ptr::null_mut()
            };

            let ic = if nested.is_null() {
                XCreateIC(
                    self.im,
                    XNInputStyle.as_ptr() as *const c_char,
                    style,
                    XNClientWindow.as_ptr() as *const c_char,
                    window,
                    XNFocusWindow.as_ptr() as *const c_char,
                    window,
                    ptr::null::<c_char>(),
                )
            } else {
                XCreateIC(
                    self.im,
                    XNInputStyle.as_ptr() as *const c_char,
                    style,
                    XNClientWindow.as_ptr() as *const c_char,
                    window,
                    XNFocusWindow.as_ptr() as *const c_char,
                    window,
                    XNPreeditAttributes.as_ptr() as *const c_char,
                    nested,
                    ptr::null::<c_char>(),
                )
            };
            if !nested.is_null() {
                XFree(nested);
            }
            if ic.is_null() {
                if !fontset.is_null() {
                    XFreeFontSet(display, fontset);
                }
                return None;
            }
            let mut mask: c_ulong = 0;
            XGetICValues(
                ic,
                XNFilterEvents.as_ptr() as *const c_char,
                &mut mask as *mut c_ulong,
                ptr::null::<c_char>(),
            );
            Some(Ic {
                ic,
                style,
                filter_events: mask as i64,
                fontset,
                display,
                _callbacks: cb_box,
            })
        }
    }
}

impl Drop for Xim {
    fn drop(&mut self) {
        // Safety: ICs are destroyed by the platform before the IM.
        unsafe {
            XCloseIM(self.im);
            drop(Box::from_raw(self.shared));
        }
    }
}

impl Ic {
    /// Focuses this IC (the window received focus).
    pub fn focus(&self) {
        unsafe { XSetICFocus(self.ic) }
    }

    pub fn unfocus(&self) {
        unsafe { XUnsetICFocus(self.ic) }
    }

    /// Tells the IM where the caret is (window coordinates, pixels).
    pub fn set_spot(&self, x: i32, y: i32) {
        // Over-the-spot is only meaningful for position / area styles.
        if self.style & (XIMPreeditPosition | XIMPreeditArea) == 0 {
            return;
        }
        let mut pt = XPoint {
            x: x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            y: y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
        };
        // Safety: the nested list is freed after use; `pt` outlives the call.
        unsafe {
            let nested = XVaCreateNestedList(
                0,
                XNSpotLocation.as_ptr() as *const c_char,
                &mut pt as *mut XPoint,
                ptr::null::<c_char>(),
            );
            if nested.is_null() {
                return;
            }
            // A non-zero result names a failed attribute; unsupported styles simply ignore the spot, so the result is not interesting.
            let _ = XSetICValues(
                self.ic,
                XNPreeditAttributes.as_ptr() as *const c_char,
                nested,
                ptr::null::<c_char>(),
            );
            XFree(nested);
        }
    }

    /// `Xutf8LookupString` -> `(status, text, keysym)`.
    pub fn lookup(&self, key: &mut XKeyEvent) -> (c_int, String, KeySym) {
        let mut buf = vec![0u8; 64];
        let mut keysym: KeySym = 0;
        let mut status: c_int = 0;
        // Safety: the buffer length passed matches the allocation.
        let mut n = unsafe {
            Xutf8LookupString(
                self.ic,
                key,
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
                &mut keysym,
                &mut status,
            )
        };
        if status == XBufferOverflow {
            buf = vec![0u8; n.max(1) as usize + 1];
            n = unsafe {
                Xutf8LookupString(
                    self.ic,
                    key,
                    buf.as_mut_ptr() as *mut c_char,
                    buf.len() as c_int,
                    &mut keysym,
                    &mut status,
                )
            };
        }
        let has_chars = status == XLookupChars || status == XLookupBoth;
        let text = if has_chars && n > 0 {
            String::from_utf8_lossy(&buf[..(n as usize).min(buf.len())]).into_owned()
        } else {
            String::new()
        };
        let sym = if status == XLookupKeySym || status == XLookupBoth {
            keysym
        } else {
            0
        };
        (status, text, sym)
    }
}

impl Drop for Ic {
    fn drop(&mut self) {
        // Safety: the IC was created by us and is destroyed exactly once.
        unsafe {
            XDestroyIC(self.ic);
            if !self.fontset.is_null() {
                XFreeFontSet(self.display, self.fontset);
            }
        }
    }
}

// ---- C callbacks ----------------------------------------------------------

unsafe extern "C" fn preedit_start(_ic: XIC, _client: XPointer, _call: XPointer) -> c_int {
    -1 // No length limit.
}

unsafe extern "C" fn preedit_done(_ic: XIC, client: XPointer, _call: XPointer) {
    // Safety: `client` is the `ImeShared` box owned by `Xim`.
    let shared = unsafe { &mut *(client as *mut ImeShared) };
    shared.preedit.clear();
    shared.events.push(Event::ImePreedit {
        text: String::new(),
    });
}

unsafe extern "C" fn preedit_caret(_ic: XIC, _client: XPointer, _call: XPointer) {}

unsafe extern "C" fn preedit_draw(_ic: XIC, client: XPointer, call: XPointer) {
    // Safety: Xlib passes a valid `XIMPreeditDrawCallbackStruct`.
    let (shared, data) = unsafe {
        (
            &mut *(client as *mut ImeShared),
            &*(call as *const XIMPreeditDrawCallbackStruct),
        )
    };
    let new: Option<Vec<char>> = if data.text.is_null() {
        None
    } else {
        // Safety: `text` points to a valid `XIMText` for the duration of the callback.
        let t = unsafe { &*data.text };
        let mut out = Vec::new();
        if !t.string.is_null() && t.length > 0 {
            if t.encoding_is_wchar != 0 {
                let w = t.string as *const u32;
                for i in 0..t.length as usize {
                    if let Some(c) = char::from_u32(unsafe { *w.add(i) }) {
                        out.push(c);
                    }
                }
            } else {
                let s = unsafe { std::ffi::CStr::from_ptr(t.string as *const c_char) };
                out.extend(String::from_utf8_lossy(s.to_bytes()).chars());
            }
        }
        Some(out)
    };
    apply_preedit_change(
        &mut shared.preedit,
        data.chg_first,
        data.chg_length,
        new.as_deref(),
    );
    let text: String = shared.preedit.iter().collect();
    shared.events.push(Event::ImePreedit { text });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[char]) -> String {
        v.iter().collect()
    }

    #[test]
    fn preedit_insert_replace_delete() {
        let mut b: Vec<char> = Vec::new();
        apply_preedit_change(&mut b, 0, 0, Some(&['k', 'a']));
        assert_eq!(s(&b), "ka");
        apply_preedit_change(&mut b, 1, 1, Some(&['i', 'n']));
        assert_eq!(s(&b), "kin");
        apply_preedit_change(&mut b, 0, 1, None);
        assert_eq!(s(&b), "in");
        // Out-of-range indices are clamped instead of panicking.
        apply_preedit_change(&mut b, 99, 5, Some(&['!']));
        assert_eq!(s(&b), "in!");
        apply_preedit_change(&mut b, 0, 99, None);
        assert!(b.is_empty());
    }
}
