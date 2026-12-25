pub mod assets;
pub mod auto_export;
pub mod canonical;
pub mod class_cache;
pub mod doc;
pub mod entries;
pub mod godot;
pub mod histories;
pub mod kgame;
pub mod pack;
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
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

static DAMAGE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub fn note_damage(what: impl Into<String>) {
    if let Ok(mut d) = DAMAGE.lock() {
        d.push(what.into());
    }
}
pub fn take_damage() -> Vec<String> {
    DAMAGE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default()
}
pub fn parse<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> {
    match serde_json::from_slice(b) {
        Ok(v) => Some(v),
        Err(e) => {
            note_damage(e.to_string());
            None
        }
    }
}
pub fn keep_backup(path: &Path) {
    if !path.exists() {
        return;
    }
    let Some(n) = path.file_name() else { return };
    let bak = path.with_file_name(format!("{}.bak", n.to_string_lossy()));
    let _ = std::fs::remove_file(&bak);
    let _ = std::fs::hard_link(path, &bak);
}
/// Copies `file` into the private `.kiln/overwritten` folder under `root`, before something replaces what it holds.
pub fn keep_copy(root: &Path, file: &Path) -> Result<PathBuf> {
    let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let private = root.join(".kiln");
    let folder = private.join("overwritten");
    std::fs::create_dir_all(&folder)?;
    if !private.join(".gitignore").exists() {
        let _ = std::fs::write(private.join(".gitignore"), "*\n");
    }
    let kept = folder.join(format!("{stamp}-{name}"));
    std::fs::copy(file, &kept)?;
    Ok(kept)
}
/// Saves a JSON file of a game. An editor shows a file it cannot read (git's conflict marks, a slip made by hand) as
/// empty, so such a file is first copied to `.kiln/overwritten`; without the copy nothing is written.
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
/// Saves a document's entries: as text with its data in the project store inside
/// a Kiln project, as one self-contained file elsewhere (docs/file-formats.md).
pub fn save_doc(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    pack::save(path, &pack::kind_for(path), entries)
}
/// Saves everything inside one file, wherever it is (Save as single file, autosave).
pub fn save_single(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    pack::save_single(path, &pack::kind_for(path), entries)
}
pub fn load_doc(path: &Path) -> Result<HashMap<String, Vec<u8>>> {
    Ok(pack::load(path)?.entries)
}

#[cfg(test)]
#[path = "../../tests/unit/project/format_tests.rs"]
mod format_tests;
