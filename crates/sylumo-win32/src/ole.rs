//! OLE drag-and-drop target plus a shell folder picker (no `windows-sys`).
//!
//! * [`DropTarget`] is a hand-written COM `IDropTarget`, registered per window via `RegisterDragDrop`. Explorer drags carry `CF_HDROP`; data is read through `IDataObject::GetData` + `DragQueryFileW` (plain text via `CF_UNICODETEXT` when there are no files). Emits [`Event::DragEnter`] / `DragOver` / `DragLeave` / `Drop`.
//! * [`pick_folder`] wraps `SHBrowseForFolderW` (the modern "new dialog style").
//!
//! # Safety
//! Raw COM ABI.
//! The target is heap-allocated, reference-counted, and holds a raw pointer to the owning [`Win32Platform`]; it is revoked before the window is destroyed,
//! and the platform outlives all of its windows.

#![allow(non_snake_case, non_camel_case_types)]

use super::ffi::*;
use super::{Win32Platform, utf16_z};
use std::cell::Cell;
use std::os::raw::{c_int, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use sylumo_ui::event::Event;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const IID_IUNKNOWN: GUID = GUID {
    d1: 0,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IDROPTARGET: GUID = GUID {
    d1: 0x122,
    d2: 0,
    d3: 0,
    d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};

const S_OK: HRESULT = 0;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;

const CF_HDROP: u16 = 15;
const CF_UNICODETEXT_FMT: u16 = 13;
const DVASPECT_CONTENT: u32 = 1;
const TYMED_HGLOBAL: u32 = 1;
const DROPEFFECT_NONE: DWORD = 0;
const DROPEFFECT_COPY: DWORD = 1;

const BIF_RETURNONLYFSDIRS: UINT = 0x0001;
const BIF_NEWDIALOGSTYLE: UINT = 0x0040;

#[repr(C)]
#[derive(Clone, Copy)]
struct POINTL {
    x: i32,
    y: i32,
}

#[repr(C)]
struct FORMATETC {
    cfFormat: u16,
    ptd: *mut c_void,
    dwAspect: u32,
    lindex: i32,
    tymed: u32,
}

#[repr(C)]
struct STGMEDIUM {
    tymed: u32,
    /// `HGLOBAL` for `TYMED_HGLOBAL` (a union in C).
    u: *mut c_void,
    pUnkForRelease: *mut c_void,
}

#[repr(C)]
struct IDataObjectVtbl {
    QueryInterface: usize,
    AddRef: usize,
    Release: usize,
    GetData:
        unsafe extern "system" fn(*mut IDataObject, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
    GetDataHere: usize,
    QueryGetData: unsafe extern "system" fn(*mut IDataObject, *const FORMATETC) -> HRESULT,
    // Remaining slots are never called.
}

#[repr(C)]
struct IDataObject {
    vtbl: *const IDataObjectVtbl,
}

#[repr(C)]
struct IDropTargetVtbl {
    QueryInterface:
        unsafe extern "system" fn(*mut DropTarget, *const GUID, *mut *mut c_void) -> HRESULT,
    AddRef: unsafe extern "system" fn(*mut DropTarget) -> u32,
    Release: unsafe extern "system" fn(*mut DropTarget) -> u32,
    DragEnter: unsafe extern "system" fn(
        *mut DropTarget,
        *mut IDataObject,
        DWORD,
        POINTL,
        *mut DWORD,
    ) -> HRESULT,
    DragOver: unsafe extern "system" fn(*mut DropTarget, DWORD, POINTL, *mut DWORD) -> HRESULT,
    DragLeave: unsafe extern "system" fn(*mut DropTarget) -> HRESULT,
    Drop: unsafe extern "system" fn(
        *mut DropTarget,
        *mut IDataObject,
        DWORD,
        POINTL,
        *mut DWORD,
    ) -> HRESULT,
}

#[repr(C)]
struct BROWSEINFOW {
    hwndOwner: HWND,
    pidlRoot: *mut c_void,
    pszDisplayName: *mut u16,
    lpszTitle: *const u16,
    ulFlags: UINT,
    lpfn: *mut c_void,
    lParam: LPARAM,
    iImage: c_int,
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> HRESULT;
    fn OleUninitialize();
    fn RegisterDragDrop(hwnd: HWND, target: *mut c_void) -> HRESULT;
    fn RevokeDragDrop(hwnd: HWND) -> HRESULT;
    fn ReleaseStgMedium(medium: *mut STGMEDIUM);
    fn CoTaskMemFree(p: *mut c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn DragQueryFileW(hdrop: *mut c_void, index: UINT, buf: *mut u16, cch: UINT) -> UINT;
    fn SHBrowseForFolderW(info: *mut BROWSEINFOW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *mut c_void, path: *mut u16) -> BOOL;
}

/// Initializes OLE (STA) on the UI thread. `true` if a matching [`shutdown`] is needed (`S_OK` / `S_FALSE`); `false` if OLE is unavailable.
pub(super) fn init() -> bool {
    // Safety: standard single-threaded apartment initialization.
    unsafe { OleInitialize(ptr::null_mut()) >= 0 }
}

/// Balances a successful [`init`].
pub(super) fn shutdown() {
    // Safety: paired with a successful `OleInitialize`.
    unsafe { OleUninitialize() }
}

/// COM `IDropTarget` for one window.
#[repr(C)]
pub(super) struct DropTarget {
    vtbl: *const IDropTargetVtbl,
    refs: AtomicU32,
    platform: *mut Win32Platform,
    hwnd: HWND,
    /// The current drag carries something we can use.
    accepts: Cell<bool>,
}

static VTBL: IDropTargetVtbl = IDropTargetVtbl {
    QueryInterface: query_interface,
    AddRef: add_ref,
    Release: release,
    DragEnter: drag_enter,
    DragOver: drag_over,
    DragLeave: drag_leave,
    Drop: drop_,
};

/// Creates and registers a drop target for `hwnd`.
/// Returns the owned COM object (pass it to [`unregister`]) or null if registration failed.
pub(super) fn register(platform: *mut Win32Platform, hwnd: HWND) -> *mut DropTarget {
    let target = Box::into_raw(Box::new(DropTarget {
        vtbl: &VTBL,
        refs: AtomicU32::new(1), // Our reference.
        platform,
        hwnd,
        accepts: Cell::new(false),
    }));
    // Safety: `target` is a live COM object; OLE AddRefs it on success.
    let hr = unsafe { RegisterDragDrop(hwnd, target as *mut c_void) };
    if hr < 0 {
        // Safety: registration failed; nobody else holds it.
        unsafe { drop(Box::from_raw(target)) };
        return ptr::null_mut();
    }
    target
}

/// Revokes the registration made by [`register`] and releases our reference.
/// Must run before the window is destroyed.
pub(super) fn unregister(hwnd: HWND, target: *mut DropTarget) {
    if target.is_null() {
        return;
    }
    // Safety: `target` came from `register`; Revoke releases OLE's reference, then `release` drops ours (freeing the object).
    unsafe {
        RevokeDragDrop(hwnd);
        release(target);
    }
}

unsafe extern "system" fn query_interface(
    this: *mut DropTarget,
    riid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // Safety: COM passes valid pointers.
    unsafe {
        if !riid.is_null() && (*riid == IID_IUNKNOWN || *riid == IID_IDROPTARGET) {
            *out = this as *mut c_void;
            add_ref(this);
            S_OK
        } else {
            *out = ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn add_ref(this: *mut DropTarget) -> u32 {
    // Safety: `this` is a live DropTarget.
    unsafe { (*this).refs.fetch_add(1, Ordering::AcqRel) + 1 }
}

unsafe extern "system" fn release(this: *mut DropTarget) -> u32 {
    // Safety: `this` is a live DropTarget; freed when the count reaches zero.
    unsafe {
        let left = (*this).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            drop(Box::from_raw(this));
        }
        left
    }
}

/// Screen drag point -> logical client position of the target window.
unsafe fn client_pos(t: &DropTarget, pt: POINTL) -> sylumo_core::geometry::Point {
    let mut p = POINT { x: pt.x, y: pt.y };
    // Safety: valid HWND for the lifetime of the registration.
    unsafe { ScreenToClient(t.hwnd, &mut p) };
    // Safety: the platform outlives its windows (see the module docs).
    unsafe { (*t.platform).logical_pos(t.hwnd, p.x as f32, p.y as f32) }
}

unsafe fn push(t: &DropTarget, event: Event) {
    // Safety: same as above.
    unsafe { Win32Platform::push_event(&mut *t.platform, t.hwnd, event) };
}

unsafe extern "system" fn drag_enter(
    this: *mut DropTarget,
    data: *mut IDataObject,
    _key_state: DWORD,
    pt: POINTL,
    effect: *mut DWORD,
) -> HRESULT {
    // Safety: COM passes a live target / data object / effect output pointer.
    unsafe {
        let t = &*this;
        let (paths, text) = read_payload(data);
        let accepts = !paths.is_empty() || !text.is_empty();
        t.accepts.set(accepts);
        if !effect.is_null() {
            *effect = if accepts {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }
        if accepts {
            push(
                t,
                Event::DragEnter {
                    pos: client_pos(t, pt),
                    paths,
                    text,
                },
            );
        }
    }
    S_OK
}

unsafe extern "system" fn drag_over(
    this: *mut DropTarget,
    _key_state: DWORD,
    pt: POINTL,
    effect: *mut DWORD,
) -> HRESULT {
    // Safety: see `drag_enter`.
    unsafe {
        let t = &*this;
        let accepts = t.accepts.get();
        if !effect.is_null() {
            *effect = if accepts {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }
        if accepts {
            push(
                t,
                Event::DragOver {
                    pos: client_pos(t, pt),
                },
            );
        }
    }
    S_OK
}

unsafe extern "system" fn drag_leave(this: *mut DropTarget) -> HRESULT {
    // Safety: see `drag_enter`.
    unsafe {
        let t = &*this;
        if t.accepts.replace(false) {
            push(t, Event::DragLeave);
        }
    }
    S_OK
}

unsafe extern "system" fn drop_(
    this: *mut DropTarget,
    data: *mut IDataObject,
    _key_state: DWORD,
    pt: POINTL,
    effect: *mut DWORD,
) -> HRESULT {
    // Safety: see `drag_enter`.
    unsafe {
        let t = &*this;
        t.accepts.set(false);
        let (paths, text) = read_payload(data);
        let accepted = !paths.is_empty() || !text.is_empty();
        if !effect.is_null() {
            *effect = if accepted {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }
        if accepted {
            push(
                t,
                Event::Drop {
                    pos: client_pos(t, pt),
                    paths,
                    text,
                },
            );
        } else {
            push(t, Event::DragLeave);
        }
    }
    S_OK
}

/// Fetches one `HGLOBAL` format from the data object.
unsafe fn get_hglobal(data: *mut IDataObject, format: u16) -> Option<STGMEDIUM> {
    let fmt = FORMATETC {
        cfFormat: format,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    };
    // Safety: `data` is a live IDataObject; `med` is a plain output struct.
    unsafe {
        let vtbl = &*(*data).vtbl;
        if (vtbl.QueryGetData)(data, &fmt) != S_OK {
            return None;
        }
        let mut med: STGMEDIUM = std::mem::zeroed();
        if (vtbl.GetData)(data, &fmt, &mut med) < 0 || med.u.is_null() {
            return None;
        }
        Some(med)
    }
}

/// `(file paths, text)` carried by the drag (`CF_HDROP`, otherwise `CF_UNICODETEXT`).
unsafe fn read_payload(data: *mut IDataObject) -> (Vec<String>, String) {
    if data.is_null() {
        return (Vec::new(), String::new());
    }
    let mut paths = Vec::new();
    // Safety: HDROP/HGLOBAL handles come from GetData and are released below.
    unsafe {
        if let Some(mut med) = get_hglobal(data, CF_HDROP) {
            let n = DragQueryFileW(med.u, 0xFFFF_FFFF, ptr::null_mut(), 0);
            for i in 0..n {
                let len = DragQueryFileW(med.u, i, ptr::null_mut(), 0) as usize;
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len + 1];
                let got = DragQueryFileW(med.u, i, buf.as_mut_ptr(), buf.len() as UINT) as usize;
                paths.push(String::from_utf16_lossy(&buf[..got.min(len)]));
            }
            ReleaseStgMedium(&mut med);
        }
        if !paths.is_empty() {
            return (paths, String::new());
        }
        let mut text = String::new();
        if let Some(mut med) = get_hglobal(data, CF_UNICODETEXT_FMT) {
            let p = GlobalLock(med.u) as *const u16;
            if !p.is_null() {
                let mut len = 0usize;
                while *p.add(len) != 0 {
                    len += 1;
                }
                text = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                let _ = GlobalUnlock(med.u);
            }
            ReleaseStgMedium(&mut med);
        }
        (paths, text)
    }
}

/// Modal folder picker (`SHBrowseForFolderW`, new dialog style). `None` if cancelled or the choice is not a filesystem folder.
pub(super) fn pick_folder(owner: HWND) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let title = utf16_z("Select Folder");
    let mut display = [0u16; 260];
    let mut info = BROWSEINFOW {
        hwndOwner: owner,
        pidlRoot: ptr::null_mut(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: ptr::null_mut(),
        lParam: 0,
        iImage: 0,
    };
    // Safety: `info` and its buffers outlive the modal call; the returned PIDL is freed via `CoTaskMemFree` on every path.
    unsafe {
        let pidl = SHBrowseForFolderW(&mut info);
        if pidl.is_null() {
            return None;
        }
        let mut path = vec![0u16; 32768];
        let ok = SHGetPathFromIDListW(pidl, path.as_mut_ptr());
        CoTaskMemFree(pidl);
        if ok == FALSE {
            return None;
        }
        let len = path.iter().position(|&c| c == 0).unwrap_or(path.len());
        if len == 0 {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(&path[..len])))
    }
}
