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
    use std::io::Write;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::fs::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf());
    let name = path.file_name().ok_or(std::io::ErrorKind::InvalidInput)?.to_string_lossy();
    let temp =
        path.with_file_name(format!(".{name}.{}-{}.kiln-tmp", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let old = std::fs::metadata(&path).ok().map(|m| m.permissions());
    if old.as_ref().is_some_and(|p| p.readonly()) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let done = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes.as_ref())?;
        if let Some(p) = old {
            file.set_permissions(p)?;
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, &path)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}
