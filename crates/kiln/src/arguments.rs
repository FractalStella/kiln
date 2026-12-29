//! What Kiln is started with.
use std::ffi::OsString;
use std::path::PathBuf;

/// What it says when the folder is missing.
const NO_FOLDER: &str = "Write the folder after --folder, with a space between them: --folder FOLDER";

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
    /// have been started with it. Fails when the folder is missing: the user's own ones would be used instead.
    pub fn read(arguments: impl IntoIterator<Item = OsString>) -> Result<Arguments, &'static str> {
        let mut read = Arguments::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--module") => read.module = arguments.next().map(|id| id.to_string_lossy().into_owned()),
                Some("--folder") => read.folder = Some(arguments.next().ok_or(NO_FOLDER)?.into()),
                Some(other) if other.starts_with("--folder=") => return Err(NO_FOLDER),
                Some(other) if other.starts_with("--") => {}
                _ => read.files.push(argument.into()),
            }
        }
        Ok(read)
    }
}
