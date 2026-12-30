//! Reads Kiln's own Wayland connection beside the interface, for what that does not hear: pens and drops. Each reader has
//! a queue and a thread of its own.
use crate::window::Screen;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;
use wayland_backend::client::Backend;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

/// How long Kiln waits for a reader when it closes. The desktop answers at once.
pub const STOP_WAIT: Duration = Duration::from_millis(500);

/// Kiln's connection. None when it is not on Wayland.
pub fn connect(screen: Screen) -> Option<Connection> {
    let Screen::Wayland(display) = screen else { return None };
    // SAFETY: the display is that of Kiln's open windows. Pens and drops only reach the connection that has the window, so
    // there is no other way. The reader ends before the display closes (`Reading`), and libwayland lets several threads
    // read one connection, each its own queue.
    let backend = unsafe { Backend::from_foreign_display(display.as_ptr().cast()) };
    Some(Connection::from_backend(backend))
}

/// Reads into `state` on a new thread, after `begin`, which says whether there is something to read. `begin` also gets the
/// sign that Kiln closes, for a reader that waits by itself.
pub fn read<R: Dispatch<WlCallback, ()> + Send + 'static>(
    name: &str,
    connection: Connection,
    mut state: R,
    begin: impl FnOnce(&mut EventQueue<R>, &mut R, Arc<AtomicBool>) -> bool + Send + 'static,
) -> Option<Reading<R>> {
    let mut queue = connection.new_event_queue();
    let (alive, ended) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let reading = Reading { connection, handle: queue.handle(), stop: stop.clone(), ended };
    let work = move || {
        let _alive = alive;
        if begin(&mut queue, &mut state, stop.clone()) {
            while !stop.load(Ordering::Relaxed) && queue.blocking_dispatch(&mut state).is_ok() {}
        }
    };
    thread::Builder::new().name(name.into()).spawn(work).ok()?;
    Some(reading)
}

/// A reader at work. It stops when this is dropped.
pub struct Reading<R: Dispatch<WlCallback, ()> + 'static> {
    connection: Connection,
    handle: QueueHandle<R>,
    stop: Arc<AtomicBool>,
    ended: Receiver<()>,
}

impl<R: Dispatch<WlCallback, ()> + 'static> Reading<R> {
    /// Calls the reader, on its own thread: it gets the end of a `WlCallback`.
    pub fn call(&self) {
        self.connection.display().sync(&self.handle, ());
        // A connection that broke ends the reader by itself.
        let _ = self.connection.flush();
    }
}

impl<R: Dispatch<WlCallback, ()> + 'static> Drop for Reading<R> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // It wakes the thread.
        self.call();
        // It says nothing, and only ends. A desktop that hangs must not keep Kiln open.
        let _ = self.ended.recv_timeout(STOP_WAIT);
    }
}
