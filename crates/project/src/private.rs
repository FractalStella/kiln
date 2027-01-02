//! What Kiln keeps beside the files of a project, in `.kiln/`. It stays on this computer: git never sees it.
//!
//! ```text
//! .kiln/
//!   cache/      safe to delete, Kiln makes it again
//!   backups/    safety copies, with a limit
//!   state/      small notes, to be left alone while Kiln is open
//! ```
//!
//! In each of the three, every owner has a folder: a module such as `forge`, or `project` for what all modules share.

use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kiln_base::files::{copy_folder, size_of};
use walkdir::WalkDir;

use crate::project::Project;

/// The start of the name of a folder with a safety copy. The time follows, in milliseconds.
const COPY: &str = "copy-";
/// How long a safety copy is kept.
const KEPT: Duration = Duration::from_secs(14 * 24 * 3600);
/// The most bytes that all safety copies of a project take together.
const MOST: u64 = 1 << 30;
/// A safety copy younger than this stays, however big it is.
const NEW: Duration = Duration::from_secs(24 * 3600);

impl Project {
    /// The folder for what `owner` can make again, such as previews.
    pub fn cache(&self, owner: &str) -> Result<PathBuf> {
        self.private("cache", owner)
    }

    /// The folder for small notes of `owner` that must not get lost while Kiln is open.
    pub fn state(&self, owner: &str) -> Result<PathBuf> {
        self.private("state", owner)
    }

    /// The folder for safety copies of `owner`. The limit is only for those that `back_up` and `put_aside` make.
    pub fn backups(&self, owner: &str) -> Result<PathBuf> {
        self.private("backups", owner)
    }

    /// Makes a safety copy of a file or folder, before something changes it, and tells where the copy is.
    pub fn back_up(&self, owner: &str, path: &Path) -> Result<PathBuf> {
        let copy = self.place_for_copy(owner, path)?;
        if path.is_dir() {
            copy_folder(path, &copy, |_| false)?;
        } else {
            fs::copy(path, &copy)?;
        }
        Ok(copy)
    }

    /// Makes a safety copy of a version of a file that is not on the disk, and tells where the copy is.
    pub fn keep(&self, owner: &str, path: &Path, bytes: &[u8]) -> Result<PathBuf> {
        let copy = self.place_for_copy(owner, path)?;
        fs::write(&copy, bytes)?;
        Ok(copy)
    }

    /// Makes a safety copy of a file, unless there is one that is younger than `time`. For a file that is saved often.
    pub fn back_up_every(&self, time: Duration, owner: &str, path: &Path) -> Result<()> {
        let Ok(inside) = path.strip_prefix(&self.folder) else { return Ok(()) };
        let is_new = |folder: &Path| made_at(folder).is_some_and(|made| made.elapsed().is_ok_and(|age| age < time));
        let mut copies = fs::read_dir(self.backups(owner)?)?.flatten().map(|entry| entry.path());
        if path.is_file() && !copies.any(|folder| is_new(&folder) && folder.join(inside).exists()) {
            self.back_up(owner, path)?;
        }
        Ok(())
    }

    /// Takes a file or folder out of the project, and tells where it is now. To delete something so that it can come back.
    pub fn put_aside(&self, owner: &str, path: &Path) -> Result<PathBuf> {
        let aside = self.place_for_copy(owner, path)?;
        fs::rename(path, &aside)?;
        Ok(aside)
    }

    /// The safety copies of `owner`, the newest first: when each was made, and the folder it is in.
    pub fn copies(&self, owner: &str) -> Result<Vec<(SystemTime, PathBuf)>> {
        let folders = fs::read_dir(self.backups(owner)?)?.flatten().map(|entry| entry.path());
        let mut copies: Vec<(SystemTime, PathBuf)> = folders.filter_map(|folder| Some((made_at(&folder)?, folder))).collect();
        copies.sort_by(|a, b| b.cmp(a));
        Ok(copies)
    }

    /// Deletes the safety copies that are too old, and the oldest ones when all together are too big. It reads their
    /// sizes, so it runs on a thread, when a project opens.
    pub fn tidy_backups(&self) -> Result<()> {
        let mut copies = vec![];
        let mut folders = WalkDir::new(self.folder.join(".kiln/backups")).min_depth(1).into_iter();
        while let Some(entry) = folders.next() {
            if let Ok(folder) = entry
                && folder.file_type().is_dir()
                && let Some(made) = made_at(folder.path())
            {
                copies.push((made, folder.into_path()));
                // What is in the copy belongs to it, whatever its name is.
                folders.skip_current_dir();
            }
        }
        copies.sort_by(|a, b| b.cmp(a));
        let mut kept = 0;
        for (n, (made, folder)) in copies.into_iter().enumerate() {
            // A clock that was set back makes a copy look as if it came from the future: it counts as new.
            let age = SystemTime::now().duration_since(made).unwrap_or_default();
            let size = size_of(&folder);
            // The newest one stays even when it alone is over the limit: it may be the only copy of what was deleted.
            let is_too_much = kept + size > MOST && age > NEW && n > 0;
            if age > KEPT || is_too_much {
                fs::remove_dir_all(folder)?;
            } else {
                kept += size;
            }
        }
        Ok(())
    }

    /// Deletes everything that Kiln can make again.
    pub fn clear_cache(&self) -> Result<()> {
        match fs::remove_dir_all(self.folder.join(".kiln/cache")) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// A folder in `.kiln/`, which is made when it is not there.
    fn private(&self, kind: &str, owner: &str) -> Result<PathBuf> {
        let root = self.folder.join(".kiln");
        let folder = root.join(kind).join(owner);
        fs::create_dir_all(&folder)?;
        // Neither git nor the engine looks into it.
        for (name, text) in [(".gitignore", "*\n"), (".gdignore", "")] {
            if !root.join(name).exists() {
                fs::write(root.join(name), text)?;
            }
        }
        Ok(folder)
    }

    /// A free place for a safety copy: a folder named after the time, and in it the path that the file has in the project.
    pub fn place_for_copy(&self, owner: &str, path: &Path) -> Result<PathBuf> {
        let owned = self.backups(owner)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        // Two copies in the same moment get two folders.
        let folder = (now..).map(|time| owned.join(format!("{COPY}{time}"))).find_map(|folder| match fs::create_dir(&folder) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => None,
            done => Some(done.map(|()| folder)),
        });
        let folder = folder.unwrap_or_else(|| Err(ErrorKind::AlreadyExists.into()))?;
        // A path that goes up (`..`) would leave the folder again.
        let is_plain = |inside: &&Path| inside.components().all(|part| matches!(part, Component::Normal(_)));
        let inside = path.strip_prefix(&self.folder).ok().filter(is_plain);
        let place = folder.join(inside.or(path.file_name().map(Path::new)).ok_or(ErrorKind::InvalidInput)?);
        fs::create_dir_all(place.parent().unwrap_or(&folder))?;
        Ok(place)
    }
}

/// When a safety copy was made. None for any other folder.
fn made_at(folder: &Path) -> Option<SystemTime> {
    let time = folder.file_name()?.to_str()?.strip_prefix(COPY)?.parse().ok()?;
    UNIX_EPOCH.checked_add(Duration::from_millis(time))
}
