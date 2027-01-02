//! The user's own brushes, one file for each, for all projects: brushes belong to who paints and not to a project. And the
//! order that they put brushes in.

use std::ffi::OsStr;
use std::fs;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};

use kiln_base::files::has_ext;
use kiln_nodes::fields::Wrong;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::brush::Brush;
use crate::{file, packs};

/// The folder of brushes, in `library/`, and the file with their order, in `settings/`.
const FOLDER: &str = "brushes";
const SHELF: &str = "brushes.json";

/// The user's own brushes.
pub struct Library {
    folder: PathBuf,
    version: Version,
}

/// What is in the library.
#[derive(Default)]
pub struct Listed {
    /// By name.
    pub brushes: Vec<Own>,
    /// The files that cannot be read, which are left out.
    pub unread: Vec<Wrong>,
}

/// A brush of the user's.
pub struct Own {
    /// Its id is the name of its file, so a file that the user copied is a brush of its own.
    pub brush: Brush,
    /// What was wrong in its file. When there is anything, the user must be told, and asked before it is saved.
    pub wrongs: Vec<Wrong>,
}

impl Library {
    /// `version` is that of this Kiln.
    pub fn new(folders: &Folders, version: Version) -> Library {
        Library { folder: folders.library.join(FOLDER), version }
    }

    /// Where the files are. There is no such folder before the first brush is saved.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Every brush in it. One that cannot be read is told and left out.
    pub fn list(&self) -> Result<Listed> {
        let files = match fs::read_dir(&self.folder) {
            Ok(files) => files,
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Listed::default()),
            Err(why) => return Err(why),
        };
        let mut all = Listed::default();
        for path in files.flatten().map(|entry| entry.path()).filter(|path| has_ext(path, &[file::EXTENSION])) {
            let Some(id) = path.file_stem().and_then(OsStr::to_str) else {
                all.unread.push(Wrong { at: path.display().to_string(), says: "its name cannot be read. It is left out".into() });
                continue;
            };
            match file::open_as(&path, Some(id)) {
                Ok((brush, wrongs)) => all.brushes.push(Own { brush, wrongs }),
                Err(why) => all.unread.push(Wrong { at: path.display().to_string(), says: format!("{why}. It is left out") }),
            }
        }
        all.brushes.sort_by_cached_key(|own| (own.brush.name.to_lowercase(), own.brush.id.clone()));
        Ok(all)
    }

    /// Saves a brush, in place of the one with its id.
    pub fn save(&self, brush: &Brush) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        file::save(&self.file(&brush.id), brush, &self.version)
    }

    /// Deletes the brush with this id.
    pub fn remove(&self, id: &str) -> Result<()> {
        fs::remove_file(self.file(id))
    }

    /// The file of a brush.
    fn file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.{}", file::EXTENSION))
    }
}

/// The order that the user put brushes in, and those that are pinned. Every module that lists brushes shows them so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    /// The ids of the brushes that were dragged, and of those shown with them.
    pub order: Vec<String>,
    /// In the order of the column of tools.
    pub pins: Vec<Pin>,
}

/// A brush that is pinned beside the tools.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pin {
    /// The id of the brush.
    pub brush: String,
    /// The keys that pick it, as `kiln_commands` writes them. Empty for none.
    pub keys: String,
}

impl Default for Shelf {
    /// The brushes that are tools are pinned until the user takes them off.
    fn default() -> Shelf {
        let mut shelf = Shelf { order: vec![], pins: vec![] };
        [packs::SMUDGE, packs::BLUR, packs::SPRAY, packs::DITHER, packs::CLONE, packs::HEAL].into_iter().for_each(|id| shelf.pin(id));
        shelf
    }
}

impl Shelf {
    /// Reads the shelf of the user.
    pub fn open(folders: &Folders) -> Result<Loaded<Kept<Shelf>>> {
        Kept::open(folders.settings.join(SHELF))
    }

    /// Whether a brush is pinned.
    pub fn is_pinned(&self, id: &str) -> bool {
        self.pins.iter().any(|pin| pin.brush == id)
    }

    /// Pins a brush after the others. One that is pinned already stays where it is.
    pub fn pin(&mut self, id: &str) {
        if !self.is_pinned(id) {
            self.pins.push(Pin { brush: id.into(), keys: String::new() });
        }
    }

    /// Takes a pin away.
    pub fn unpin(&mut self, id: &str) {
        self.pins.retain(|pin| pin.brush != id);
    }

    /// Gives a pinned brush its keys.
    pub fn set_keys(&mut self, id: &str, keys: &str) {
        if let Some(pin) = self.pins.iter_mut().find(|pin| pin.brush == id) {
            pin.keys = keys.into();
        }
    }

    /// Moves the pin at one place to another.
    pub fn move_pin(&mut self, from: usize, to: usize) {
        if from < self.pins.len() && to < self.pins.len() {
            let pin = self.pins.remove(from);
            self.pins.insert(to, pin);
        }
    }

    /// Puts brushes in the user's order. Those never dragged come after the others, as they were.
    pub fn arrange(&self, brushes: &mut [&Brush]) {
        brushes.sort_by_key(|brush| self.order.iter().position(|id| *id == brush.id).unwrap_or(usize::MAX));
    }

    /// Moves the brush at one place of the list `shown` to another. `all` is every brush as the full list shows it: those of
    /// `shown` only change places with each other, so every other list keeps its order.
    pub fn move_to(&mut self, all: &[String], shown: &[String], from: usize, to: usize) {
        if from >= shown.len() {
            return;
        }
        let mut list = shown.to_vec();
        let moved = list.remove(from);
        list.insert(to.min(list.len()), moved);
        for id in all.iter().chain(shown) {
            if !self.order.contains(id) {
                self.order.push(id.clone());
            }
        }
        let places = self.order.iter_mut().filter(|id| shown.contains(id));
        places.zip(list).for_each(|(place, id)| *place = id);
    }
}
