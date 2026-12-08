// Files and folders: listing, and saving safely (a crash never leaves a half-written file).
use std::path::{Path, PathBuf};

pub fn files_into(dir: &Path, skip: &dyn Fn(&str) -> bool, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|n| skip(&n.to_string_lossy())) {
            continue;
        }
        if path.is_dir() {
            files_into(&path, skip, keep, out);
        } else if keep(&path) {
            out.push(path);
        }
    }
}

pub fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

pub fn save_file(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    save_with(path, |file| std::io::Write::write_all(file, bytes.as_ref()))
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
    temp.persist(&path).map_err(|e| e.error)?;
    // On Linux the rename is only durable once the folder itself is flushed.
    #[cfg(unix)]
    if let Ok(f) = std::fs::File::open(folder) {
        let _ = f.sync_all();
    }
    Ok(())
}

/// SHA-256 of some bytes as lower-case hex: download checks, and the ids and change checks Forge keeps.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
