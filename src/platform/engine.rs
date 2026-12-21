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
    env_engine().is_some()
}

fn env_engine() -> Option<PathBuf> {
    std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|path| path.is_file())
}

fn located() -> Option<PathBuf> {
    if let Some(path) = env_engine() {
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

/// Any installed engine, even one built for another Kiln: enough for scripts that open no game (WebP, mod signing),
/// which an engine update must not break. Anything that opens a game needs `binary()`: older engines cannot read game.kgame.
pub fn any() -> Option<PathBuf> {
    located()
}

/// The engine, only when it was built for this Kiln.
pub fn binary() -> Option<PathBuf> {
    match installed() {
        Installed::Ready(path) => Some(path),
        Installed::Stale(path) if ALLOW_STALE.load(std::sync::atomic::Ordering::Relaxed) => Some(path),
        _ => None,
    }
}

static ALLOW_STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The way out when no released engine matches this Kiln: run the installed one anyway, until Kiln is closed.
pub fn allow_stale() {
    ALLOW_STALE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Compares the patches id written next to the engine by tools/build_engine.sh with this Kiln's. An engine with no id
/// predates the check, so it is old too. A Kiln built outside git has no id and accepts any engine.
pub fn built_for_other_kiln(engine: &Path) -> bool {
    stamp_differs(env!("KILN_ENGINE_PATCHES"), &std::fs::read_to_string(engine.with_file_name("kiln-patches.txt")).unwrap_or_default())
}

/// A headless engine running `script` (a GDScript `SceneTree`, written to the temp folder as `name`), in `project`
/// when given, with `args` after `--`. The caller sets up pipes and runs it.
pub fn script_command(
    engine: &Path,
    name: &str,
    script: &str,
    project: Option<&Path>,
    args: &[std::ffi::OsString],
) -> anyhow::Result<std::process::Command> {
    let path: PathBuf = std::env::temp_dir().join(format!("kiln-{name}-{}.gd", std::process::id()));
    std::fs::write(&path, script).map_err(|error| anyhow::anyhow!("Could not write the engine script: {error}"))?;
    let mut command = crate::platform::quiet_command::quiet_command(engine);
    command.arg("--headless");
    if let Some(project) = project {
        command.arg("--path").arg(project);
    }
    command.arg("-s").arg(&path).arg("--").args(args);
    Ok(command)
}

/// Runs `script` to the end (see `script_command`) and returns what it printed.
pub fn run_script(
    engine: &Path,
    name: &str,
    script: &str,
    project: Option<&Path>,
    args: &[std::ffi::OsString],
) -> anyhow::Result<std::process::Output> {
    script_command(engine, name, script, project, args)?.output().map_err(|error| anyhow::anyhow!("Could not start the engine: {error}"))
}

pub fn stamp_differs(ours: &str, built: &str) -> bool {
    !ours.is_empty() && built.trim() != ours
}

#[cfg(test)]
#[path = "../../tests/unit/platform/engine/tests.rs"]
mod tests;
