//! Why something with a game does not work.

use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// A file of the engine that cannot be read, and why. Kiln never writes over it.
    Damaged(PathBuf, String),
    /// Anything else, in words.
    Failed(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Says which file could not be read or saved: the system only says why.
    pub(crate) fn about(file: &Path) -> impl FnOnce(std::io::Error) -> Error {
        move |why| Error::Failed(format!("{}: {why}", file.display()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Damaged(file, why) => write!(f, "{} cannot be read ({why})", file.display()),
            Error::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Failed(e.to_string())
    }
}

impl From<kiln_project::project::Error> for Error {
    fn from(e: kiln_project::project::Error) -> Error {
        Error::Failed(e.to_string())
    }
}
