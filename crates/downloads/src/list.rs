//! All downloads, for a window that shows them. Two run at once, and the others wait for their turn.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::get::{Error, Progress, Result};

/// More at once would mostly share the same connection.
const AT_ONCE: usize = 2;

/// The work of a download: `Tool::install`, or `get` and what comes after it.
type Work = Arc<dyn Fn(&Progress) -> Result<()> + Send + Sync>;

/// The list. A copy of it is the same list.
#[derive(Clone)]
pub struct Downloads(Arc<Shared>);

struct Shared {
    list: Mutex<List>,
    changed: Box<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct List {
    entries: Vec<Entry>,
    last_id: u64,
    /// The first download since nothing was left to do. Those before it do not count in `fraction`.
    first_id: u64,
}

struct Entry {
    download: Download,
    work: Work,
}

/// A line of the window.
#[derive(Clone, Debug)]
pub struct Download {
    /// Names this download in the calls below.
    pub id: u64,
    /// "Blender 5.2.5".
    pub name: String,
    pub state: State,
    pub progress: Arc<Progress>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting,
    Running,
    Done,
    /// Why, in words.
    Failed(String),
}

impl Download {
    /// Tells whether it waits or runs, and nobody removed it.
    fn is_going(&self) -> bool {
        matches!(self.state, State::Waiting | State::Running) && !self.progress.is_stopped()
    }
}

impl Downloads {
    /// Makes an empty list. `changed` is called when a download starts or ends, from any thread: it wakes the window.
    pub fn new(changed: impl Fn() + Send + Sync + 'static) -> Downloads {
        Downloads(Arc::new(Shared { list: Mutex::default(), changed: Box::new(changed) }))
    }

    /// Adds a download, and gives its id. One with the same name that waits or runs is not added twice; one that ended
    /// makes place for the new one.
    pub fn add(&self, name: &str, work: impl Fn(&Progress) -> Result<()> + Send + Sync + 'static) -> u64 {
        let mut list = self.lock();
        let mut going = list.entries.iter().map(|entry| &entry.download).filter(|download| download.is_going());
        if let Some(same) = going.clone().find(|download| download.name == name) {
            return same.id;
        }
        let idle = going.next().is_none();
        list.entries.retain(|entry| entry.download.name != name || entry.download.state == State::Running);
        list.last_id += 1;
        let id = list.last_id;
        if idle {
            list.first_id = id;
        }
        let download = Download { id, name: name.into(), state: State::Waiting, progress: Arc::default() };
        list.entries.push(Entry { download, work: Arc::new(work) });
        drop(list);
        self.start_next();
        id
    }

    /// The downloads, in the order they were added. Those that are done or failed stay until `remove`.
    pub fn all(&self) -> Vec<Download> {
        // One that was removed is there until its thread has ended, but nobody sees it.
        let list = self.lock();
        let shown = list.entries.iter().filter(|entry| !entry.download.progress.is_stopped());
        shown.map(|entry| entry.download.clone()).collect()
    }

    /// How far all of them are together, from 0 to 1. None when nothing waits or runs.
    pub fn fraction(&self) -> Option<f32> {
        let all = self.all();
        let first = self.lock().first_id;
        if !all.iter().any(Download::is_going) {
            return None;
        }
        let parts: Vec<f32> = all
            .iter()
            .filter_map(|download| match download.state {
                State::Waiting => Some(0.0),
                State::Running => Some(download.progress.fraction().unwrap_or(0.0)),
                State::Done if download.id >= first => Some(1.0),
                State::Done | State::Failed(_) => None,
            })
            .collect();
        Some(parts.iter().sum::<f32>() / parts.len() as f32)
    }

    /// Takes a download off the list. One that runs is stopped first, and leaves nothing behind.
    pub fn remove(&self, id: u64) {
        let mut list = self.lock();
        for entry in &list.entries {
            if entry.download.id == id {
                entry.download.progress.stop();
            }
        }
        // One that runs leaves the list when its thread has ended.
        list.entries.retain(|entry| entry.download.id != id || entry.download.state == State::Running);
        drop(list);
        (self.0.changed)();
    }

    /// Tries a download that failed once more.
    pub fn retry(&self, id: u64) {
        let mut list = self.lock();
        if let Some(entry) = list.entries.iter_mut().find(|entry| entry.download.id == id)
            && matches!(entry.download.state, State::Failed(_))
        {
            entry.download.state = State::Waiting;
            entry.download.progress = Arc::default();
        }
        drop(list);
        self.start_next();
    }

    /// Starts as many as may run at once.
    fn start_next(&self) {
        let mut list = self.lock();
        let mut running = list.entries.iter().filter(|entry| entry.download.state == State::Running).count();
        for entry in &mut list.entries {
            if running < AT_ONCE && entry.download.state == State::Waiting {
                entry.download.state = State::Running;
                running += 1;
                let (all, id) = (self.clone(), entry.download.id);
                let (work, progress) = (entry.work.clone(), entry.download.progress.clone());
                thread::spawn(move || {
                    // Without this, a mistake in the work would keep its place among those that run for ever.
                    let ended = catch_unwind(AssertUnwindSafe(|| work(&progress)));
                    all.end(id, ended.unwrap_or_else(|_| Err(Error::Failed("The download ended by a mistake in Kiln".into()))));
                });
            }
        }
        drop(list);
        (self.0.changed)();
    }

    /// Notes how a download ended.
    fn end(&self, id: u64, how: Result<()>) {
        let mut list = self.lock();
        list.entries.retain(|entry| entry.download.id != id || !entry.download.progress.is_stopped());
        if let Some(entry) = list.entries.iter_mut().find(|entry| entry.download.id == id) {
            entry.download.state = how.map_or_else(|e| State::Failed(e.to_string()), |()| State::Done);
        }
        drop(list);
        self.start_next();
    }

    fn lock(&self) -> MutexGuard<'_, List> {
        self.0.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
