pub mod assets;
pub mod auto_export;
pub mod entries;
pub mod godot;
pub mod packages;
pub mod team;
pub mod tres;
pub mod workspace;

use anyhow::Result;
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::Path,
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
/// Project files are format 2: a zip with a `manifest.json` that says which Kiln wrote it. Files without one are format 1 and load as before.
pub const FORMAT: u32 = 2;
pub fn manifest() -> Vec<u8> {
    serde_json::to_vec_pretty(&serde_json::json!({"format": FORMAT, "kiln": crate::update::VERSION})).unwrap_or_default()
}
pub fn format_of(e: &HashMap<String, Vec<u8>>) -> u32 {
    e.get("manifest.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok()).and_then(|v| v["format"].as_u64()).unwrap_or(1)
        as u32
}

// A .kiln project is one zip holding every tab's data plus the shared texture library.
pub fn write_zip(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let mut all: Vec<(String, Vec<u8>)> = entries.to_vec();
    all.retain(|e| e.0 != "manifest.json");
    all.push(("manifest.json".into(), manifest()));
    let entries = &all[..];
    Ok(crate::util::files::save_with(path, |f| {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(f));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(entries.iter().any(|e| e.1.len() as u64 >= u32::MAX as u64));
        for (n, b) in entries {
            z.start_file(n, opt)?;
            z.write_all(b)?;
        }
        z.finish()?.flush()?;
        Ok(())
    })?)
}
pub fn read_zip(path: &Path) -> Result<HashMap<String, Vec<u8>>> {
    let f = std::fs::File::open(path)?;
    let mut z = zip::ZipArchive::new(f)?;
    let mut out = HashMap::new();
    let names: Vec<String> = z.file_names().filter_map(|s| s.ok().map(|c| c.to_string())).collect();
    for n in names {
        let mut b = Vec::new();
        z.by_name(&n)?.read_to_end(&mut b)?;
        out.insert(n, b);
    }
    if format_of(&out) > FORMAT {
        note_damage(format!(
            "This project was saved by a newer Kiln (format {}). Some of it may not load; update Kiln before saving over it",
            format_of(&out)
        ));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../tests/unit/project/format_tests.rs"]
mod format_tests;
