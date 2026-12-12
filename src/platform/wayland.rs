//! Reading Kiln's own Wayland connection beside winit, for what winit 0.30 does not give: tablet pens
//! (`platform::tablet`) and drag-and-drop (`platform::drops`). Each reader runs its own event queue on its own thread.

use eframe::wgpu::rwh::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::protocol::{wl_callback::WlCallback, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

/// Kiln's connection and main window surface; `None` when Kiln is not a Wayland window.
pub fn connect(cc: &eframe::CreationContext<'_>) -> Option<(Connection, ObjectId)> {
    let RawDisplayHandle::Wayland(d) = cc.display_handle().ok()?.as_raw() else {
        return None;
    };
    let RawWindowHandle::Wayland(w) = cc.window_handle().ok()?.as_raw() else {
        return None;
    };
    // Safety (no other way: winit offers no tablet or drop events, and they only reach the connection that owns the
    // window): both pointers come from winit's live window and display. Each reader lives in the app, which eframe
    // drops before winit closes the display, and its Drop stops its thread first (`Stop`). libwayland lets a second
    // event queue read the same connection from another thread.
    unsafe {
        let backend = Backend::from_foreign_display(d.display.as_ptr().cast());
        let window = ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()).ok()?;
        Some((Connection::from_backend(backend), window))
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
