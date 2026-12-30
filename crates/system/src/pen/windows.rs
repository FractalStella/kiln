//! How a pen leans on Windows. Its place and its pressure reach the interface by themselves.
use super::{Said, say};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::Pointer::{GetPointerPenInfo, POINTER_PEN_INFO};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PEN_MASK_ROTATION, PEN_MASK_TILT_X, PEN_MASK_TILT_Y, WM_POINTERDOWN, WM_POINTERLEAVE, WM_POINTERUPDATE,
};

/// Tells this listener from others on the same window.
const LISTENER: usize = 0x4b50454e;

/// Listens to the pen on a window. Call it on the thread of the window.
pub fn watch(window: usize) {
    // SAFETY: Windows checks the handle, and `on_message` lives as long as the program and only calls Windows.
    unsafe { SetWindowSubclass(window as HWND, Some(on_message), LISTENER, 0) };
}

/// Hears the messages of the window before the interface does.
unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _listener: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_POINTERDOWN | WM_POINTERUPDATE => {
            // The id of the pointer is the lower half.
            let id = (wparam & 0xffff) as u32;
            let mut pen = POINTER_PEN_INFO::default();
            // SAFETY: it only fills in `pen`. For a finger or a mouse it fails.
            if unsafe { GetPointerPenInfo(id, &mut pen) } != 0 {
                let tells = |what: u32| pen.penMask & what != 0;
                say(|said| {
                    said.tilt = tells(PEN_MASK_TILT_X | PEN_MASK_TILT_Y).then_some((pen.tiltX as f32, pen.tiltY as f32));
                    said.barrel.turn = tells(PEN_MASK_ROTATION).then_some(pen.rotation as f32 / 360.0);
                });
            }
        }
        WM_POINTERLEAVE => say(|said| *said = Said::default()),
        _ => {}
    }
    // SAFETY: passes the message on as it came.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
