//! Reading Kiln's own Wayland connection beside winit, for what winit 0.30 does not give: tablet pens
//! (`platform::tablet`) and drag-and-drop (`platform::drops`). Each reader runs its own event queue on its own thread.
//! Also how Kiln's windows wait for the screen there (`pace`).

use eframe::wgpu::rwh::{HasDisplayHandle, RawDisplayHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use wayland_backend::client::Backend;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

/// Kiln's connection; `None` when Kiln is not a Wayland window.
pub fn connect(cc: &eframe::CreationContext<'_>) -> Option<Connection> {
    let RawDisplayHandle::Wayland(d) = cc.display_handle().ok()?.as_raw() else {
        return None;
    };
    // Safety (no other way: winit offers no tablet or drop events, and they only reach the connection that owns the
    // window): the pointer comes from winit's live display. Each reader lives in the app, which eframe
    // drops before winit closes the display, and its Drop stops its thread first (`Stop`). libwayland lets a second
    // event queue read the same connection from another thread.
    let backend = unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) };
    Some(Connection::from_backend(backend))
}

/// Lets the compositor alone pace Kiln's windows. winit already draws a frame only when the compositor asks for one,
/// which is what waiting for the screen means on Wayland; the graphics driver's own wait comes on top of it, which is
/// probably why Kiln stopped at 83 frames a second on a 165 Hz screen (not measured with this yet). eframe's OpenGL side
/// drops the second wait too, because it can hang on a hidden window. Where the compositor allows tearing (some do for a
/// full-screen window), a frame may tear: egui-wgpu cannot ask for "never tear, else wait". Cheap to call every frame.
pub fn pace(frame: &mut eframe::Frame) {
    let wayland = frame.display_handle().is_ok_and(|d| matches!(d.as_raw(), RawDisplayHandle::Wayland(_)));
    if let Some(now) = frame.wgpu_surface_config().filter(|_| wayland) {
        frame.set_wgpu_surface_config(eframe::egui_wgpu::SurfaceConfig { present_mode: eframe::wgpu::PresentMode::AutoNoVsync, ..now });
    }
}

/// Runs `setup` (given the stop flag, for a reader that waits inside an event) then dispatches `queue` into `state` on a new thread named `name`, until stopped.
pub fn spawn<R: Dispatch<WlCallback, ()> + Send + 'static>(
    name: &str,
    conn: Connection,
    mut queue: EventQueue<R>,
    mut state: R,
    setup: impl FnOnce(&mut EventQueue<R>, &mut R, Arc<AtomicBool>) -> bool + Send + 'static,
) -> Option<Stop<R>> {
    let (alive, ended) = std::sync::mpsc::channel::<()>();
    let stop = Arc::new(AtomicBool::new(false));
    let qh = queue.handle();
    let quit = stop.clone();
    let told = stop.clone();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _alive = alive;
            if !setup(&mut queue, &mut state, told) {
                return;
            }
            while !quit.load(Ordering::Relaxed) && queue.blocking_dispatch(&mut state).is_ok() {}
        })
        .ok()?;
    Some(Stop { conn, qh, stop, ended })
}

/// Stops a reader thread: sets the flag, then wakes it with a server round trip (`sync`).
pub struct Stop<R> {
    conn: Connection,
    qh: QueueHandle<R>,
    stop: Arc<AtomicBool>,
    ended: Receiver<()>,
}

/// How long quitting waits for a reader thread; the compositor answers a `sync` at once.
const STOP_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

impl<R: Dispatch<WlCallback, ()> + 'static> Stop<R> {
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        self.conn.display().sync(&self.qh, ());
        let _ = self.conn.flush();
        // On a timeout (compositor not answering) quitting goes on; the thread may then read a closed display.
        let _ = self.ended.recv_timeout(STOP_WAIT);
    }
}
