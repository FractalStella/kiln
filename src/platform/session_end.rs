//! Windows shutting down while Kiln is open (QA-0134). winit hands WM_QUERYENDSESSION and WM_ENDSESSION straight to
//! DefWindowProc, so Windows used to end Kiln in the middle of a frame, with its engines still running. Kiln's
//! window is subclassed to stop the engines and leave quietly first.

use std::sync::Mutex;

static ENGINES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// An engine process to stop when Windows shuts down.
pub fn track(pid: u32) {
    if let Ok(mut list) = ENGINES.lock() {
        list.push(pid);
    }
}

pub fn untrack(pid: u32) {
    if let Ok(mut list) = ENGINES.lock() {
        list.retain(|p| *p != pid);
    }
}

#[cfg(not(windows))]
pub fn watch<W>(_window: &W) {}

#[cfg(windows)]
pub fn watch(window: &impl eframe::wgpu::rwh::HasWindowHandle) {
    use eframe::wgpu::rwh::RawWindowHandle;
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    // SAFETY: the handle is Kiln's own live window, and `on_message` only calls Win32 functions.
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(h.hwnd.get() as _, Some(on_message), 0x4b494c4e, 0);
    }
}

#[cfg(windows)]
unsafe extern "system" fn on_message(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    match msg {
        WM_QUERYENDSESSION => return 1,
        WM_ENDSESSION if wparam != 0 => leave(),
        _ => {}
    }
    // SAFETY: passes the message on unchanged to the window's own procedure.
    unsafe { windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Stops the engines and ends Kiln at once, with Windows' crash boxes off: the session is ending, and running
/// Kiln's normal exit while drivers unload is what can fault.
#[cfg(windows)]
fn leave() -> ! {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let engines: Vec<u32> = ENGINES.lock().map(|l| l.clone()).unwrap_or_default();
    // SAFETY: plain Win32 calls on process handles this function opens and closes itself.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        for pid in engines {
            let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !process.is_null() {
                TerminateProcess(process, 0);
                CloseHandle(process);
            }
        }
        TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::abort()
}
