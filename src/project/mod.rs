pub mod assets;
pub mod auto_export;
pub mod canonical;
pub mod doc;
pub mod entries;
pub mod godot;
pub mod kgame;
pub mod pack;
pub mod packages;
pub mod refs;
pub mod store;
pub mod team;
pub mod tres;
pub mod workspace;

use anyhow::Result;
use std::{collections::HashMap, path::Path};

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
