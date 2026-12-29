//! The user's projects on this computer, and what they say about them for themselves.

use std::fs::{self, File};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};

use kiln_base::files::save_json;
use kiln_base::text::free_name;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Project;

/// The colours of projects. Each new one gets the next.
pub const COLOURS: [[u8; 3]; 8] =
    [[232, 132, 72], [92, 160, 232], [130, 196, 100], [214, 96, 150], [236, 186, 72], [72, 170, 180], [168, 120, 220], [220, 100, 80]];

/// A project in the list. Teammates do not get any of this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub folder: PathBuf,
    /// Its name when it was last open, to show it also when its disk is not there.
    pub name: String,
    pub pinned: bool,
    pub colour: [u8; 3],
    pub notes: String,
    /// What a newer Kiln wrote and this one does not know, so that saving does not lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// The list of projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Projects {
    pub known: Vec<Known>,
    /// The folder of the project that opens when Kiln starts.
    pub last: Option<PathBuf>,
    /// The folder that the user chose for new projects. See `home`.
    pub home: Option<PathBuf>,
    /// What a newer Kiln wrote and this one does not know, so that saving does not lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// The list as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub projects: Projects,
    /// Where the old list is, when it could not be read and a new one had to begin. The user must be told.
    pub damaged: Option<PathBuf>,
}

impl Projects {
    /// Reads the list from the folder with Kiln's settings.
    pub fn load(settings: &Path) -> Result<Loaded> {
        Projects::change(settings, |_| ())
    }

    /// Changes the list and saves it. It is read again first, and one Kiln at a time does this, so that two open Kilns do
    /// not forget each other's projects.
    pub fn change(settings: &Path, change: impl FnOnce(&mut Projects)) -> Result<Loaded> {
        fs::create_dir_all(settings)?;
        // Free again when it goes out of scope.
        let lock = File::options().write(true).create(true).truncate(false).open(settings.join("projects.lock"))?;
        lock.lock()?;
        let file = settings.join("projects.json");
        let mut damaged = None;
        let old = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|_| {
                damaged = Some(put_aside(&file)?);
                Ok::<_, std::io::Error>(Projects::default())
            })?,
            Err(e) if e.kind() == ErrorKind::NotFound => Projects::default(),
            // It is there, so an empty list must not take its place.
            Err(e) => return Err(e),
        };
        let mut projects = old.clone();
        change(&mut projects);
        if projects != old {
            save_json(&file, &projects)?;
        }
        Ok(Loaded { projects, damaged })
    }

    /// Where new projects go: the folder that the user chose, or `Kiln` in their documents.
    pub fn home(&self) -> Option<PathBuf> {
        self.home.clone().or_else(|| {
            let own = std::env::home_dir()?;
            Some(own.join("Documents")).filter(|documents| documents.is_dir()).or(Some(own)).map(|folder| folder.join("Kiln"))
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
    }

    /// The projects in the order to show them: those that are pinned first, then by name.
    pub fn sorted(&self) -> Vec<&Known> {
        let mut known: Vec<_> = self.known.iter().collect();
        known.sort_by_key(|known| (!known.pinned, known.name.to_lowercase()));
        known
    }
}

/// Gives a damaged list a free name beside it.
fn put_aside(file: &Path) -> Result<PathBuf> {
    let name = free_name(1, |n| format!("projects (damaged {n}).json"), |name| file.with_file_name(name).exists());
    let aside = file.with_file_name(name);
    fs::rename(file, &aside)?;
    Ok(aside)
}
