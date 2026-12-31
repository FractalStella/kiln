//! Work beside the window: it runs on a thread of its own, and the window is drawn again when its answer is there.
use std::{
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, SendError, Sender, TryRecvError, channel},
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

/// `write` for a value kept as JSON. `failed` gets what went wrong, in words.
pub fn write_json(path: PathBuf, value: &impl serde::Serialize, failed: impl FnOnce(String) + Send + 'static) {
    match serde_json::to_vec_pretty(value) {
        Ok(bytes) => write(path, bytes, move |e| failed(e.to_string())),
        Err(e) => failed(e.to_string()),
    }
}

/// Runs `work` with its parallel parts (rayon) on threads of their own, and waits for it: call it on a worker thread.
/// The window's thread shares rayon's usual threads. While other work fills those, a brush stroke queues behind it.
pub fn aside<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        // Half of the processor: the other half stays free for the window.
        let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
        rayon::ThreadPoolBuilder::new().num_threads(threads).thread_name(|i| format!("kiln-aside-{i}")).build().ok()
    });
    match pool {
        Some(pool) => pool.install(work),
        None => work(),
    }
}

/// A file on its way to the disk (`write`).
struct Write {
    path: PathBuf,
    bytes: Vec<u8>,
    failed: Box<dyn FnOnce(std::io::Error) + Send>,
    _saving: Saving,
}

impl Write {
    fn run(self) {
        if let Err(e) = crate::util::files::save_file(&self.path, &self.bytes) {
            (self.failed)(e);
        }
    }
}

/// Saves a file (`util::files::save_file`) without holding up the window: making a file safe on the disk can take a
/// tenth of a second while something big is written too. Files are written one at a time in the order they came, so the
/// newest version of one stays. `failed` runs on the writing thread. Kiln does not close before it is done.
pub fn write(path: PathBuf, bytes: Vec<u8>, failed: impl FnOnce(std::io::Error) + Send + 'static) {
    static WRITER: Mutex<Option<Sender<Write>>> = Mutex::new(None);
    let file = Write { path, bytes, failed: Box::new(failed), _saving: saving() };
    let mut writer = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let to = writer.get_or_insert_with(|| {
        let (tx, rx) = channel::<Write>();
        std::thread::spawn(move || rx.into_iter().for_each(Write::run));
        tx
    });
    // The writing thread is gone only when it broke down.
    if let Err(SendError(file)) = to.send(file) {
        *writer = None;
        file.run();
    }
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
