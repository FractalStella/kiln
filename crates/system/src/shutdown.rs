//! Windows shuts down while Kiln is open.
//!
//! The interface never hears of it, so Windows would end Kiln in the middle of a frame, with a message about a crash, and
//! leave the programs it started running. This listens for it, stops those programs and leaves at once. Work that is not
//! saved comes back from its safety copies at the next start.
use std::sync::{Mutex, PoisonError};

/// The programs that end with Kiln.
static PROGRAMS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A program that is stopped when Windows shuts down, until this is dropped: a game that runs in Kiln.
#[derive(Debug)]
pub struct EndsWithKiln(u32);

/// Stops the program with this id when Windows shuts down.
pub fn end_with_kiln(program: u32) -> EndsWithKiln {
    PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner).push(program);
    EndsWithKiln(program)
}

impl Drop for EndsWithKiln {
    fn drop(&mut self) {
        let mut programs = PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = programs.iter().position(|id| *id == self.0) {
            programs.swap_remove(at);
        }
    }
}

/// The ids of the programs that end with Kiln.
pub fn programs() -> Vec<u32> {
    PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Listens on Kiln's main window. Call it on the thread of the window. Only Windows needs it.
#[cfg(not(windows))]
pub fn watch(_window: usize) {}

/// Listens on Kiln's main window. Call it on the thread of the window. Only Windows needs it.
#[cfg(windows)]
pub fn watch(window: usize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    // SAFETY: Windows checks the handle, and `on_message` lives as long as the program and only calls Windows.
    unsafe { SetWindowSubclass(window as HWND, Some(on_message), LISTENER, 0) };
}

/// Tells this listener from others on the same window.
#[cfg(windows)]
const LISTENER: usize = 0x4b494c4e;

/// Hears the messages of the window before the interface does.
#[cfg(windows)]
unsafe extern "system" fn on_message(
    window: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _listener: usize,
    _data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    match message {
        // Kiln is never in the way.
        WM_QUERYENDSESSION => return 1,
        // 0 when the user or another program stopped it after all.
        WM_ENDSESSION if wparam != 0 => leave(),
        _ => {}
    }
    // SAFETY: passes the message on as it came.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Stops the programs and ends Kiln at once, without a message about a crash. The usual way out can break here: the driver
/// of the graphics card is going too.
#[cfg(windows)]
fn leave() -> ! {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    // SAFETY: plain calls of Windows, on handles that are opened and closed here.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        for id in programs() {
            let program = OpenProcess(PROCESS_TERMINATE, 0, id);
            if !program.is_null() {
                TerminateProcess(program, 0);
                CloseHandle(program);
            }
        }
        TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::abort()
}
