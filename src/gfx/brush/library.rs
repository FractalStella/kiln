//! The brush library: one `.kbrush` file per brush, shared by the Brushes module and Paint. Always Kiln-wide, in
//! the data folder, never per project (the owner, 2026-12-11): brushes are the painter's tools, not a project's.

use super::kiln::OldSaved;
use super::model::Brush;
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Goes up each time a module saves or removes a brush, so the other module lists the library again.
static REV: AtomicU64 = AtomicU64::new(0);

pub fn revision() -> u64 {
    REV.load(Ordering::Relaxed)
}

/// Test runs get no data folder, so they never read or change the user's brushes.
fn kiln_wide() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("brushes"))
}

pub fn dir() -> Option<PathBuf> {
    kiln_wide()
}

/// Every brush in the library, by name.
pub fn list() -> Vec<(PathBuf, Brush)> {
    import_old();
    let mut v = vec![];
    if let Some(rd) = dir().and_then(|d| std::fs::read_dir(d).ok()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "kbrush")
                && let Some(b) = std::fs::read(&p).ok().and_then(|b| Brush::from_zip(&b))
            {
                v.push((p, b));
            }
        }
    }
    v.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
    v
}

/// Saves the brush as `<uuid>.kbrush`, replacing an older save of the same brush.
pub fn save(b: &Brush) -> anyhow::Result<PathBuf> {
    let d = dir().context("no folder for the brush library")?;
    save_in(&d, b)
}

fn save_in(d: &Path, b: &Brush) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(d).with_context(|| format!("making {}", d.display()))?;
    let p = d.join(format!("{}.kbrush", b.uuid));
    crate::util::files::save_file(&p, b.to_zip()).with_context(|| format!("saving {}", p.display()))?;
    REV.fetch_add(1, Ordering::Relaxed);
    Ok(p)
}

pub fn remove(p: &Path) -> anyhow::Result<()> {
    std::fs::remove_file(p).with_context(|| format!("removing {}", p.display()))?;
    REV.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// Once: Paint's brushes from before the shared library (`paint_brushes.json`) become `.kbrush` files in the
/// Kiln-wide library. The old file is renamed to `paint_brushes.json.imported` first, so a failed save can never
/// make it run again (the renamed file is the backup). Imported brushes get a fixed id from their name.
fn import_old() {
    let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
    let (old, kept) = (data.join("paint_brushes.json"), data.join("paint_brushes.json.imported"));
    let Some(wide) = kiln_wide() else { return };
    let Ok(bytes) = std::fs::read(&old) else { return };
    if std::fs::rename(&old, &kept).is_err() {
        return;
    }
    let list: Vec<OldSaved> = serde_json::from_slice(&bytes).unwrap_or_default();
    for (k, m) in list.iter().enumerate() {
        let mut b = m.brush.brush(&m.name);
        b.uuid = format!("paint-{k}-{}", b.file_stem().to_lowercase().replace(' ', "-"));
        let _ = save_in(&wide, &b);
    }
}

/// A brush another module asked the Brushes module to open (Paint's "Edit in Brushes"), waiting for it.
static TO_EDIT: std::sync::Mutex<Option<Brush>> = std::sync::Mutex::new(None);

pub fn send_to_editor(b: &Brush) {
    if let Ok(mut t) = TO_EDIT.lock() {
        *t = Some(b.clone());
    }
}
pub fn take_for_editor() -> Option<Brush> {
    TO_EDIT.lock().ok().and_then(|mut t| t.take())
}
