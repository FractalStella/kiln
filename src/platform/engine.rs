//! Kiln's engine (its patched Godot): where it is installed and whether it was built for this Kiln.
use std::path::{Path, PathBuf};

/// The engine Kiln would run, and whether it can.
#[derive(Clone, Debug, PartialEq)]
pub enum Installed {
    Missing,
    /// Built from other engine patches than this Kiln's: the host scripts call engine code it may not have.
    Stale(PathBuf),
    Ready(PathBuf),
}

/// File name of the engine program.
pub fn program_name() -> &'static str {
    if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" }
}

/// Folder the engine is downloaded into.
pub fn install_dir() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|folder| folder.join("engine"))
}

/// True when `KILN_GODOT` names the engine (a developer build), so a download cannot replace it.
pub fn from_env() -> bool {
    std::env::var_os("KILN_GODOT").map(PathBuf::from).is_some_and(|path| path.is_file())
}

fn located() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|path| path.is_file()) {
        return Some(path);
    }
    install_dir().map(|folder| folder.join(program_name())).filter(|path| path.is_file())
}

pub fn installed() -> Installed {
    match located() {
        None => Installed::Missing,
        Some(path) if built_for_other_kiln(&path) => Installed::Stale(path),
        Some(path) => Installed::Ready(path),
    }
}

/// The engine, only when it was built for this Kiln.
pub fn binary() -> Option<PathBuf> {
    match installed() {
        Installed::Ready(path) => Some(path),
        _ => None,
    }
}

/// Compares the patches id written next to the engine by tools/build_engine.sh with this Kiln's. An engine with no id
/// predates the check, so it is old too. A Kiln built outside git has no id and accepts any engine.
pub fn built_for_other_kiln(engine: &Path) -> bool {
    stamp_differs(env!("KILN_ENGINE_PATCHES"), &std::fs::read_to_string(engine.with_file_name("kiln-patches.txt")).unwrap_or_default())
}

pub fn stamp_differs(ours: &str, built: &str) -> bool {
    !ours.is_empty() && built.trim() != ours
}

#[cfg(test)]
#[path = "../../tests/unit/platform/engine/tests.rs"]
mod tests;
