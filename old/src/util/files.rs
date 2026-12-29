// What is left of the file helpers after the general ones moved to `crates/base/src/files.rs`. Each goes with its own piece:
// `not_source` and `source_files` with projects, `move_folder` with Forge, `new_folder` with Fonts, `read_up_to` with brushes.
use std::path::{Path, PathBuf};

/// Folders a scan of a game's files never enters: hidden ones (.godot, .git), exported builds (builds/) and other
/// tools' output. The one skip list for every project scan.
pub fn not_source(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "builds" | "node_modules" | "target" | "__pycache__")
}

/// The game's files under `dir` with one of these extensions (any case), outside `not_source` folders.
pub fn source_files(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    kiln_base::files::files_in(dir, not_source, |p| kiln_base::files::has_ext(p, exts))
}

/// A link that leads to something, and not back to a folder being walked: following that one never ends.
fn link_ends(link: &Path, around: &[PathBuf]) -> bool {
    std::fs::canonicalize(link).is_ok_and(|real| !around.iter().any(|folder| folder.starts_with(&real)))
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
