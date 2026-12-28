//! Puts a new file or folder where an old one is.

use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// How long a virus scanner may hold on to a new file.
const PATIENCE: Duration = Duration::from_secs(5);

/// Moves `new` to `target`, on the same disk. When that fails, the old one stays. The old one can be a program that is
/// running, even Kiln itself.
pub fn put_in_place(new: &Path, target: &Path) -> Result<()> {
    if !target.exists() || (cfg!(unix) && target.is_file()) {
        return rename(new, target);
    }
    swap(new, target)?;
    delete_old(target);
    Ok(())
}

/// Does the same as `put_in_place`, and keeps the old one beside it, for `take_back` or `delete_old`.
pub fn swap(new: &Path, target: &Path) -> Result<()> {
    let old = beside(target, "old");
    delete_old(target);
    if cfg!(unix) && target.is_file() {
        // This way there is a program at `target` at every moment, even when the computer goes off.
        // A disk that knows no links gets a copy, which has the name of the old one only when it is whole.
        let part = beside(target, "part");
        let copy = || fs::copy(target, &part).and_then(|_| fs::rename(&part, &old)).inspect_err(|_| delete(&part));
        fs::hard_link(target, &old).or_else(|_| copy())?;
        return rename(new, target).inspect_err(|_| delete_old(target));
    }
    // Windows lets nobody replace a program that runs, but it can get another name. For an instant there is none at
    // `target`. A virus scanner that holds the new one would make that seconds, so it is waited for before.
    let next = beside(target, "next");
    delete(&next);
    rename(new, &next)?;
    rename(target, &old).and_then(|()| rename(&next, target)).inspect_err(|_| {
        if !target.exists() {
            let _ = rename(&old, target);
        }
        delete(&next);
    })
}

/// Puts the one that `swap` kept back in its place. Without one, nothing happens.
pub fn take_back(target: &Path) -> Result<()> {
    let (old, bad) = (beside(target, "old"), beside(target, "bad"));
    if !old.exists() {
        return Ok(());
    }
    if target.exists() && !(cfg!(unix) && target.is_file()) {
        delete(&bad);
        rename(target, &bad)?;
    }
    rename(&old, target).inspect_err(|_| {
        let _ = rename(&bad, target);
    })?;
    delete(&bad);
    Ok(())
}

/// Tells whether an old one is still beside this.
pub fn has_old(target: &Path) -> bool {
    beside(target, "old").exists()
}

/// Deletes what was moved aside. A program that was running then can only be deleted after it ended, so Kiln does this
/// for itself when it starts.
pub fn delete_old(target: &Path) {
    delete(&beside(target, "old"));
    for left in ["bad", "next", "part"] {
        delete(&beside(target, left));
    }
}

/// Deletes a file or a folder, if it is there and nothing holds it.
fn delete(path: &Path) {
    let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}

/// The name of one that is aside: `kiln.exe.old`.
fn beside(target: &Path, ending: &str) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".");
    name.push(ending);
    name.into()
}

/// Renames, and tries again for a while when something holds on to the file.
fn rename(from: &Path, to: &Path) -> Result<()> {
    let start = Instant::now();
    loop {
        match fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() != ErrorKind::NotFound && start.elapsed() < PATIENCE => {
                thread::sleep(Duration::from_millis(250));
            }
            done => return done,
        }
    }
}
