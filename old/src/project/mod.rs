pub mod assets;
pub mod auto_export;
pub mod class_cache;
pub mod godot;
pub mod histories;
pub mod kgame;
pub mod packages;
pub mod refs;
pub mod release;
pub mod repo;
pub mod scene_merge;
pub mod scene_read;
pub mod scene_text;
pub mod store;
pub mod team;
pub mod tres;
pub mod workspace;

use anyhow::Result;
use std::path::{Path, PathBuf};

/// Saves a JSON file of a game. An editor shows a file it cannot read (git's conflict marks, a slip made by hand) as
/// empty, so such a file is first copied (`Project::back_up` in `project/`); without the copy nothing is written.
pub fn save_game_json(path: &Path, text: &str) -> Result<()> {
    let unreadable = |old: Vec<u8>| !old.trim_ascii().is_empty() && serde_json::from_slice::<serde::de::IgnoredAny>(&old).is_err();
    if path.extension().is_some_and(|x| x == "json") && std::fs::read(path).is_ok_and(unreadable) {
        let root = godot::game_of(path).or_else(|| path.parent().map(Path::to_path_buf)).unwrap_or_default();
        let kept = keep_copy(&root, path)?;
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let told = format!("{name} could not be read, so it was replaced. The old file is in {}", kept.display());
        crate::modules::notify(crate::modules::Level::Warn, told);
    }
    Ok(crate::util::files::save_file(path, text)?)
}
#[cfg(test)]
#[path = "../../tests/unit/project/format_tests.rs"]
mod format_tests;
