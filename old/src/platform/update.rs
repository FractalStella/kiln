//! Where this Kiln's program is. Finding and installing new versions is in `updates/`.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Where this Kiln's program file is, read once at start-up. After an update has replaced the file, asking the system
/// again gives the old, deleted file on Linux ("kiln (deleted)"), so the restart and git's merge driver use this one.
pub fn own_exe() -> Option<PathBuf> {
    EXE.get_or_init(|| std::env::current_exe().ok().map(|p| strip_deleted(&p))).clone()
}
pub fn strip_deleted(exe: &Path) -> PathBuf {
    let text = exe.to_string_lossy();
    match text.strip_suffix(" (deleted)") {
        Some(live) => PathBuf::from(live),
        None => exe.to_path_buf(),
    }
}

// Builds run from target/ never update themselves: an update would replace the binary cargo just built.
pub fn is_dev_build() -> bool {
    own_exe().map(|p| p.components().any(|c| c.as_os_str() == "target")).unwrap_or(true)
}
