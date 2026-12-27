// Files and folders: listing, and saving safely (a crash never leaves a half-written file).
use std::path::{Path, PathBuf};

pub fn files_into(dir: &Path, skip: &dyn Fn(&str) -> bool, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    files_inside(dir, skip, keep, &mut vec![], out);
}

/// `around`: as in `copy_into`.
fn files_inside(dir: &Path, skip: &dyn Fn(&str) -> bool, keep: &dyn Fn(&Path) -> bool, around: &mut Vec<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(real) = std::fs::canonicalize(dir) else { return };
    around.push(real);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|n| skip(&n.to_string_lossy())) {
            continue;
        }
        if path.is_dir() {
            if !entry.file_type().is_ok_and(|t| t.is_symlink()) || link_ends(&path, around) {
                files_inside(&path, skip, keep, around, out);
            }
        } else if keep(&path) {
            out.push(path);
        }
    }
    around.pop();
}

/// A link that leads to something, and not back to a folder being walked: following that one never ends.
fn link_ends(link: &Path, around: &[PathBuf]) -> bool {
    std::fs::canonicalize(link).is_ok_and(|real| !around.iter().any(|folder| folder.starts_with(&real)))
}

pub fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Folders a scan of a game's files never enters: hidden ones (.godot, .git), exported builds (builds/) and other
/// tools' output. The one skip list for every project scan.
pub fn not_source(name: &str) -> bool {
    hidden(name) || matches!(name, "builds" | "node_modules" | "target" | "__pycache__")
}

/// When a file or folder was last written, or None when it cannot be read.
pub fn written_at(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub fn has_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// The game's files under `dir` with one of these extensions (any case), outside `not_source` folders.
pub fn source_files(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    let mut out = vec![];
    files_into(dir, &not_source, &|p| has_ext(p, exts), &mut out);
    out
}

/// Reads all of it, but gives up past `most` bytes: a small packed file can unpack to more than the memory holds.
pub fn read_up_to(from: impl std::io::Read, most: u64) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    std::io::Read::read_to_end(&mut std::io::Read::take(from, most + 1), &mut out)?;
    if out.len() as u64 > most {
        return Err(std::io::Error::new(std::io::ErrorKind::FileTooLarge, "the file unpacks to more than Kiln reads"));
    }
    Ok(out)
}

pub fn save_file(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    save_with(path, |file| std::io::Write::write_all(file, bytes.as_ref()))
}

/// Saves a value as readable JSON, making its folder when there is none.
pub fn save_json<T: serde::Serialize + ?Sized>(path: impl AsRef<Path>, value: &T) -> anyhow::Result<()> {
    if let Some(folder) = path.as_ref().parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(save_file(path, serde_json::to_vec_pretty(value)?)?)
}

/// The text of `path`, "" when there is no such file. Any other trouble (locked, no access, not text) is an error, so
/// that text to write back is never made from nothing.
pub fn read_or_empty(path: impl AsRef<Path>) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// Changes a text file with `change` and saves it; says whether anything changed. A file that cannot be read stays as
/// it is, one that is not there starts empty.
pub fn edit_text(path: impl AsRef<Path>, change: impl FnOnce(&str) -> String) -> std::io::Result<bool> {
    let old = read_or_empty(&path)?;
    let new = change(&old);
    if new == old {
        return Ok(false);
    }
    save_file(path, new).map(|()| true)
}

/// Makes a folder `name` in `parent` that was not there: "name 2" and so on when it is taken.
pub fn new_folder(parent: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mut path = parent.join(name);
    for n in 2.. {
        match std::fs::create_dir(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => path = parent.join(format!("{name} {n}")),
            made => return made.map(|()| path),
        }
    }
    unreachable!("a free number is always found")
}

// Writes through `fill` into a temporary file next to `path`, then swaps it in. The
// temporary file (tempfile) has a unique name and is deleted if anything fails.
// A symlink is followed, so the file it points to is the one replaced.
pub fn save_with(path: impl AsRef<Path>, fill: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>) -> std::io::Result<()> {
    let path = std::fs::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf());
    let name = path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?.to_string_lossy().to_string();
    let folder = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let old = std::fs::metadata(&path).ok().map(|m| m.permissions());
    if old.as_ref().is_some_and(|p| p.readonly()) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let mut temp = tempfile::Builder::new().prefix(&format!(".{name}.")).suffix(".kiln-tmp").tempfile_in(folder)?;
    fill(temp.as_file_mut())?;
    match old {
        Some(p) => temp.as_file().set_permissions(p)?,
        // tempfile creates its file owner-only (0600); a new file gets the usual 0644 instead.
        #[cfg(unix)]
        None => {
            use std::os::unix::fs::PermissionsExt;
            temp.as_file().set_permissions(std::fs::Permissions::from_mode(0o644))?
        }
        #[cfg(not(unix))]
        None => {}
    }
    temp.as_file().sync_all()?;
    swap_in(temp, &path)?;
    // On Linux the rename is only durable once the folder itself is flushed.
    #[cfg(unix)]
    if let Ok(f) = std::fs::File::open(folder) {
        let _ = f.sync_all();
    }
    Ok(())
}

/// How often, and how long apart, a file that another program has open is tried again: a virus scanner or the search index
/// of Windows opens each file just after it was written, and lets go within moments.
const SWAP_TRIES: u32 = 10;
const SWAP_WAIT: std::time::Duration = std::time::Duration::from_millis(30);

/// Puts `temp` in the place of `path`. Only Windows refuses that while somebody else has `path` open.
fn swap_in(mut temp: tempfile::NamedTempFile, path: &Path) -> std::io::Result<()> {
    for _ in 1..SWAP_TRIES {
        match temp.persist(path) {
            Err(e) if cfg!(windows) && e.error.kind() == std::io::ErrorKind::PermissionDenied => temp = e.file,
            Err(e) if cfg!(windows) && e.error.raw_os_error() == Some(SHARING_VIOLATION) => temp = e.file,
            done => return done.map(drop).map_err(|e| e.error),
        }
        std::thread::sleep(SWAP_WAIT);
    }
    temp.persist(path).map(drop).map_err(|e| e.error)
}

/// Windows' error for a file that another program has open.
const SHARING_VIOLATION: i32 = 32;

/// Moves a folder. A rename when it can; across drives a full copy into a temporary sibling, renamed into place,
/// and only then the original is deleted, so a failed copy leaves the original as it was.
pub fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temporary = to.with_file_name(format!(".{name}.moving"));
    let _ = std::fs::remove_dir_all(&temporary);
    let mut left = vec![];
    if let Err(e) = copy_into(from, &temporary, &|_| false, &mut vec![], &mut left) {
        let _ = std::fs::remove_dir_all(&temporary);
        return Err(e);
    }
    // The original goes, so the links that could not be followed move as links.
    #[cfg(unix)]
    for (link, at) in left {
        std::os::unix::fs::symlink(std::fs::read_link(link)?, at)?;
    }
    std::fs::rename(&temporary, to)?;
    std::fs::remove_dir_all(from)
}

/// Copies a folder, without what `skip` answers true for (it gets each full path). Links are followed, so the copy
/// stands on its own; a link that leads nowhere or back to a folder being copied is left out.
pub fn copy_folder(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> std::io::Result<()> {
    copy_into(from, to, skip, &mut vec![], &mut vec![])
}

/// `around`: the real places of the folders being copied, outermost first. `left`: each link left out, and where its
/// copy would stand.
fn copy_into(
    from: &Path,
    to: &Path,
    skip: &dyn Fn(&Path) -> bool,
    around: &mut Vec<PathBuf>,
    left: &mut Vec<(PathBuf, PathBuf)>,
) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    around.push(std::fs::canonicalize(from)?);
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        if skip(&path) {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_symlink() && !link_ends(&path, around) {
            left.push((path, target));
        } else if path.is_dir() {
            copy_into(&path, &target, skip, around, left)?;
        } else {
            std::fs::copy(&path, target)?;
        }
    }
    around.pop();
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/util/files/tests.rs"]
mod tests;
