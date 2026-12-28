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
    // Windows lets nobody replace a program that runs, but it can get another name.
    let old = old_name(target);
    delete_old(target);
    rename(target, &old)?;
    rename(new, target).inspect_err(|_| {
        let _ = rename(&old, target);
    })?;
    delete_old(target);
    Ok(())
}

/// Deletes what `put_in_place` moved aside. A program that was running then can only be deleted after it ended, so Kiln
/// does this for itself when it starts.
pub fn delete_old(target: &Path) {
    let old = old_name(target);
    let _ = if old.is_dir() { fs::remove_dir_all(old) } else { fs::remove_file(old) };
}

/// The name of the old one while it is aside: `kiln.exe.old`.
fn old_name(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".old");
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
