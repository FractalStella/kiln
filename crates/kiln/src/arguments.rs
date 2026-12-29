//! What Kiln is started with.
use std::ffi::OsString;
use std::path::PathBuf;

/// `kiln [--module ID] [--folder FOLDER] [FILE...]`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arguments {
    /// The files to open, as when the user opens one with Kiln.
    pub files: Vec<PathBuf>,
    /// The id of a module to show.
    pub module: Option<String>,
    /// Keeps everything in this folder instead of the user's own ones: to try something without touching those.
    pub folder: Option<PathBuf>,
}

impl Arguments {
    /// Reads them, without the name of the program. What begins with `--` and is not known is left out: a newer Kiln can
    /// have been started with it.
    pub fn read(arguments: impl IntoIterator<Item = OsString>) -> Arguments {
        let mut read = Arguments::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--module") => read.module = arguments.next().map(|id| id.to_string_lossy().into_owned()),
                Some("--folder") => read.folder = arguments.next().map(PathBuf::from),
                Some(other) if other.starts_with("--") => {}
                _ => read.files.push(argument.into()),
            }
        }
        read
    }
}
