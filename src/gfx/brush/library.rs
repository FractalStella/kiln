//! The brush library: one `.kbrush` file per brush, shared by the Brushes module and Paint. Always Kiln-wide, in
//! the data folder, never per project (the owner, 2026-12-11): brushes are the painter's tools, not a project's.

use super::kiln::OldSaved;
use super::model::Brush;
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Goes up each time a module saves or removes a brush, so the other module lists the library again.
static REV: AtomicU64 = AtomicU64::new(0);
/// The same for the shelf.
static SHELF_REV: AtomicU64 = AtomicU64::new(0);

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

/// Saves the brush as `<uuid>.kbrush` (letters, digits, `-` and `_` only), replacing an older save of the same brush.
pub fn save(b: &Brush) -> anyhow::Result<PathBuf> {
    let d = dir().context("no folder for the brush library")?;
    save_in(&d, b)
}

fn save_in(d: &Path, b: &Brush) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(d).with_context(|| format!("making {}", d.display()))?;
    // The id comes from the file, so it may hold anything: never a folder.
    let id: String = b.uuid.chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect();
    let p = d.join(format!("{id}.kbrush"));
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

/// The painter's favourites and the order they dragged brushes into, by uuid. Kiln-wide like the brushes, in
/// `shelf.json` next to them, so every module that lists brushes shows the same favourites in the same order.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub favourites: Vec<String>,
    pub order: Vec<String>,
    /// Brushes pinned to Paint's tool column, in column order, each with the keys that pick it.
    pub pins: Vec<Pin>,
    /// Paint has pinned the brushes that were tools (Smudge, Blur, Spray, Dither, Clone stamp, Healing brush), once:
    /// unpinning one later keeps it off.
    pub tool_pins: bool,
    /// `SHELF_REV` when this was read.
    #[serde(skip)]
    seen: u64,
}

/// A brush pinned to the tool column: its uuid, and the keys that pick it as `ui::keymap::to_text` writes them
/// ("Shift+B"), empty for none.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pin {
    pub uuid: String,
    pub keys: String,
}

const SHELF_FILE: &str = "shelf.json";

impl Shelf {
    pub fn load() -> Shelf {
        let mut shelf = dir().and_then(|d| Shelf::read_in(&d).ok()).flatten().unwrap_or_default();
        shelf.seen = SHELF_REV.load(Ordering::Relaxed);
        shelf
    }

    /// None when there is no shelf yet. One that is there but cannot be read is an error, so that nothing is saved over it.
    fn read_in(library: &Path) -> anyhow::Result<Option<Shelf>> {
        let file = library.join(SHELF_FILE);
        let text = crate::util::files::read_or_empty(&file).with_context(|| format!("reading {}", file.display()))?;
        if text.is_empty() {
            return Ok(None);
        }
        let shelf =
            serde_json::from_str(&text).with_context(|| format!("{} is damaged. Repair or remove it, then try again", file.display()))?;
        Ok(Some(shelf))
    }

    /// Reads the shelf again when another module changed it. Call it in every frame that shows it.
    pub fn refresh(&mut self) {
        if self.seen != SHELF_REV.load(Ordering::Relaxed) {
            *self = Shelf::load();
        }
    }

    /// Makes a change and saves it. The file is read again first: another module or window may have changed the rest.
    pub fn change(&mut self, change: impl FnOnce(&mut Shelf)) -> anyhow::Result<()> {
        self.change_in(&dir().context("no folder for the brush library")?, change)
    }

    fn change_in(&mut self, library: &Path, change: impl FnOnce(&mut Shelf)) -> anyhow::Result<()> {
        if let Some(now) = Shelf::read_in(library)? {
            *self = now;
        }
        change(self);
        self.seen = SHELF_REV.fetch_add(1, Ordering::Relaxed) + 1;
        let file = library.join(SHELF_FILE);
        crate::util::files::save_json(&file, self).with_context(|| format!("saving {}", file.display()))
    }

    pub fn is_pinned(&self, uuid: &str) -> bool {
        self.pins.iter().any(|p| p.uuid == uuid)
    }

    /// Pins the brush at the end of the column; one already pinned stays where it is.
    pub fn pin(&mut self, uuid: &str) {
        if !self.is_pinned(uuid) {
            self.pins.push(Pin { uuid: uuid.to_string(), keys: String::new() });
        }
    }

    pub fn unpin(&mut self, uuid: &str) {
        self.pins.retain(|p| p.uuid != uuid);
    }

    /// Gives the pinned brush these keys (empty for none). Nothing happens for a brush that is not pinned.
    pub fn set_pin_keys(&mut self, uuid: &str, keys: &str) {
        if let Some(p) = self.pins.iter_mut().find(|p| p.uuid == uuid) {
            p.keys = keys.to_string();
        }
    }

    /// Moves the pin at `from` to place `to`.
    pub fn move_pin(&mut self, from: usize, to: usize) {
        if from < self.pins.len() && to < self.pins.len() {
            let p = self.pins.remove(from);
            self.pins.insert(to, p);
        }
    }

    pub fn is_favourite(&self, uuid: &str) -> bool {
        self.favourites.iter().any(|f| f == uuid)
    }

    pub fn toggle_favourite(&mut self, uuid: &str) {
        if self.is_favourite(uuid) {
            self.favourites.retain(|f| f != uuid);
        } else {
            self.favourites.push(uuid.to_string());
        }
    }

    /// `brushes` in the dragged order; brushes never dragged keep their place after the dragged ones.
    pub fn arrange<'a>(&self, mut brushes: Vec<&'a Brush>) -> Vec<&'a Brush> {
        let at = |b: &Brush| self.order.iter().position(|u| *u == b.uuid).unwrap_or(usize::MAX);
        brushes.sort_by_key(|b| at(b));
        brushes
    }

    /// Moves the brush at `from` in the list `shown` (uuids, as on screen) to `to`. `all` is every brush as the full
    /// list shows it: the brushes of `shown` only trade places among themselves, so every other list (All, the other
    /// categories) keeps its order.
    pub fn move_to(&mut self, all: &[String], shown: &[String], from: usize, to: usize) {
        if from >= shown.len() {
            return;
        }
        let mut list = shown.to_vec();
        let moved = list.remove(from);
        list.insert(to.min(list.len()), moved);
        for u in all.iter().chain(shown) {
            if !self.order.contains(u) {
                self.order.push(u.clone());
            }
        }
        let mut next = list.into_iter();
        for u in self.order.iter_mut() {
            if shown.contains(u)
                && let Some(n) = next.next()
            {
                *u = n;
            }
        }
    }
}

/// Whether every word of `query` is in the brush's name, pack, group or note, any case.
pub fn matches(b: &Brush, query: &str) -> bool {
    let hay = format!("{} {} {} {}", b.name, super::packs::name_of(&b.pack), b.group, b.note).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/library/tests.rs"]
mod tests;
