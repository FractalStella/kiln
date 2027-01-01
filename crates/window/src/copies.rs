//! Safety copies of work that is not saved, for after a crash or a power cut. Without a screen.
//!
//! Each Kiln that runs has a folder of its own, with a list and one file for each open document. A lock beside it says that
//! this Kiln still runs, so another one leaves the folder alone. The list is written after the files, and what it does not
//! name any more is deleted last: when a copy breaks off in the middle, the one before is still whole.
use crate::open::Marks;
use kiln_base::files::save_json;
use kiln_base::time::unix_now;
use kiln_documents::document::{self, Document};
use kiln_nodes::id::Id;
use kiln_system::background::{self, Job};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, TryLockError};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

const LIST: &str = "list.json";
/// How the name of the lock ends. It stands beside the folder, so it is there first.
const LOCK: &str = "lock";
const COPY: &str = "copy";

/// What a list says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct List {
    /// The folder of the project that was open.
    project: Option<PathBuf>,
    /// When it was written, in Unix seconds.
    at: i64,
    works: Vec<Kept>,
}

/// One document that was not saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The id of its module.
    pub kind: String,
    /// What the user knew it by.
    pub name: String,
    /// Its own file. None when it never was saved.
    pub file: Option<PathBuf>,
    /// The name of the copy.
    copy: String,
}

/// Makes a document of what a module had when it was asked. It runs on a thread, so what takes long (making PNGs) is in it.
pub type Work = Box<dyn FnOnce() -> Result<Document> + Send>;

/// Work that needs a copy.
pub struct Unsaved {
    pub id: Id,
    /// At which steps it was when `work` was taken. The same as at the last copy writes nothing again.
    pub changes: Marks,
    pub kind: String,
    pub name: String,
    pub file: Option<PathBuf>,
    pub work: Work,
}

/// A document that has its copy: at which change, and the name of that.
type Done = HashMap<Id, (Marks, String)>;
/// What is copied now, and what could not be.
type Written = (Done, Vec<String>);

/// The copies of this Kiln.
pub struct Copies {
    folder: PathBuf,
    /// Dropped last: another Kiln offers what is in the folder from then on.
    lock: File,
    done: Done,
    job: Option<Job<Result<Written>>>,
    /// Copies made so far. Each has another name, so none is written over.
    made: u64,
}

impl Copies {
    /// Begins a folder in `place`, the folder for the copies of every Kiln.
    pub fn begin(place: &Path) -> Result<Copies> {
        fs::create_dir_all(place)?;
        for try_ in 0..100 {
            let name = format!("{}-{}-{try_}", unix_now(), std::process::id());
            let lock = File::options().write(true).create_new(true).open(place.join(&name).with_extension(LOCK));
            let lock = match lock {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                lock => lock?,
            };
            lock.try_lock().map_err(Error::from)?;
            return Ok(Copies { folder: place.join(name), lock, done: Done::new(), job: None, made: 0 });
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// Copies all work that is not saved, on a thread; what is not in `unsaved` loses its copy. `project` is the one that is
    /// open. False when the last copy is not finished: ask again later.
    pub fn keep(&mut self, unsaved: Vec<Unsaved>, project: Option<&Path>, wake: impl FnMut() + Send + 'static) -> bool {
        if self.job.is_some() {
            return false;
        }
        if unsaved.is_empty() && self.done.is_empty() {
            return true;
        }
        let first = self.made;
        self.made += unsaved.len() as u64;
        let (folder, before, project) = (self.folder.clone(), self.done.clone(), project.map(Path::to_owned));
        self.job = Some(background::start(wake, move || write(&folder, unsaved, before, project, first)));
        true
    }

    /// What came of the last [`keep`](Self::keep): None while it runs, then once either the names of the documents that
    /// could not be copied, or why nothing could.
    pub fn finished(&mut self) -> Option<Result<Vec<String>>> {
        Some(match background::take(&mut self.job)? {
            Some(Ok((done, failed))) => {
                self.done = done;
                Ok(failed)
            }
            Some(Err(e)) => Err(e),
            None => Err(Error::other("a module broke while its work was copied")),
        })
    }

    /// Kiln closes and everything is saved or thrown away on purpose: nothing is left to bring back.
    pub fn end(self) {
        // A thread that still writes would make the folder again.
        let mut job = self.job;
        while job.is_some() && background::take(&mut job).is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        forget(&self.folder);
        drop(self.lock);
    }
}

/// Writes the copies, then the list, and then deletes what the list no longer names.
fn write(folder: &Path, unsaved: Vec<Unsaved>, before: Done, project: Option<PathBuf>, first: u64) -> Result<Written> {
    fs::create_dir_all(folder)?;
    let (mut done, mut works, mut failed) = (Done::new(), Vec::new(), Vec::new());
    for (i, Unsaved { id, changes, kind, name, file, work }) in unsaved.into_iter().enumerate() {
        let last = before.get(&id);
        let copy = match last.filter(|(at, _)| *at == changes) {
            Some(same) => Some(same.clone()),
            None => {
                let copy = format!("{}.{COPY}", first + i as u64);
                match work().and_then(|document| document::save_single(&folder.join(&copy), &document)) {
                    Ok(()) => Some((changes, copy)),
                    Err(e) => {
                        failed.push(format!("{name}: {e}"));
                        // An older copy is better than none.
                        last.cloned()
                    }
                }
            }
        };
        if let Some(copy) = copy {
            works.push(Kept { kind, name, file, copy: copy.1.clone() });
            done.insert(id, copy);
        }
    }
    save_json(folder.join(LIST), &List { project, at: unix_now(), works })?;
    for entry in fs::read_dir(folder)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != LIST && !done.values().any(|(_, copy)| *copy == name) {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok((done, failed))
}

/// What a Kiln left that did not close by itself.
#[derive(Debug)]
pub struct Left {
    folder: PathBuf,
    /// Keeps other Kilns from offering it too.
    _lock: File,
    pub project: Option<PathBuf>,
    /// When the copies were made, in Unix seconds.
    pub at: i64,
    pub works: Vec<Kept>,
}

impl Left {
    /// Reads a copy.
    pub fn read(&self, work: &Kept) -> Result<Document> {
        Ok(document::open(&self.folder.join(&work.copy))?.document)
    }
    /// Deletes it for good.
    pub fn forget(self) {
        forget(&self.folder);
    }
}

/// Deletes a folder with copies, and its lock.
fn forget(folder: &Path) {
    // Of a folder that is only half deleted, nothing must be offered: the list goes first.
    let _ = fs::remove_file(folder.join(LIST));
    let _ = fs::remove_dir_all(folder);
    let _ = fs::remove_file(folder.with_extension(LOCK));
}

/// What Kilns that are gone left in `place`, the newest first. What they left empty is tidied away.
pub fn left_in(place: &Path) -> Vec<Left> {
    let mut found = Vec::new();
    for lock in fs::read_dir(place).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if lock.extension().is_none_or(|end| end != LOCK) {
            continue;
        }
        let Ok(file) = File::options().write(true).open(&lock) else { continue };
        match file.try_lock() {
            Ok(()) => {}
            // It still runs. Any other error: this disk has no locks, and then it could be running too.
            Err(TryLockError::WouldBlock | TryLockError::Error(_)) => continue,
        }
        let folder = lock.with_extension("");
        let text = match fs::read(folder.join(LIST)) {
            Err(e) if e.kind() != ErrorKind::NotFound => continue, // The disk may give it another time.
            text => text.unwrap_or_default(),
        };
        match serde_json::from_slice::<List>(&text) {
            Ok(list) if !list.works.is_empty() => {
                found.push(Left { folder, _lock: file, project: list.project, at: list.at, works: list.works });
            }
            Err(_) if !text.is_empty() => {} // A list this Kiln cannot read: another version may.
            _ => forget(&folder),
        }
    }
    found.sort_by_key(|left| std::cmp::Reverse(left.at));
    found
}
