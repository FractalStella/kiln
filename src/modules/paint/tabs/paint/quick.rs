//! Quick access (card 227): named sets of the things a painter reaches for most, kept app-wide in their own file.
//! One entry model for tools, brushes, colours and actions; the dock (`quick_panel.rs`) draws a set as buttons and a
//! click does what the tool column, a pinned brush, a palette swatch or the action's keys would.
use serde::{Deserialize, Serialize};

/// One button of a set. Tools and actions by action id and brushes by uuid, so renames and new versions keep them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "of")]
pub enum Entry {
    Tool(String),
    Brush(String),
    Colour([u8; 3]),
    Action(String),
}

/// A named set of entries, in the order the painter arranged them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub entries: Vec<Entry>,
}

/// Every set and the one the dock shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quick {
    pub sets: Vec<Set>,
    pub current: usize,
}

impl Quick {
    /// The set the dock shows, if there is any.
    pub fn set(&self) -> Option<&Set> {
        self.sets.get(self.current).or(self.sets.first())
    }

    /// The set the dock shows, made ("Set 1") when there is none yet, so the first add has somewhere to go.
    pub fn set_mut(&mut self) -> &mut Set {
        if self.sets.is_empty() {
            self.new_set();
        }
        self.current = self.current.min(self.sets.len() - 1);
        &mut self.sets[self.current]
    }

    /// Adds `e` at the end of the shown set; false when the set has it already.
    pub fn add(&mut self, e: Entry) -> bool {
        let set = self.set_mut();
        if set.entries.contains(&e) {
            return false;
        }
        set.entries.push(e);
        true
    }

    pub fn remove(&mut self, i: usize) -> Option<Entry> {
        let set = self.set_mut();
        (i < set.entries.len()).then(|| set.entries.remove(i))
    }

    /// Moves entry `from` beside entry `to`: after it or before it.
    pub fn move_entry(&mut self, from: usize, to: usize, after: bool) {
        let set = self.set_mut();
        let n = set.entries.len();
        if from >= n || to >= n || from == to {
            return;
        }
        let e = set.entries.remove(from);
        let to = if from < to { to - 1 } else { to };
        set.entries.insert(if after { to + 1 } else { to }, e);
    }

    /// Starts an empty set with the first free "Set N" name and shows it.
    pub fn new_set(&mut self) {
        let name = (1..).map(|n| format!("Set {n}")).find(|n| !self.sets.iter().any(|s| &s.name == n)).unwrap_or_default();
        self.sets.push(Set { name, entries: Vec::new() });
        self.current = self.sets.len() - 1;
    }

    /// Renames the shown set; a blank name keeps the old one.
    pub fn rename(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() {
            self.set_mut().name = name.to_string();
        }
    }

    /// Takes the shown set out, with its place, so it can be brought back (`restore`).
    pub fn delete_set(&mut self) -> Option<(usize, Set)> {
        if self.sets.is_empty() {
            return None;
        }
        let at = self.current.min(self.sets.len() - 1);
        let set = self.sets.remove(at);
        self.current = at.saturating_sub(1);
        Some((at, set))
    }

    pub fn restore(&mut self, (at, set): (usize, Set)) {
        let at = at.min(self.sets.len());
        self.sets.insert(at, set);
        self.current = at;
    }
}

// Test runs get no data folder, so they never read or change the user's sets.
fn file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("paint_quick_access.json"))
}

/// The saved sets, or none when nothing is saved or the file cannot be read.
pub fn load() -> Quick {
    file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Keeps the sets app-wide.
pub fn save(q: &Quick) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(path) = file() else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(q).context("writing the Quick access sets as JSON")?;
    crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/quick/tests.rs"]
mod tests;
