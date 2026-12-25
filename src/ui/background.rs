//! Work beside the window: it runs on a thread of its own, and the window is drawn again when its answer is there.
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant},
};

/// Work that takes longer than this says "Loading…". Most takes less, and would only flash it.
pub const SLOW: Duration = Duration::from_millis(300);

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

static SAVING: AtomicUsize = AtomicUsize::new(0);

/// See [`saving`].
pub struct Saving(());

/// For work that would lose something when it is broken off: Kiln does not close while this lives. Take it before `start`,
/// and move it into the work.
pub fn saving() -> Saving {
    SAVING.fetch_add(1, Ordering::SeqCst);
    Saving(())
}

impl Drop for Saving {
    fn drop(&mut self) {
        SAVING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Waits for that work, before Kiln closes. Not for ever: a disk or a git hook can hang.
pub fn wait() {
    const LONGEST: Duration = Duration::from_secs(60);
    wait_while(LONGEST, || SAVING.load(Ordering::SeqCst) > 0);
}

/// Waits while `busy`, but no longer than `longest`.
pub fn wait_while(longest: Duration, busy: impl Fn() -> bool) {
    const LOOK_EVERY: Duration = Duration::from_millis(50);
    let since = Instant::now();
    while busy() && since.elapsed() < longest {
        std::thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/background/tests.rs"]
mod tests;
