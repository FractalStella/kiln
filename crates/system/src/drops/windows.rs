//! Drops on Windows.
//!
//! winit takes only files. This takes its place on every window, and takes pictures and links too. Follows the
//! `drop_handler.rs` of winit (Apache-2.0, docs/dependencies.md).
use super::{Drag, Dropped, MOST, first_name, utf16};
use crate::window::Host;
use std::cell::Cell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use windows_sys::Win32::Foundation::{E_NOINTERFACE, HWND, POINTL, S_OK};
use windows_sys::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL, TYMED_ISTREAM};
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows_sys::core::{GUID, HRESULT};

type This = *mut c_void;

#[repr(C)]
struct DropTargetVtbl {
    query_interface: unsafe extern "system" fn(This, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(This) -> u32,
    release: unsafe extern "system" fn(This) -> u32,
    drag_enter: unsafe extern "system" fn(This, This, u32, POINTL, *mut u32) -> HRESULT,
    drag_over: unsafe extern "system" fn(This, u32, POINTL, *mut u32) -> HRESULT,
    drag_leave: unsafe extern "system" fn(This) -> HRESULT,
    drop: unsafe extern "system" fn(This, This, u32, POINTL, *mut u32) -> HRESULT,
}

/// The start of `IDataObject`'s table: IUnknown's three, then GetData, GetDataHere, QueryGetData.
#[repr(C)]
struct DataObjectVtbl {
    _unknown: [usize; 3],
    get_data: unsafe extern "system" fn(This, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
    _get_data_here: usize,
    query_get_data: unsafe extern "system" fn(This, *const FORMATETC) -> HRESULT,
}

/// The start of `IStream`'s table: IUnknown's three, then Read.
#[repr(C)]
struct StreamVtbl {
    _unknown: [usize; 3],
    read: unsafe extern "system" fn(This, *mut c_void, u32, *mut u32) -> HRESULT,
}

const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_IDROPTARGET: GUID = GUID::from_u128(0x00000122_0000_0000_c000_000000000046);

/// Clipboard formats browsers offer, registered by name.
#[derive(Clone, Copy)]
struct Formats {
    png: u16,
    contents: u16,
    group: u16,
    url: u16,
    html: u16,
}

#[repr(C)]
struct Target {
    vtbl: *const DropTargetVtbl,
    refs: AtomicU32,
    window: usize,
    to: Sender<(usize, Drag)>,
    host: Arc<dyn Host>,
    formats: Formats,
    /// The effect agreed on entering, from those the source allows.
    effect: Cell<u32>,
}

static VTBL: DropTargetVtbl = DropTargetVtbl { query_interface, add_ref, release, drag_enter, drag_over, drag_leave, drop: drop_on };

fn format(name: &str) -> u16 {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated UTF-16 string that lives through the call.
    unsafe { RegisterClipboardFormatW(wide.as_ptr()) as u16 }
}

/// The windows that Kiln takes the drops of.
pub struct Targets {
    to: Sender<(usize, Drag)>,
    host: Arc<dyn Host>,
    formats: Formats,
    known: Vec<usize>,
}

impl Targets {
    pub fn new(to: Sender<(usize, Drag)>, host: Arc<dyn Host>) -> Targets {
        let formats = Formats {
            png: format("PNG"),
            contents: format("FileContents"),
            group: format("FileGroupDescriptorW"),
            url: format("UniformResourceLocatorW"),
            html: format("HTML Format"),
        };
        Targets { to, host, formats, known: vec![] }
    }

    /// Takes the drops of the windows that are new in this list of all open ones. One that closed is forgotten: Windows can
    /// give its number to another.
    pub fn watch(&mut self, windows: &[usize]) {
        for window in windows.iter().filter(|window| !self.known.contains(window)) {
            self.take_over(*window);
        }
        self.known = windows.to_vec();
    }

    /// Puts Kiln's target on a window in place of that of winit.
    fn take_over(&self, window: usize) {
        let target = Box::into_raw(Box::new(Target {
            vtbl: &VTBL,
            refs: AtomicU32::new(1),
            window,
            to: self.to.clone(),
            host: self.host.clone(),
            formats: self.formats,
            effect: Cell::new(DROPEFFECT_NONE),
        }));
        // SAFETY: `window` is one of Kiln's open windows, and `target` is a whole IDropTarget. Windows takes a reference of
        // its own and gives it back when winit takes the target off the closing window. Ours is given back here.
        // Without OLE on this thread nothing can be registered, and then that of winit was not there either.
        unsafe {
            RevokeDragDrop(window as HWND);
            RegisterDragDrop(window as HWND, target.cast());
            release(target.cast());
        }
    }
}

/// Shared only: OLE can call back in while `GetData` waits on another process.
unsafe fn target<'a>(this: This) -> &'a Target {
    // SAFETY: OLE only calls these methods with the pointer it was given, a live `Target`.
    unsafe { &*this.cast::<Target>() }
}

unsafe extern "system" fn query_interface(this: This, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM passes a valid IID and out pointer.
    unsafe {
        let want = &*iid;
        let same = |g: &GUID| g.data1 == want.data1 && g.data2 == want.data2 && g.data3 == want.data3 && g.data4 == want.data4;
        if same(&IID_IUNKNOWN) || same(&IID_IDROPTARGET) {
            add_ref(this);
            *out = this;
            S_OK
        } else {
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn add_ref(this: This) -> u32 {
    // SAFETY: see `target`.
    unsafe { target(this) }.refs.fetch_add(1, Ordering::AcqRel) + 1
}

unsafe extern "system" fn release(this: This) -> u32 {
    // SAFETY: see `target`; the last reference frees the box made in `Targets::take_over`.
    unsafe {
        let left = target(this).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            drop(Box::from_raw(this.cast::<Target>()));
        }
        left
    }
}

fn etc(format: u16, index: i32, tymed: i32) -> FORMATETC {
    FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT, lindex: index, tymed: tymed as u32 }
}

/// The data object offers `format`.
unsafe fn offers(data: This, format: u16, index: i32, tymed: i32) -> bool {
    // SAFETY: `data` is the live IDataObject OLE passed in.
    unsafe {
        let vt = &**data.cast::<*const DataObjectVtbl>();
        (vt.query_get_data)(data, &etc(format, index, tymed)) == S_OK
    }
}

/// `format`'s bytes, from global memory or a stream.
unsafe fn bytes(data: This, format: u16, index: i32) -> Option<Vec<u8>> {
    // SAFETY: `data` is the live IDataObject OLE passed in; the medium is released before returning.
    unsafe {
        let vt = &**data.cast::<*const DataObjectVtbl>();
        let mut medium: STGMEDIUM = std::mem::zeroed();
        if (vt.get_data)(data, &etc(format, index, TYMED_HGLOBAL | TYMED_ISTREAM), &mut medium) < 0 {
            return None;
        }
        let mut out = vec![];
        if medium.tymed == TYMED_HGLOBAL as u32 {
            let g = medium.u.hGlobal;
            let p = GlobalLock(g).cast::<u8>();
            if GlobalSize(g) > MOST {
                if !p.is_null() {
                    GlobalUnlock(g);
                }
                ReleaseStgMedium(&mut medium);
                return None;
            }
            if !p.is_null() {
                out.extend_from_slice(std::slice::from_raw_parts(p, GlobalSize(g)));
                GlobalUnlock(g);
            }
        } else if medium.tymed == TYMED_ISTREAM as u32 {
            let stream: This = medium.u.pstm;
            let svt = &**stream.cast::<*const StreamVtbl>();
            let mut chunk = vec![0u8; 1 << 16];
            loop {
                let mut got = 0u32;
                let r = (svt.read)(stream, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got);
                out.extend_from_slice(&chunk[..got as usize]);
                if r < 0 || got == 0 || out.len() > MOST {
                    break;
                }
            }
        }
        ReleaseStgMedium(&mut medium);
        (out.len() <= MOST).then_some(out)
    }
}

/// The files of a `CF_HDROP`.
unsafe fn files(data: This) -> Option<Vec<PathBuf>> {
    use std::os::windows::ffi::OsStringExt;
    // SAFETY: as `bytes`; DragQueryFileW reads the HDROP while the medium is held.
    unsafe {
        let vt = &**data.cast::<*const DataObjectVtbl>();
        let mut medium: STGMEDIUM = std::mem::zeroed();
        if (vt.get_data)(data, &etc(CF_HDROP, -1, TYMED_HGLOBAL), &mut medium) < 0 {
            return None;
        }
        let list = medium.u.hGlobal as HDROP;
        let n = DragQueryFileW(list, u32::MAX, std::ptr::null_mut(), 0);
        let mut out = vec![];
        for i in 0..n {
            let len = DragQueryFileW(list, i, std::ptr::null_mut(), 0) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(list, i, buf.as_mut_ptr(), buf.len() as u32);
            out.push(std::ffi::OsString::from_wide(&buf[..len]).into());
        }
        ReleaseStgMedium(&mut medium);
        Some(out)
    }
}

impl Target {
    unsafe fn usable(&self, data: This) -> bool {
        let f = &self.formats;
        // SAFETY: `data` is the live IDataObject OLE passed in.
        unsafe {
            offers(data, CF_HDROP, -1, TYMED_HGLOBAL)
                || offers(data, f.png, -1, TYMED_HGLOBAL)
                || offers(data, f.contents, 0, TYMED_HGLOBAL | TYMED_ISTREAM)
                || offers(data, f.url, -1, TYMED_HGLOBAL)
                || offers(data, f.html, -1, TYMED_HGLOBAL)
                || offers(data, CF_UNICODETEXT, -1, TYMED_HGLOBAL)
        }
    }

    /// What was dropped, best first: files, picture bytes, then a link.
    unsafe fn take(&self, data: This) -> Option<Dropped> {
        let f = &self.formats;
        // SAFETY: `data` is the live IDataObject OLE passed in.
        unsafe {
            if offers(data, CF_HDROP, -1, TYMED_HGLOBAL) {
                return files(data).map(Dropped::Files);
            }
            let name = || bytes(data, f.group, -1).map(|b| first_name(&b)).unwrap_or_default();
            if offers(data, f.png, -1, TYMED_HGLOBAL)
                && let Some(b) = bytes(data, f.png, -1)
            {
                return Some(Dropped::Picture { bytes: b, name: name() });
            }
            if offers(data, f.contents, 0, TYMED_HGLOBAL | TYMED_ISTREAM)
                && let Some(b) = bytes(data, f.contents, 0)
            {
                return Some(Dropped::Picture { bytes: b, name: name() });
            }
            if let Some(b) = bytes(data, f.url, -1) {
                return Some(Dropped::Text(utf16(&b)));
            }
            if let Some(b) = bytes(data, f.html, -1) {
                return Some(Dropped::Text(String::from_utf8_lossy(&b).into_owned()));
            }
            bytes(data, CF_UNICODETEXT, -1).map(|b| Dropped::Text(utf16(&b)))
        }
    }

    fn tell(&self, drag: Drag) {
        if self.to.send((self.window, drag)).is_ok() {
            self.host.draw(self.window);
        }
    }
}

/// Copy when the source allows it, else link (a browser's address-bar link allows only that).
fn pick(allowed: u32) -> u32 {
    if allowed & DROPEFFECT_COPY != 0 {
        DROPEFFECT_COPY
    } else if allowed & DROPEFFECT_LINK != 0 {
        DROPEFFECT_LINK
    } else {
        DROPEFFECT_NONE
    }
}

unsafe extern "system" fn drag_enter(this: This, data: This, _keys: u32, _at: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: see `target`; `effect` is OLE's out value.
    unsafe {
        let t = target(this);
        t.effect.set(if t.usable(data) { pick(*effect) } else { DROPEFFECT_NONE });
        if t.effect.get() != DROPEFFECT_NONE {
            t.tell(Drag::Over);
        }
        *effect = t.effect.get();
    }
    S_OK
}

unsafe extern "system" fn drag_over(this: This, _keys: u32, _at: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: as `drag_enter`.
    unsafe { *effect = target(this).effect.get() & *effect };
    S_OK
}

unsafe extern "system" fn drag_leave(this: This) -> HRESULT {
    // SAFETY: see `target`.
    let t = unsafe { target(this) };
    if t.effect.get() != DROPEFFECT_NONE {
        t.tell(Drag::Gone);
    }
    t.effect.set(DROPEFFECT_NONE);
    S_OK
}

unsafe extern "system" fn drop_on(this: This, data: This, _keys: u32, _at: POINTL, effect: *mut u32) -> HRESULT {
    // SAFETY: as `drag_enter`; the data object is only read during this call.
    unsafe {
        let t = target(this);
        t.tell(Drag::Gone);
        let chosen = t.effect.replace(DROPEFFECT_NONE);
        *effect = match t.take(data) {
            Some(g) => {
                t.tell(Drag::Dropped(g));
                chosen
            }
            None => {
                t.tell(Drag::Unreadable);
                DROPEFFECT_NONE
            }
        };
    }
    S_OK
}
