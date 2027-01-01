//! The user's projects on this computer, and what they say about them for themselves.

use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};

use kiln_settings::kept::{self, Loaded};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Project;

/// The list, in the folder for what Kiln remembers.
const FILE: &str = "projects.json";
/// The colours of projects. Each new one gets the next.
pub const COLOURS: [[u8; 3]; 8] =
    [[232, 132, 72], [92, 160, 232], [130, 196, 100], [214, 96, 150], [236, 186, 72], [72, 170, 180], [168, 120, 220], [220, 100, 80]];

/// A project in the list. Teammates do not get any of this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub folder: PathBuf,
    /// Its name when it was last open, to show it also when its disk is not there.
    pub name: String,
    pub pinned: bool,
    pub colour: [u8; 3],
    pub notes: String,
    /// Saving a drawing or another document also updates the game.
    pub update_game_on_save: bool,
    /// What a newer Kiln wrote and this one does not know, so that saving does not lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Default for Known {
    fn default() -> Known {
        Known {
            folder: PathBuf::new(),
            name: String::new(),
            pinned: false,
            colour: [0; 3],
            notes: String::new(),
            update_game_on_save: true,
            other: Map::new(),
        }
    }
}

/// The list of projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Projects {
    pub known: Vec<Known>,
    /// The folder of the project that opens when Kiln starts.
    pub last: Option<PathBuf>,
    /// The folder of the project that was open last, also when the user closed it since.
    pub latest: Option<PathBuf>,
    /// The folder that the user chose for new projects. See `home`.
    pub home: Option<PathBuf>,
}

impl Projects {
    /// Reads the list. `state` is the folder for what Kiln remembers on this computer.
    pub fn load(state: &Path) -> Result<Loaded<Projects>> {
        kept::load(&state.join(FILE))
    }

    /// Changes the list and saves it.
    pub fn change(state: &Path, change: impl FnOnce(&mut Projects)) -> Result<Loaded<Projects>> {
        kept::change(&state.join(FILE), change)
    }

    /// Where new projects go: the folder that the user chose, or `Kiln` in their documents.
    pub fn home(&self) -> Option<PathBuf> {
        self.home.clone().or_else(|| {
            dirs::document_dir().filter(|documents| documents.is_dir()).or_else(dirs::home_dir).map(|folder| folder.join("Kiln"))
        })
    }

    /// Adds a project that was opened, or brings its name up to date.
    pub fn add(&mut self, project: &Project) {
        let colour = COLOURS[self.known.len() % COLOURS.len()];
        match self.find(&project.folder) {
            Some(known) => known.name = project.about.name.clone(),
            None => self.known.push(Known { folder: project.folder.clone(), name: project.about.name.clone(), colour, ..Known::default() }),
        }
    }

    /// Finds the project in a folder, also when the path is written another way (a link, `..`).
    pub fn find(&mut self, folder: &Path) -> Option<&mut Known> {
        let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.into());
        let wanted = real(folder);
        self.known.iter_mut().find(|known| known.folder == folder || real(&known.folder) == wanted)
    }

    /// Takes a project off the list. Its folder is not touched.
    pub fn forget(&mut self, folder: &Path) {
        self.known.retain(|known| known.folder != folder);
        self.last.take_if(|last| last == folder);
        self.latest.take_if(|latest| latest == folder);
    }

    /// The projects in the order to show them: those that are pinned first, then by name.
    pub fn sorted(&self) -> Vec<&Known> {
        let mut known: Vec<_> = self.known.iter().collect();
        known.sort_by_key(|known| (!known.pinned, known.name.to_lowercase()));
        known
    }
}
