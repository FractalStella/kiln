//! The documents that were open, so that Kiln starts where the user left.

use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};

use kiln_base::files::save_json;
use serde::{Deserialize, Serialize};

use crate::project::Project;

/// The modules that were open, and their documents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Each open module, by its id, with its document if it was saved once.
    pub open: Vec<(String, Option<PathBuf>)>,
    /// Which of `open` is in front. None for Home.
    pub active: Option<usize>,
    /// Which of `open` have a window of their own.
    pub away: Vec<usize>,
}

impl Session {
    /// Reads a session. Nothing was open when it is not there or cannot be read. `folder` is where its documents are.
    pub fn read(file: &Path, folder: &Path) -> Session {
        let read = fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let mut session: Session = read.unwrap_or_default();
        for document in session.open.iter_mut().filter_map(|(_, document)| document.as_mut()) {
            // A full path stays as it is.
            *document = folder.join(&*document);
        }
        session
    }

    /// Saves a session. Documents in `folder` are written without it, so that they are found again after it moves.
    pub fn save(&self, file: &Path, folder: &Path) -> Result<()> {
        let mut session = self.clone();
        for document in session.open.iter_mut().filter_map(|(_, document)| document.as_mut()) {
            if let Ok(inside) = document.strip_prefix(folder) {
                *document = inside.into();
            }
        }
        save_json(file, &session)
    }
}

impl Project {
    /// What was open in this project.
    pub fn session(&self) -> Result<Session> {
        Ok(Session::read(&self.session_file()?, &self.folder))
    }

    /// Keeps what is open in this project.
    pub fn save_session(&self, session: &Session) -> Result<()> {
        session.save(&self.session_file()?, &self.folder)
    }

    fn session_file(&self) -> Result<PathBuf> {
        Ok(self.state("project")?.join("session.json"))
    }
}
