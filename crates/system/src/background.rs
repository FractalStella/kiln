//! Work beside the window, on a thread of its own, so that Kiln never stands still.
//!
//! - [`start`] begins it and gives a [`Job`], which whoever asked keeps.
//! - [`take`] looks in every frame whether the answer is there. Who drops the job gets no answer: a file that was asked
//!   for by a document that is closed goes nowhere.
//! - [`stay_open`] is for work that would lose something when it breaks off: Kiln [waits](wait) for it before it closes.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// Work that takes longer than this says "Loading…". Most takes less, and would only flash it.
pub const SLOW: Duration = Duration::from_millis(300);

/// Work whose answer is on its way.
#[derive(Debug)]
pub struct Job<T>(Receiver<T>);

/// Calls its function when it goes, also when the work broke off.
struct Wake<F: FnMut()>(F);

impl<F: FnMut()> Drop for Wake<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Does `work` on a thread of its own. `wake` is called when it ended, to draw the window again.
pub fn start<T: Send + 'static>(wake: impl FnMut() + Send + 'static, work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    let (answer, job) = channel();
    thread::spawn(move || {
        // Made first, so it goes last: by then the answer, or that there is none, can be seen.
        let _wake = Wake(wake);
        let answer = answer;
        // Nobody waits for it any more when this fails.
        let _ = answer.send(work());
    });
    Job(job)
}

/// Empties `job` when its work ended, and gives the answer: `Some(None)` when it broke off without one.
pub fn take<T>(job: &mut Option<Job<T>>) -> Option<Option<T>> {
    let answer = match job.as_ref()?.0.try_recv() {
        Ok(answer) => Some(answer),
        Err(TryRecvError::Disconnected) => None,
        Err(TryRecvError::Empty) => return None,
    };
    *job = None;
    Some(answer)
}

/// How many [`StayOpen`] there are.
static STAYING: AtomicUsize = AtomicUsize::new(0);

/// Kiln does not close while one of these lives.
#[derive(Debug)]
pub struct StayOpen(());

/// Keeps Kiln open. Take it before [`start`] and move it into the work.
pub fn stay_open() -> StayOpen {
    STAYING.fetch_add(1, Ordering::SeqCst);
    StayOpen(())
}

impl Drop for StayOpen {
    fn drop(&mut self) {
        STAYING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Waits before Kiln closes until all work that keeps it open has ended, and tells whether it did. Never longer than
/// `longest`: a disk or a git hook can hang.
pub fn wait(longest: Duration) -> bool {
    let since = Instant::now();
    while STAYING.load(Ordering::SeqCst) > 0 {
        if since.elapsed() >= longest {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    true
}
