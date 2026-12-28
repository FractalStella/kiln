//! What changed in a folder since its last commit.

use std::path::Path;

use crate::folder::prefix;
use crate::run::{Git, Result};

/// A changed file. The letters are git's: `M` changed, `A` added, `D` deleted, `R` renamed, `T` another kind of file, `?`
/// new and unknown to git.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub path: String,
    /// What goes into the next commit.
    pub staged: Option<char>,
    /// What does not yet.
    pub unstaged: Option<char>,
    /// Two people changed it in ways git cannot put together.
    pub conflicted: bool,
}

/// The state of a folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// The last commit. None before the first one.
    pub head: Option<String>,
    /// None when the folder is on a commit without a branch.
    pub branch: Option<String>,
    /// How many commits the server does not have yet, and how many it has that are not here.
    pub ahead: usize,
    pub behind: usize,
    pub changes: Vec<Change>,
}

/// Reads the state of a folder: each new file by itself, without the ignored ones. Paths start at the folder.
pub fn status(folder: &Path) -> Result<Status> {
    let prefix = prefix(folder)?;
    let git = Git::at(folder, ["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--", "."]);
    // This only reads. Without it, git writes its list of files again, which can start programs of the folder.
    let raw = git.env("GIT_OPTIONAL_LOCKS", "0").text()?;
    Ok(read_status(&raw, &prefix))
}

/// Reads what `git status --porcelain=v2 -z` writes. `prefix` is cut off each path.
fn read_status(raw: &str, prefix: &str) -> Status {
    let mut status = Status::default();
    let mut entries = raw.split('\0');
    while let Some(entry) = entries.next() {
        let Some((kind, rest)) = entry.split_once(' ') else { continue };
        // How many words stand before the path.
        let words = match kind {
            "#" => {
                read_header(rest, &mut status);
                continue;
            }
            "?" => 0,
            "1" => 7,
            "2" => 8,
            "u" => 9,
            _ => continue,
        };
        if kind == "2" {
            entries.next(); // The old name of a renamed file.
        }
        let Some(path) = rest.splitn(words + 1, ' ').nth(words) else { continue };
        let mut letters = rest.chars().map(|letter| match letter {
            '.' => None,
            'C' => Some('A'), // A copy is a new file.
            letter => Some(letter),
        });
        let (staged, unstaged) = match kind {
            "?" => (None, Some('?')),
            "u" => (None, None),
            _ => (letters.next().flatten(), letters.next().flatten()),
        };
        let path = path.strip_prefix(prefix).unwrap_or(path).to_string();
        status.changes.push(Change { path, staged, unstaged, conflicted: kind == "u" });
    }
    status
}

/// Reads a line about the branch.
fn read_header(line: &str, status: &mut Status) {
    let Some((name, value)) = line.split_once(' ') else { return };
    match name {
        "branch.oid" => status.head = (value != "(initial)").then(|| value.to_string()),
        "branch.head" => status.branch = (value != "(detached)").then(|| value.to_string()),
        "branch.ab" => {
            let mut counts = value.split(' ').map(|count| count.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            (status.ahead, status.behind) = (counts.next().unwrap_or(0), counts.next().unwrap_or(0));
        }
        _ => {}
    }
}
