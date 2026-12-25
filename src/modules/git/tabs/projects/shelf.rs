//! Uncommitted work while a pull or merge runs: set aside in `.git/kiln-shelf`, and put back over the new files when the
//! merge is finished, or as it was when it is cancelled. It is written down before a file changes, so nothing is lost
//! when Kiln stops half way, and a shelf that still holds work is never deleted or filled again.
use super::{kiln_merge, vcs};
use crate::modules::{Level, notify};
use crate::platform::git;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, TryLockError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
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
/// How many tasks change a project or wait for their turn to. Tidying up when a project is read ([`hold_if_free`]) is
/// none: it would grey the buttons each time a project is opened.
static TASKS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    /// How often this thread holds [`MOVING`]: a task holds it from start to end, and calls what holds it by itself.
    static HOLDS: Cell<usize> = const { Cell::new(0) };
}

/// See [`hold`].
pub struct Held {
    _lock: Option<MutexGuard<'static, ()>>,
    task: bool,
}

impl Held {
    fn new(lock: Option<MutexGuard<'static, ()>>, task: bool) -> Held {
        HOLDS.set(HOLDS.get() + 1);
        Held { _lock: lock, task }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        HOLDS.set(HOLDS.get() - 1);
        if self.task {
            TASKS.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Held by whatever changes a project, so that nothing else changes it or puts work back under it. Waits for its turn.
pub fn hold() -> Held {
    TASKS.fetch_add(1, Ordering::SeqCst);
    let first = HOLDS.get() == 0;
    Held::new(first.then(|| MOVING.lock().unwrap_or_else(|e| e.into_inner())), true)
}

/// The same for tidying up, which can also be done later: None while another thread has the project.
pub fn hold_if_free() -> Option<Held> {
    if HOLDS.get() > 0 {
        return Some(Held::new(None, false));
    }
    match MOVING.try_lock() {
        Ok(lock) => Some(Held::new(Some(lock), false)),
        Err(TryLockError::Poisoned(e)) => Some(Held::new(Some(e.into_inner()), false)),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Whether a task changes a project now, also a pull that Home started.
pub fn moving() -> bool {
    TASKS.load(Ordering::SeqCst) > 0
}

/// Waits for what still changes a project, before Kiln closes, after `background::wait` did for what must not be broken
/// off. A pull may be: it can hang on the network, and what it set aside comes back at the next start.
pub fn wait() {
    const LONGEST: Duration = Duration::from_secs(10);
    let tidying = || matches!(MOVING.try_lock(), Err(TryLockError::WouldBlock));
    crate::ui::background::wait_while(LONGEST, || moving() || tidying());
}

/// A project that is one folder of a larger repository has no shelf: the one there holds files named from the top.
fn folder(p: &Path) -> Result<PathBuf> {
    vcs::own_only(p)?;
    Ok(git::git_dir(p)?.join(FOLDER))
}

/// Whether work is set aside.
pub fn filled(p: &Path) -> bool {
    folder(p).is_ok_and(|d| d.join(LIST).is_file())
}

/// A file as the last commit has it.
fn committed(p: &Path, file: &str) -> Result<Option<Vec<u8>>> {
    vcs::stored(p, &format!("HEAD:./{file}"))
}

/// A file as it is now; None where there is none. A link is refused: writing to it changes the file it points to.
fn on_disk(at: &Path) -> Result<Option<Vec<u8>>> {
    if vcs::is_link(at) {
        bail!("it is a link to another file");
    }
    if at.exists() { Ok(Some(std::fs::read(at)?)) } else { Ok(None) }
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
        let mine = on_disk(&p.join(&f.path)).with_context(|| format!("Commit {} first: it cannot be set aside", f.path))?;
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
        put_back(p);
    }
    cleared.context("Nothing was changed: your uncommitted work could not be set aside")
}

/// Writes the shelf down.
fn keep(p: &Path, work: &[Shelved]) -> Result<()> {
    let at = folder(p)?;
    if filled(p) {
        bail!("Earlier work is still in .git/{FOLDER}");
    }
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

/// Moves a shelf that could not be emptied out of the way, as the next pull needs its place. Gives its folder.
fn set_apart(at: &Path) -> String {
    let name = format!("{FOLDER}-{}", vcs::stamp());
    if std::fs::rename(at, at.with_file_name(&name)).is_ok() { name } else { FOLDER.into() }
}

/// Puts the work back over the files of the last commit, which is the one from before when a merge was cancelled. None
/// when nothing was set aside, else what the user should know about single files.
pub fn put_back(p: &Path) -> Option<Vec<String>> {
    let at = folder(p).ok().filter(|d| d.join(LIST).is_file())?;
    let work = match read(&at) {
        Ok(work) => work,
        Err(e) => return Some(vec![format!("it could not be read ({e:#}) and is kept in .git/{}", set_apart(&at))]),
    };
    let open: Option<BTreeSet<String>> = vcs::changes(p).ok().map(|files| files.into_iter().map(|f| f.path).collect());
    let (mut notes, mut stuck) = (vec![], vec![]);
    for s in &work {
        // Without git's word every file counts as changed.
        let changed = open.as_ref().is_none_or(|files| files.contains(&s.file));
        if let Err(e) = put_back_file(p, s, changed, &mut notes) {
            stuck.push(format!("{} ({e:#})", s.file));
        }
    }
    if stuck.is_empty() {
        // The list first: without it a folder that could not be deleted is empty.
        let _ = std::fs::remove_file(at.join(LIST)).and_then(|_| std::fs::remove_dir_all(&at));
    } else {
        notes.push(format!("could not be put back: {}. Your versions are in .git/{}", stuck.join(", "), set_apart(&at)));
    }
    Some(notes)
}

/// Puts one file back. One that was edited since it was set aside (`changed`: git lists it) keeps its newer text, and
/// the older version goes to the rescue folder.
fn put_back_file(p: &Path, s: &Shelved, changed: bool, notes: &mut Vec<String>) -> Result<()> {
    let now = on_disk(&p.join(&s.file))?;
    if now == s.mine {
        return Ok(());
    }
    let head = committed(p, &s.file)?;
    // git does not list an ignored file, which is not in the commit.
    if now != head && (changed || head.is_none()) {
        let Some(mine) = &s.mine else {
            notes.push(format!("{}: you deleted it, then it was changed: kept as it is now", s.file));
            return Ok(());
        };
        vcs::keep_copy(p, "set-aside", &s.file, "older", mine)?;
        notes.push(format!(
            "{}: it was changed since, so it stays as it is now, and the older version is saved in .git/kiln-rescue",
            s.file
        ));
        return Ok(());
    }
    write(p, &s.file, combined(p, s, head, notes)?.as_deref())
}

/// What a file holds once the work on it is back over `theirs`, the last commit's version; None deletes it.
fn combined(p: &Path, s: &Shelved, theirs: Option<Vec<u8>>, notes: &mut Vec<String>) -> Result<Option<Vec<u8>>> {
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

/// `put_back`, and says so.
pub fn give_back(p: &Path) {
    let Some(notes) = put_back(p) else { return };
    if notes.is_empty() {
        notify(Level::Info, "Your uncommitted work is back in your files");
    } else {
        notify(Level::Warn, format!("About your uncommitted work: {}", notes.join(" · ")));
    }
}

/// Empties a shelf that is left over from a merge that ended elsewhere, before another one starts. Fails when work is
/// still on it.
pub fn settle(p: &Path) -> Result<()> {
    if !git::busy(p) {
        give_back(p);
    }
    if filled(p) {
        bail!("Uncommitted work from an earlier merge is still in .git/{FOLDER}. Nothing was changed");
    }
    Ok(())
}

/// `settle` when a project is opened, for a thread that holds the project. A merge that is still open keeps its shelf.
pub fn give_back_left_over(p: &Path) {
    if !git::busy(p) {
        give_back(p);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/shelf/tests.rs"]
mod tests;
