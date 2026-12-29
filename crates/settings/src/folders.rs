//! Where Kiln keeps things on this computer.
//!
//! ```text
//! settings/   what the user chose, one file for each module
//! library/    what they made or brought in, for all projects: brushes, parts, wallpapers
//! state/      what Kiln remembers on this computer: the window, the projects, who the user is
//! tools/      the programs that Kiln downloads
//! cache/      safe to delete, Kiln makes it again
//! ```
//!
//! Exports have the first two and nothing of the others, so what is private or only true on this computer goes in `state/`.

use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};

use kiln_base::files::copy_folder;

/// The folders. They are made when something is saved in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Folders {
    pub settings: PathBuf,
    pub library: PathBuf,
    pub state: PathBuf,
    pub tools: PathBuf,
    pub cache: PathBuf,
}

impl Folders {
    /// Those of the user. A beta has its own. None when the system does not say where such folders are.
    pub fn of_user(is_beta: bool) -> Option<Folders> {
        let name = match (cfg!(windows), is_beta) {
            (true, false) => "Kiln",
            (true, true) => "Kiln Beta",
            (false, false) => "kiln",
            (false, true) => "kiln-beta",
        };
        // Company networks copy the first one to each computer that the user signs in to, so big things are in the second.
        Some(Folders::at(&dirs::config_dir()?.join(name), &dirs::data_local_dir()?.join(name)))
    }

    /// All of them in one folder, for tests: they must never touch those of the user.
    pub fn inside(folder: &Path) -> Folders {
        Folders::at(folder, folder)
    }

    fn at(taken_along: &Path, only_here: &Path) -> Folders {
        Folders {
            settings: taken_along.join("settings"),
            library: taken_along.join("library"),
            state: only_here.join("state"),
            tools: only_here.join("tools"),
            cache: only_here.join("cache"),
        }
    }

    /// Begins with a copy of the settings of another Kiln, and of what it remembers. For the first start of a beta: later
    /// this does nothing.
    pub fn begin_like(&self, other: &Folders) -> Result<()> {
        if self.settings.exists() || !other.settings.is_dir() {
            return Ok(());
        }
        // The settings come last: once they are there, all is there.
        for (from, to) in [(&other.state, &self.state), (&other.settings, &self.settings)] {
            if from.is_dir() && !to.exists() {
                // Under another name until it is whole.
                let part = to.with_extension("part");
                if part.exists() {
                    fs::remove_dir_all(&part)?;
                }
                copy_folder(from, &part, |_| false)?;
                fs::rename(part, to)?;
            }
        }
        Ok(())
    }
}
