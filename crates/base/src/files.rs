//! Files and folders: listing, copying, and saving safely.

use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::{NamedTempFile, TempDir};
use walkdir::{DirEntry, WalkDir};

/// The end of the name of a file that is still being written. A crash can leave one behind.
pub const UNFINISHED: &str = ".kiln-tmp";

/// Saves a file so that a crash never leaves it half written: the old file stays until the new one is complete. Makes the
/// folder when there is none.
pub fn save_file(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Result<()> {
    save_with(path, |file| file.write_all(bytes.as_ref()))
}

/// Saves data as readable JSON, as safely as `save_file`.
pub fn save_json(path: impl AsRef<Path>, value: &(impl serde::Serialize + ?Sized)) -> Result<()> {
    save_file(path, serde_json::to_vec_pretty(value)?)
}

/// Does the same as `save_file` for a file written bit by bit: `fill` writes it. When `fill` fails, the old file stays.
pub fn save_with(path: impl AsRef<Path>, fill: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    // Saving through a link changes the file behind it, not the link. A link that leads nowhere is replaced.
    let path = fs::canonicalize(&path).unwrap_or_else(|_| path.as_ref().to_path_buf());
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let old = fs::metadata(&path).ok().map(|old| old.permissions());
    if old.as_ref().is_some_and(|old| old.readonly()) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mut new = tempfile::Builder::new().prefix(".").suffix(UNFINISHED).tempfile_in(folder)?;
    fill(new.as_file_mut())?;
    if let Some(permissions) = old.or_else(new_file_permissions) {
        new.as_file().set_permissions(permissions)?;
    }
    new.as_file().sync_all()?;
    swap_in(new, &path)?;
    // On Linux the swap itself is only safe from a crash once the folder is written too.
    #[cfg(unix)]
    if let Ok(folder) = File::open(folder) {
        let _ = folder.sync_all();
    }
    Ok(())
}

/// Gives the usual permissions of a new file. Linux needs them because a temporary file can only be read by its owner.
fn new_file_permissions() -> Option<fs::Permissions> {
    #[cfg(unix)]
    return Some(std::os::unix::fs::PermissionsExt::from_mode(0o644));
    #[cfg(not(unix))]
    None
}

/// Puts a finished temporary file in the place of `path`. Windows refuses while another program has `path` open, and an
/// antivirus or the search index opens every new file for a moment, so this tries for about a third of a second.
fn swap_in(mut new: NamedTempFile, path: &Path) -> Result<()> {
    const TRIES: u32 = 10;
    const SHARING_VIOLATION: i32 = 32;
    let mut tries = 1;
    loop {
        let refused = match new.persist(path) {
            Ok(_) => return Ok(()),
            Err(refused) => refused,
        };
        let held = refused.error.kind() == ErrorKind::PermissionDenied || refused.error.raw_os_error() == Some(SHARING_VIOLATION);
        if !cfg!(windows) || !held || tries == TRIES {
            return Err(refused.error);
        }
        new = refused.file;
        tries += 1;
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Reads a text file, or gives an empty text when there is no such file. Any other trouble is an error (no access, not
/// text), so that nobody saves an empty file over one that could not be read.
pub fn read_or_empty(path: impl AsRef<Path>) -> Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// Changes a text file: `change` gets the old text and gives the new one. Saves only when they differ, and tells whether
/// they did. A missing file starts empty.
pub fn edit_text(path: impl AsRef<Path>, change: impl FnOnce(&str) -> String) -> Result<bool> {
    let old = read_or_empty(&path)?;
    let new = change(&old);
    if new == old {
        return Ok(false);
    }
    save_file(path, new).map(|()| true)
}

/// The start of the name of a folder where Kiln prepares or deletes something. A crash can leave one behind.
pub const WORK: &str = ".work-";
/// A folder like that which is older was left by a Kiln that was stopped.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 3600);

/// Makes a folder in `folder` to prepare something in, on the same disk as where it will be. It goes when the result is
/// dropped. Those that were left behind go too.
pub fn work_folder(folder: &Path) -> Result<TempDir> {
    for entry in fs::read_dir(folder)?.flatten() {
        let is_old = written_at(&entry.path()).and_then(|at| at.elapsed().ok()).is_some_and(|age| age > LEFT_BEHIND);
        if is_old && entry.file_name().to_string_lossy().starts_with(WORK) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    tempfile::Builder::new().prefix(WORK).tempdir_in(folder)
}

/// Deletes a file or a folder. Either all of it is gone, or on an error nothing: Windows lets nobody delete what is in use. A
/// link goes itself, never what it points at.
pub fn delete_whole(path: &Path) -> Result<()> {
    let work = work_folder(path.parent().ok_or(ErrorKind::InvalidInput)?)?;
    // What is left when something still holds a file of it goes with a later `work_folder`.
    fs::rename(path, work.path().join("old"))
}

/// The bytes that a file takes, or a folder with all that is in it. What a link points at is not counted.
pub fn size_of(path: &Path) -> u64 {
    let files = WalkDir::new(path).into_iter().flatten().filter(|file| file.file_type().is_file());
    files.filter_map(|file| file.metadata().ok()).map(|file| file.len()).sum()
}

/// Lists the files in a folder and its subfolders, sorted by name. `skip` gets the name of each file and folder and says
/// which to leave out; `keep` gets the path of each file left and says which to list. What cannot be read is left out.
pub fn files_in(folder: &Path, skip: impl Fn(&str) -> bool, keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let found = walk(folder, |entry| skip(&entry.file_name().to_string_lossy()));
    found
        .flatten()
        .filter(|entry| entry.depth() > 0 && entry.file_type().is_file())
        .map(DirEntry::into_path)
        .filter(|path| keep(path))
        .collect()
}

/// Whether a file or folder with this name holds nothing that the user made: it is hidden, or another tool made it.
/// `is_on_top`: it is right in the project or game. Only there are builds left out: deeper, those are names that a user can
/// give, such as `art/target`.
pub fn is_not_source(name: &str, is_on_top: bool) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "__pycache__") || is_on_top && matches!(name, "builds" | "target")
}

/// What is in a folder and its subfolders, one after the other, for a look at a folder that can be endless: the caller stops
/// when it has enough. `deep`: how many folders down it goes. `skip` gets each name and how deep it is, 1 in the folder
/// itself. Links are not followed, and what cannot be read is left out.
pub fn look_through(folder: &Path, deep: usize, skip: impl Fn(&str, usize) -> bool) -> impl Iterator<Item = DirEntry> {
    let entries = WalkDir::new(folder).min_depth(1).max_depth(deep).into_iter();
    entries.filter_entry(move |entry| entry.depth() == 0 || !skip(&entry.file_name().to_string_lossy(), entry.depth())).flatten()
}

/// Copies a folder. `skip` gets each path and says which to leave out. Links are copied as the files they lead to; a link
/// that leads nowhere, or back to a folder it is in, is left out.
pub fn copy_folder(from: &Path, to: &Path, skip: impl Fn(&Path) -> bool) -> Result<()> {
    fs::create_dir_all(to)?;
    let copy = fs::canonicalize(to)?;
    if fs::canonicalize(from)? == copy {
        // Copying a file onto itself empties it.
        return Err(Error::new(ErrorKind::InvalidInput, "a folder cannot be copied onto itself"));
    }
    // A copy placed inside the folder itself must not copy the copy.
    let left_out = |entry: &DirEntry| skip(entry.path()) || is_same_folder(entry, &copy);
    for entry in walk(from, left_out) {
        let entry = entry?;
        let inside = entry.path().strip_prefix(from).map_err(Error::other)?;
        if entry.file_type().is_dir() {
            fs::create_dir_all(to.join(inside))?;
        } else if entry.file_type().is_file() {
            fs::copy(entry.path(), to.join(inside))?;
        }
    }
    Ok(())
}

/// Goes through a folder and everything in it, except what `skip` leaves out and the links that lead nowhere or back to a
/// folder they are in (following those would never end).
fn walk(folder: &Path, skip: impl Fn(&DirEntry) -> bool) -> impl Iterator<Item = std::result::Result<DirEntry, walkdir::Error>> {
    let entries = WalkDir::new(folder).follow_links(true).sort_by_file_name().into_iter();
    let wanted = move |entry: &DirEntry| entry.depth() == 0 || !skip(entry);
    entries.filter_entry(wanted).filter(|entry| !entry.as_ref().is_err_and(is_bad_link))
}

/// Tells whether an error of `walk` is only about a link that leads nowhere or in circles.
fn is_bad_link(error: &walkdir::Error) -> bool {
    error.loop_ancestor().is_some() || error.path().is_some_and(|path| path.is_symlink() && !path.exists())
}

/// Tells whether an entry is this folder (given by its real path).
fn is_same_folder(entry: &DirEntry, folder: &Path) -> bool {
    entry.file_type().is_dir() && fs::canonicalize(entry.path()).is_ok_and(|real| real == folder)
}

/// Tells whether two paths lead to the same file or folder, also when one is written another way (a link, `..`).
pub fn is_same_place(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.into());
    a == b || real(a) == real(b)
}

/// The text of a path with `/` between its parts on every system, for files that also open on another one.
pub fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Tells whether a file has one of these extensions, in capitals or not: `has_ext(path, &["png", "jpg"])`.
pub fn has_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension().is_some_and(|ext| exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
}

/// Tells when a file or folder was last changed. None when it cannot be read.
pub fn written_at(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|about| about.modified()).ok()
}
