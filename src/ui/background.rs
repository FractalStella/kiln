//! Work beside the window: it runs on a thread of its own, and the window is drawn again when its answer is there.
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// An answer that is on its way.
pub type Pending<T> = Receiver<T>;

pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let answer = work();
        let _ = tx.send(answer);
        super::files::repaint();
    });
    rx
}

/// Empties the slot when its work has ended: with the answer, or with None when it broke off.
pub fn done<T>(slot: &mut Option<Pending<T>>) -> Option<Option<T>> {
    let got = match slot.as_ref()?.try_recv() {
        Ok(value) => Some(value),
        Err(TryRecvError::Disconnected) => None,
        Err(TryRecvError::Empty) => return None,
    };
    *slot = None;
    Some(got)
}
