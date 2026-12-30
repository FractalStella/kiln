//! Which modules are pinned on Home and which are hidden. It is in `settings/home.json`.
use kiln_window::Kind;
use serde::{Deserialize, Serialize};

/// How many modules can be pinned. Ctrl+1 to Ctrl+6 open them.
pub const PINS: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arranged {
    /// The ids of the pinned modules, in their order. Those that this Kiln does not have (a beta has more) stay in it. None until the user pins or unpins one.
    pub pins: Option<Vec<String>>,
    /// The ids of the hidden ones.
    pub hidden: Vec<String>,
}

impl Arranged {
    /// Whether the user hid this one.
    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|one| one == id)
    }

    /// The pinned ones of `kinds`. Until the user chose some they are the first ones, when Kiln has more than fit in that row.
    pub fn pinned(&self, kinds: &[&'static Kind]) -> Vec<&'static Kind> {
        let there = || kinds.iter().copied().filter(|kind| !self.is_hidden(kind.id));
        match &self.pins {
            Some(pins) => pins.iter().filter_map(|id| there().find(|kind| kind.id == id)).take(PINS).collect(),
            None if kinds.len() > PINS => there().take(PINS).collect(),
            None => vec![],
        }
    }

    /// Pins a module at a place, or moves it there. When all places are taken, it takes the place of the one that is there.
    pub fn pin(&mut self, id: &str, at: usize, kinds: &[&'static Kind]) {
        let mut shown: Vec<&str> = self.pinned(kinds).iter().map(|kind| kind.id).collect();
        let is_full = shown.len() == PINS && !shown.contains(&id);
        shown.retain(|one| *one != id);
        let mut pins = self.chosen(kinds);
        pins.retain(|one| one != id);
        // The places that the user sees are not those in the list, which can have modules of another Kiln.
        let there = shown.get(if is_full { at.min(PINS - 1) } else { at });
        let place = there.and_then(|there| pins.iter().position(|one| one == there)).unwrap_or(pins.len());
        if is_full {
            pins.remove(place);
        }
        pins.insert(place, id.into());
        self.pins = Some(pins);
    }

    /// Whether Home has the row of pinned modules: some are pinned, or there are enough to choose from.
    pub fn has_row(&self, kinds: &[&'static Kind]) -> bool {
        !self.pinned(kinds).is_empty() || kinds.iter().filter(|kind| !self.is_hidden(kind.id)).count() > PINS
    }

    /// The whole list of pins, to change it.
    fn chosen(&self, kinds: &[&'static Kind]) -> Vec<String> {
        self.pins.clone().unwrap_or_else(|| self.pinned(kinds).iter().map(|kind| kind.id.to_owned()).collect())
    }

    /// Takes a module out of the pinned ones.
    pub fn unpin(&mut self, id: &str, kinds: &[&'static Kind]) {
        self.pins = Some(self.chosen(kinds).into_iter().filter(|one| one != id).collect());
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
