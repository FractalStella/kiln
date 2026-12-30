//! Which modules are pinned on Home and which are hidden. It is in `settings/home.json`.
use kiln_window::Kind;
use serde::{Deserialize, Serialize};

/// How many modules can be pinned. Ctrl+1 to Ctrl+6 open them.
pub const PINS: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arranged {
    /// The ids of the pinned modules, in their order. None until the user pins or unpins one.
    pub pins: Option<Vec<String>>,
    /// The ids of the hidden ones.
    pub hidden: Vec<String>,
}

impl Arranged {
    /// Whether the user hid this one.
    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|one| one == id)
    }

    /// The pinned ones of `kinds`. Until the user chose some they are the first ones, when there are more than fit in that row.
    pub fn pinned(&self, kinds: &[&'static Kind]) -> Vec<&'static Kind> {
        let there = || kinds.iter().copied().filter(|kind| !self.is_hidden(kind.id));
        match &self.pins {
            Some(pins) => pins.iter().filter_map(|id| there().find(|kind| kind.id == id)).take(PINS).collect(),
            None if there().count() > PINS => there().take(PINS).collect(),
            None => vec![],
        }
    }

    /// Pins a module at a place, or moves it there. When all places are taken, it takes the place of the one that is there.
    pub fn pin(&mut self, id: &str, at: usize, kinds: &[&'static Kind]) {
        let mut pins: Vec<String> = self.pinned(kinds).iter().map(|kind| kind.id.to_owned()).collect();
        let had = pins.iter().position(|one| one == id).map(|at| pins.remove(at));
        if had.is_none() && pins.len() == PINS {
            pins.remove(at.min(PINS - 1));
        }
        pins.insert(at.min(pins.len()), id.into());
        self.pins = Some(pins);
    }

    /// Takes a module out of the pinned ones.
    pub fn unpin(&mut self, id: &str, kinds: &[&'static Kind]) {
        self.pins = Some(self.pinned(kinds).iter().map(|kind| kind.id.to_owned()).filter(|one| one != id).collect());
    }

    /// Takes a module off Home. It is still in the search.
    pub fn hide(&mut self, id: &str, kinds: &[&'static Kind]) {
        if self.pinned(kinds).iter().any(|kind| kind.id == id) {
            self.unpin(id, kinds);
        }
        if !self.is_hidden(id) {
            self.hidden.push(id.into());
        }
    }

    /// Puts it back.
    pub fn show(&mut self, id: &str) {
        self.hidden.retain(|one| one != id);
    }
}
