//! What the disk says: the files of the open project, and the projects of this computer.
use kiln_base::files::{is_not_source, look_through};
use kiln_project::list::{Known, Projects};
use kiln_project::project::Project;
use kiln_window::Kind;
use semver::Version;
use std::collections::BTreeMap;
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// More files and folders than this are not looked at: a folder that is no project of a game can be endless.
pub const MOST: usize = 50_000;
/// How many folders deep it looks.
const DEEP: usize = 12;
/// The folder with what others made for the engine.
const ADDONS: &str = "addons";

/// The files that the modules made in a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Files {
    /// How many there are of each kind of module, by its id.
    pub counts: BTreeMap<&'static str, usize>,
    /// Those that were changed last, and when, the newest first.
    pub newest: Vec<(PathBuf, SystemTime)>,
    /// There is more than [`MOST`], so not everything was looked at.
    pub is_cut: bool,
}

impl Files {
    /// Keeps the newest ones, in their order.
    fn cut(&mut self, newest: usize) {
        self.newest.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        self.newest.truncate(newest);
    }
}

/// Looks for the files of `kinds` in a project. `opened`: files that were open last; those of the project are among the newest
/// too, also a picture or a script, which no module made. `newest`: how many of the last ones to give.
pub fn files(folder: &Path, kinds: &[&'static Kind], opened: &[PathBuf], newest: usize) -> Files {
    let mut found = Files::default();
    if kinds.iter().any(|kind| kind.files.is_some()) {
        let skip = |name: &str, depth| name == ADDONS || is_not_source(name, depth == 1);
        for (i, entry) in look_through(folder, DEEP, skip).enumerate() {
            if i == MOST {
                found.is_cut = true;
                break;
            }
            let Some(kind) = maker(entry.path(), kinds).filter(|_| entry.file_type().is_file()) else { continue };
            *found.counts.entry(kind.id).or_default() += 1;
            let when = entry.metadata().ok().and_then(|about| about.modified().ok());
            found.newest.push((entry.into_path(), when.unwrap_or(SystemTime::UNIX_EPOCH)));
        }
    }
    let others = opened.iter().filter(|file| file.starts_with(folder) && maker(file, kinds).is_none());
    found.newest.extend(others.filter_map(|file| still_there(file, kinds)));
    found.cut(newest);
    found
}

/// Without a project: the files that were open last and are still there, in that order.
pub fn opened_last(opened: &[PathBuf], kinds: &[&'static Kind], most: usize) -> Files {
    Files { newest: opened.iter().filter_map(|file| still_there(file, kinds)).take(most).collect(), ..Files::default() }
}

/// A file that a module can open and when it was changed. None when it is gone.
fn still_there(file: &Path, kinds: &[&'static Kind]) -> Option<(PathBuf, SystemTime)> {
    opener(file, kinds)?;
    Some((file.into(), fs::metadata(file).ok()?.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

/// The kind of module to show a file with: the one that made it, or else one that opens it.
pub fn opener(file: &Path, kinds: &[&'static Kind]) -> Option<&'static Kind> {
    maker(file, kinds).or_else(|| kinds.iter().copied().find(|kind| kind.opens(file)))
}

/// The kind of module that made a file: the one whose own ending it has.
pub fn maker(file: &Path, kinds: &[&'static Kind]) -> Option<&'static Kind> {
    let end = file.extension()?.to_string_lossy().to_lowercase();
    kinds.iter().copied().find(|kind| kind.files.is_some_and(|files| files.end == end))
}

/// A project of this computer.
#[derive(Clone, Debug)]
pub struct Listed {
    pub known: Known,
    pub seen: Seen,
}

/// What its folder says.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// It can be reached now.
    pub is_there: bool,
    /// It is the open project, maybe written in another way.
    pub is_open: bool,
    /// The Kiln that saved it last.
    pub version: Option<Version>,
}

/// The projects in the order to show them. This reads only the list. `before`: what was known about their folders, which
/// stays until [`look`] is done.
pub fn projects(state: &Path, before: &[Listed], open: Option<&Path>) -> Result<Vec<Listed>> {
    let list = Projects::load(state)?.value;
    let listed = |known: &Known| {
        let before = before.iter().find(|one| one.known.folder == known.folder).map(|one| one.seen.clone());
        let mut seen = before.unwrap_or(Seen { is_there: true, is_open: false, version: None });
        seen.is_open |= open == Some(&*known.folder);
        Listed { known: known.clone(), seen }
    };
    Ok(list.sorted().into_iter().map(listed).collect())
}

/// Looks at the folder of a project. It can take long: the folder can be on a computer that is off.
pub fn look(folder: &Path, open: Option<&Path>) -> Seen {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.into());
    Seen {
        is_there: folder.is_dir(),
        is_open: open.is_some_and(|open| real(open) == real(folder)),
        version: Project::open(folder).ok().and_then(|project| project.about.kiln_version),
    }
}
