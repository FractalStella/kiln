//! What the disk says: the files of the open project, and the projects of this computer.
use kiln_project::list::{Known, Projects};
use kiln_project::project::Project;
use kiln_window::Kind;
use semver::Version;
use std::collections::BTreeMap;
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// More files than this are not looked at: a folder that is no project of a game can be endless.
pub const MOST: usize = 5000;
/// How many folders deep it looks.
const DEEP: usize = 12;
/// Folders with files that nobody made by hand.
const MADE: &[&str] = &["addons", "target", "node_modules", "build", "export"];

/// The files that the modules made in a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Files {
    /// How many there are of each kind of module, by its id.
    pub counts: BTreeMap<&'static str, usize>,
    /// Those that were changed last, and when, the newest first.
    pub newest: Vec<(PathBuf, SystemTime)>,
    /// There are more than [`MOST`], and only those were counted.
    pub is_cut: bool,
}

/// Looks for the files of `kinds` in a project. `newest`: how many of the last ones to give.
pub fn files(folder: &Path, kinds: &[&'static Kind], newest: usize) -> Files {
    let mut found = Files::default();
    let mut folders = vec![(folder.to_owned(), 0)];
    let mut all = 0;
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let (name, file) = (entry.file_name(), entry.path());
            let name = name.to_string_lossy();
            // Links are not followed: they can lead round in a circle.
            let Ok(sort) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            if sort.is_dir() {
                if depth < DEEP && !MADE.contains(&&*name) {
                    folders.push((file, depth + 1));
                }
            } else if let Some(kind) = maker(&file, kinds) {
                if all == MOST {
                    found.is_cut = true;
                    folders.clear();
                    break;
                }
                all += 1;
                *found.counts.entry(kind.id).or_default() += 1;
                found.newest.push((file, entry.metadata().and_then(|about| about.modified()).unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    found.newest.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found.newest.truncate(newest);
    found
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
    /// Its folder can be reached now.
    pub is_there: bool,
    /// The Kiln that saved it last.
    pub version: Option<Version>,
}

/// The projects in the order to show them.
pub fn projects(state: &Path) -> Result<Vec<Listed>> {
    let list = Projects::load(state)?.value;
    let read = |known: &Known| {
        let version = Project::open(&known.folder).ok().and_then(|project| project.about.kiln_version);
        Listed { is_there: known.folder.is_dir(), version, known: known.clone() }
    };
    Ok(list.sorted().into_iter().map(read).collect())
}
