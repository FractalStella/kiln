//! The panels of a module in every window, and where the user put them: kept for the user, and the same in all projects.
use crate::messages::Level;
use crate::module::Requests;
use crate::project::folders_of;
use egui::{Ui, ViewportId};
use kiln_panels::{Content, Layout, Panels, Workspaces};
use kiln_settings::kept::{Kept, Loaded};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// The folder in `settings/` with a file for each module.
const FOLDER: &str = "panels";
/// What messages call it.
const WHAT: &str = "Where you put the panels";

/// What is in the file. None for what the user never changed, so that a newer Kiln can begin otherwise.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    layout: Option<Layout>,
    workspaces: Option<Workspaces>,
}

/// The panels of a module. The module keeps this while it runs.
pub struct Arranged {
    module: &'static str,
    /// Makes them as the module starts with them.
    make: fn() -> Panels,
    each: HashMap<ViewportId, Panels>,
    saved: Option<Kept<Saved>>,
    was_read: bool,
    /// Why the last change could not be saved.
    unsaved: Option<String>,
}

impl Arranged {
    /// Those of a module, by its id. `make` gives them as they are before the user moves anything.
    pub fn new(module: &'static str, make: fn() -> Panels) -> Arranged {
        Arranged { module, make, each: HashMap::new(), saved: None, was_read: false, unsaved: None }
    }

    /// The panels in the window that is drawn now. A new window begins with what was saved last.
    pub fn here(&mut self, ui: &Ui, kiln: &mut Requests) -> &mut Panels {
        self.read(ui, kiln);
        if let Some(why) = self.unsaved.take() {
            kiln.say_more(Level::Error, format!("{WHAT} could not be saved"), why);
        }
        let (make, saved) = (self.make, &self.saved);
        match self.each.entry(ui.ctx().viewport_id()) {
            Entry::Occupied(panels) => panels.into_mut(),
            Entry::Vacant(place) => {
                let mut panels = make();
                if let Some(saved) = saved.as_ref().map(Kept::get) {
                    panels.open(saved.layout.clone(), saved.workspaces.clone());
                }
                place.insert(panels)
            }
        }
    }

    /// Draws them round the work, and saves what the user changed. Call [`Arranged::here`] before.
    pub fn show(&mut self, ui: &mut Ui, content: &mut dyn Content) {
        let Some(panels) = self.each.get_mut(&ui.ctx().viewport_id()) else { return };
        panels.show(ui, content);
        let (layout, workspaces) = (panels.changed().cloned(), panels.workspaces_changed().cloned());
        if layout.is_none() && workspaces.is_none() {
            return;
        }
        if let Some(workspaces) = &workspaces {
            // Each window saves all of them, so none may have an old list.
            self.each.values_mut().for_each(|panels| panels.know(&workspaces.saved));
        }
        let change = |saved: &mut Saved| {
            saved.layout = layout.or(saved.layout.take());
            saved.workspaces = workspaces.or(saved.workspaces.take());
        };
        self.unsaved = self.saved.as_ref().and_then(|saved| saved.change(change).err()).map(|why| why.to_string());
    }

    fn read(&mut self, ui: &Ui, kiln: &mut Requests) {
        if std::mem::replace(&mut self.was_read, true) {
            return;
        }
        let Some(folders) = folders_of(ui.ctx()) else { return };
        match Kept::open(folders.settings.join(FOLDER).join(format!("{}.json", self.module))) {
            Ok(Loaded { value, damaged }) => {
                self.saved = Some(value);
                if let Some(old) = damaged {
                    let words = format!("{WHAT} could not be read, so they begin as new. The old file is kept");
                    kiln.say_more(Level::Warning, words, old.display().to_string());
                }
            }
            Err(why) => kiln.say_more(Level::Error, format!("{WHAT} could not be read"), why.to_string()),
        }
    }
}
