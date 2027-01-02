//! A project: a folder with a `project.kproject` in it, which goes to teammates with the rest. It holds at most one game.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use kiln_base::files::{edit_text, save_json};
use kiln_base::text::{file_name, with_lines};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The file that makes a folder a project.
pub const FILE: &str = "project.kproject";
/// The folder of a new project whose name has no letter that a folder can have.
pub const NEW: &str = "Project";
/// What the file says it is, for programs that look inside.
const KIND: &str = "kiln/project";
/// What Kiln installs or makes in the folder of the game. Kiln makes it again on each computer.
const NOT_IN_GIT: [&str; 5] = [".godot/", "builds/", "kiln_samples/", "addons/kiln_*/", "kiln/web/"];
/// The line above these in `.gitignore`.
const WHY: &str = "# Installed or made by Kiln, which does it again on each computer";

/// A project that is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub folder: PathBuf,
    pub about: About,
}

/// What `project.kproject` holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    /// What the file is.
    kiln: String,
    /// Tells the project apart from every other, also when it is renamed or moved.
    pub id: String,
    pub name: String,
    /// The newest Kiln that saved something in it.
    pub kiln_version: Option<Version>,
    /// What Kiln makes for the game goes into git. Without it, Kiln makes it again on each computer.
    pub game_files_in_git: bool,
    /// Where each kind of file goes, for the kinds that do not use the usual folder.
    pub folders: BTreeMap<String, String>,
    /// The kinds of file that the user added: their name and folder.
    pub own_kinds: Vec<(String, String)>,
    /// What a newer Kiln wrote and this one does not know, so that saving does not lose it.
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Default for About {
    fn default() -> About {
        About {
            kiln: KIND.into(),
            id: String::new(),
            name: String::new(),
            kiln_version: None,
            game_files_in_git: false,
            folders: BTreeMap::new(),
            own_kinds: vec![],
            other: Map::new(),
        }
    }
}

/// Why a project does not open or save.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The folder is there, and is not a project yet.
    NotAProject,
    /// The folder is a project already, so none is made in it.
    AlreadyAProject,
    /// The file cannot be read, for this reason. Kiln never writes over it: it can hold the marks of a merge.
    Damaged(PathBuf, String),
    /// Anything else, in words.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NotAProject => write!(f, "This folder is not a Kiln project"),
            Error::AlreadyAProject => write!(f, "This folder is already a Kiln project"),
            Error::Damaged(file, why) => write!(f, "{} cannot be read ({why}). Repair it, then open the project again", file.display()),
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

pub type Result<T> = std::result::Result<T, Error>;

impl Project {
    /// Opens the project in this folder.
    pub fn open(folder: &Path) -> Result<Project> {
        Ok(Project { folder: folder.into(), about: read(folder)? })
    }

    /// Makes a project of a folder, which can already hold work. Makes the folder when there is none.
    pub fn create(folder: &Path, name: &str) -> Result<Project> {
        if folder.join(FILE).exists() {
            return Err(Error::AlreadyAProject);
        }
        let mut id = [0; 16];
        getrandom::fill(&mut id).map_err(|e| Error::Failed(format!("The system gives no random numbers ({e})")))?;
        let about = About { id: format!("{:032x}", u128::from_be_bytes(id)), name: name.trim().into(), ..About::default() };
        save_json(folder.join(FILE), &about)?;
        Ok(Project { folder: folder.into(), about })
    }

    /// What stands in for the project of a file that is in none: `folder` is one of Kiln's own, where the notes and safety
    /// copies go. It gets no `project.kproject`, so [`open`](Self::open) never takes it for a project of the user.
    pub fn stand_in(folder: PathBuf, name: &str) -> Project {
        Project { folder, about: About { name: name.into(), ..About::default() } }
    }

    /// Makes a new project in a folder of its own, named after it.
    pub fn create_in(parent: &Path, name: &str) -> Result<Project> {
        let folder = parent.join(file_name(name, NEW));
        if fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_some()) && !folder.join(FILE).exists() {
            let there = folder.display();
            return Err(Error::Failed(format!("{there} already holds files. Open that folder as a project, or choose another name")));
        }
        Project::create(&folder, name)
    }

    /// The folder of the project that a file or folder is in. Also for the project's folder or its `project.kproject`.
    pub fn folder_of(path: &Path) -> Option<&Path> {
        path.ancestors().find(|folder| folder.join(FILE).is_file())
    }

    /// Changes what `project.kproject` holds, and saves it when it differs. It is read again first, because a pull or
    /// another Kiln can have changed it, and one Kiln at a time does this.
    pub fn change(&mut self, change: impl FnOnce(&mut About)) -> Result<()> {
        let lock = File::options().write(true).create(true).truncate(false).open(self.state("project")?.join("project.lock"))?;
        lock.lock()?;
        let now = read(&self.folder)?;
        let mut new = now.clone();
        change(&mut new);
        if new != now {
            save_json(self.folder.join(FILE), &new)?;
        }
        self.about = new;
        Ok(())
    }

    /// Notes that this Kiln saved something in the project. An older Kiln than the noted one changes nothing, so that two
    /// teammates with different versions do not write over each other.
    pub fn saved_with(&mut self, kiln: &Version) -> Result<()> {
        if self.about.kiln_version.as_ref().is_some_and(|newest| newest >= kiln) {
            return Ok(());
        }
        self.change(|about| {
            if about.kiln_version.as_ref().is_none_or(|newest| newest < kiln) {
                about.kiln_version = Some(kiln.clone());
            }
        })
    }

    /// Adds the rules that `.gitattributes` lacks: how git merges some files.
    pub fn tell_git(&self, rules: &[&str]) -> Result<()> {
        edit_text(self.folder.join(".gitattributes"), |old| with_lines(old, rules))?;
        Ok(())
    }

    /// Keeps out of git what Kiln installs or makes in the project: adds the lines that `.gitignore` lacks, and tells
    /// whether it did. `game` is the folder of its game, if there is one. Call it when the project is in git.
    pub fn keep_out_of_git(&self, game: Option<&Path>) -> Result<bool> {
        // Each line begins with the whole path, or it would also hide a folder of the user with the same name.
        let mut lines = vec!["/.kiln/".to_string()];
        if let Some(inside) = game.and_then(|game| game.strip_prefix(&self.folder).ok()) {
            let parts = inside.components().map(|part| part.as_os_str().to_string_lossy());
            // These mean something in `.gitignore`.
            let parts = parts.map(|part| part.replace(['\\', '*', '?', '['], "?") + "/");
            let game: String = parts.collect();
            lines.extend(NOT_IN_GIT.map(|line| format!("/{game}{line}")));
        }
        let add = |old: &str| {
            let is_missing = |line: &&String| !old.lines().any(|there| there.trim() == *line);
            let missing: Vec<_> = lines.iter().filter(is_missing).map(String::as_str).collect();
            if missing.is_empty() {
                return old.into();
            }
            let gap = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
            format!("{old}{gap}{WHY}\n{}\n", missing.join("\n"))
        };
        Ok(edit_text(self.folder.join(".gitignore"), add)?)
    }
}

/// Reads the `project.kproject` of a folder.
fn read(folder: &Path) -> Result<About> {
    let file = folder.join(FILE);
    let bytes = fs::read(&file).map_err(|e| match e.kind() {
        ErrorKind::NotFound if folder.is_dir() => Error::NotAProject,
        ErrorKind::NotFound => Error::Failed(format!("{} is not there", folder.display())),
        _ => Error::Damaged(file.clone(), e.to_string()),
    })?;
    serde_json::from_slice(&bytes).map_err(|e| Error::Damaged(file, e.to_string()))
}
