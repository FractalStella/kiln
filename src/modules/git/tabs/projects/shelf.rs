//! Uncommitted work while a pull or merge runs: set aside in `.git/kiln-shelf`, and put back over the new files when the
//! merge is finished, or as it was when it is cancelled. It is written down before a file changes, so nothing is lost
//! when Kiln stops half way.
use super::{kiln_merge, vcs};
use crate::modules::{Level, notify};
use crate::platform::git;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, TryLockError},
};

const FOLDER: &str = "kiln-shelf";
/// The list of what is on the shelf. Written last, so a shelf without it was never filled.
const LIST: &str = "shelf.json";

/// One file set aside: how the last commit has it and how the user left it; None where it does not exist.
struct Shelved {
    file: String,
    base: Option<Vec<u8>>,
    mine: Option<Vec<u8>>,
}

/// A line of the list. The versions are files beside it.
#[derive(Serialize, Deserialize)]
struct Line {
    file: String,
    base: Option<String>,
    mine: Option<String>,
}

static MOVING: Mutex<()> = Mutex::new(());

/// Held while a pull or merge runs, so nothing else puts the work back under it.
pub fn hold() -> MutexGuard<'static, ()> {
    MOVING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a pull or merge runs now, also one that Home started.
pub fn moving() -> bool {
    matches!(MOVING.try_lock(), Err(TryLockError::WouldBlock))
}

fn folder(p: &Path) -> Result<PathBuf> {
    Ok(git::git_dir(p)?.join(FOLDER))
}

/// Whether work is set aside.
pub fn filled(p: &Path) -> bool {
    folder(p).is_ok_and(|d| d.join(LIST).is_file())
}

/// A file as the last commit has it.
fn committed(p: &Path, file: &str) -> Result<Option<Vec<u8>>> {
    vcs::stored(p, &format!("HEAD:{file}"))
}

fn write(p: &Path, file: &str, bytes: Option<&[u8]>) -> Result<()> {
    let to = p.join(file);
    let Some(bytes) = bytes else {
        return if to.is_file() { Ok(std::fs::remove_file(to)?) } else { Ok(()) };
    };
    if std::fs::read(&to).is_ok_and(|now| now == bytes) {
        return Ok(());
    }
    to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    Ok(std::fs::write(to, bytes)?)
}

/// Sets every uncommitted change of a tracked file aside. Does nothing when there is none.
pub fn fill(p: &Path) -> Result<()> {
    if !git::has_commits(p) {
        bail!("Make a first commit first");
    }
    crate::project::store::before_git(p, false)?;
    let mut work = vec![];
    // A folder is a submodule: git keeps its place, not its files.
    for f in vcs::changes(p)?.into_iter().filter(|f| f.tracked() && !p.join(&f.path).is_dir()) {
        let to = p.join(&f.path);
        let mine = if to.is_file() { Some(std::fs::read(&to).with_context(|| format!("Could not read {}", f.path))?) } else { None };
        work.push(Shelved { base: committed(p, &f.path)?, mine, file: f.path });
    }
    if work.is_empty() {
        return Ok(());
    }
    vcs::rescue(p, None)?;
    keep(p, &work).context("Nothing was changed: your uncommitted work could not be set aside")?;
    let cleared = work.iter().try_for_each(|s| write(p, &s.file, s.base.as_deref())).and_then(|_| {
        let list: Vec<u8> = work.iter().flat_map(|s| s.file.bytes().chain([0])).collect();
        git::run_with_input(p, &["reset", "-q", "HEAD", "--pathspec-from-file=-", "--pathspec-file-nul"], &list).map(|_| ())
    });
    if cleared.is_err() {
        put_back(p, false);
    }
    cleared.context("Nothing was changed: your uncommitted work could not be set aside")
}

/// Writes the shelf down.
fn keep(p: &Path, work: &[Shelved]) -> Result<()> {
    let at = folder(p)?;
    if at.is_dir() {
        std::fs::remove_dir_all(&at)?;
    }
    std::fs::create_dir_all(&at)?;
    let mut list = vec![];
    for (n, s) in work.iter().enumerate() {
        let version = |name: &str, bytes: &Option<Vec<u8>>| -> Result<Option<String>> {
            let Some(bytes) = bytes else { return Ok(None) };
            let name = format!("{n}-{name}");
            std::fs::write(at.join(&name), bytes)?;
            Ok(Some(name))
        };
        list.push(Line { file: s.file.clone(), base: version("base", &s.base)?, mine: version("mine", &s.mine)? });
    }
    Ok(crate::util::files::save_file(at.join(LIST), serde_json::to_vec_pretty(&list)?)?)
}

fn read(at: &Path) -> Result<Vec<Shelved>> {
    let list: Vec<Line> = serde_json::from_slice(&std::fs::read(at.join(LIST))?)?;
    let version = |name: Option<String>| name.map(|n| std::fs::read(at.join(n))).transpose();
    list.into_iter().map(|l| Ok(Shelved { base: version(l.base)?, mine: version(l.mine)?, file: l.file })).collect()
}

/// Puts the work back: over the files of the new commit (`merged`), or as it was. None when nothing was set aside, else
/// what the user should know about single files.
pub fn put_back(p: &Path, merged: bool) -> Option<Vec<String>> {
    let at = folder(p).ok().filter(|d| d.join(LIST).is_file())?;
    let work = match read(&at) {
        Ok(work) => work,
        Err(e) => return Some(vec![format!("your uncommitted work is still in .git/{FOLDER}, as it could not be read: {e:#}")]),
    };
    let (mut notes, mut stuck) = (vec![], false);
    for s in &work {
        let done = combined(p, s, merged, &mut notes).and_then(|b| write(p, &s.file, b.as_deref()));
        if let Err(e) = done {
            stuck = true;
            notes.push(format!("{}: could not be put back, your version is in .git/{FOLDER}: {e:#}", s.file));
        }
    }
    // Moved, not deleted, while a file of it is not back: the next pull needs the place.
    if stuck {
        let _ = git::git_dir(p).map(|d| std::fs::rename(&at, d.join(format!("{FOLDER}-{}", vcs::stamp()))));
    } else {
        let _ = std::fs::remove_dir_all(&at);
    }
    Some(notes)
}

/// What a file holds once the work on it is back; None deletes it.
fn combined(p: &Path, s: &Shelved, merged: bool, notes: &mut Vec<String>) -> Result<Option<Vec<u8>>> {
    if !merged {
        return Ok(s.mine.clone());
    }
    let theirs = committed(p, &s.file)?;
    if theirs == s.base {
        return Ok(s.mine.clone());
    }
    let mut note = |text: &str| notes.push(format!("{}: {text}", s.file));
    Ok(match (&s.mine, theirs) {
        (Some(m), Some(t)) => match kiln_merge::merge_file(&s.file, s.base.as_deref(), m, &t) {
            Ok((bytes, report)) => {
                if !report.both_changed.is_empty() {
                    vcs::keep_copy(p, "merged", &s.file, "theirs", &t)?;
                }
                let said = report.summary();
                if !said.is_empty() {
                    note(&said);
                }
                Some(bytes)
            }
            Err(_) => {
                vcs::keep_copy(p, "merged", &s.file, "theirs", &t)?;
                note("kept your version, theirs is saved in .git/kiln-rescue");
                Some(m.clone())
            }
        },
        (Some(m), None) => {
            note("they deleted it, you changed it: kept yours");
            Some(m.clone())
        }
        (None, Some(t)) => {
            note("you deleted it, they changed it: kept theirs");
            Some(t)
        }
        (None, None) => None,
    })
}

/// `put_back` once a merge that had stopped is over, and says so.
pub fn give_back(p: &Path, merged: bool) {
    let Some(notes) = put_back(p, merged) else { return };
    let back = "Your uncommitted work is back in your files";
    if notes.is_empty() { notify(Level::Info, back) } else { notify(Level::Warn, format!("{back}: {}", notes.join(" · "))) }
}

/// Puts back what a merge left that was finished elsewhere, or that Kiln could not see to its end.
pub fn give_back_left_over(p: &Path) {
    let Ok(_free) = MOVING.try_lock() else { return };
    if filled(p) && !git::busy(p) {
        give_back(p, true);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/shelf/tests.rs"]
mod tests;
