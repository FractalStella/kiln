//! What changed in a folder since its last commit.

use std::path::Path;

use crate::folder::prefix;
use crate::history::has_commits;
use crate::run::{Error, Git, Result};

/// A changed file. The letters are git's: `M` changed, `A` added, `D` deleted, `R` renamed, `T` another kind of file, `?`
/// new and unknown to git.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub path: String,
    /// The old name of a renamed file.
    pub from: Option<String>,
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
    ask(folder, "--find-renames")
}

/// Every changed path. A renamed file is two of them: its old name is deleted, and the new one is added.
pub fn changed_paths(folder: &Path) -> Result<Vec<Change>> {
    Ok(ask(folder, "--no-renames")?.changes)
}

/// Asks git for the state of a folder.
fn ask(folder: &Path, renames: &str) -> Result<Status> {
    let prefix = prefix(folder)?;
    let git = Git::at(folder, ["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", renames, "--", "."]);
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
        let old = if kind == "2" { entries.next() } else { None };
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
        let inside = |path: &str| path.strip_prefix(prefix).unwrap_or(path).to_string();
        let (path, from) = (inside(path), old.map(inside));
        status.changes.push(Change { path, from, staged, unstaged, conflicted: kind == "u" });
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

/// What a commit of a whole file would change in it, as git writes it. `from` is the old name of a renamed file.
pub fn diff(folder: &Path, file: &str, from: Option<&str>) -> Result<String> {
    let known = Git::at(folder, ["ls-files", "--error-unmatch", "--", file]).works();
    if !known && folder.join(file).is_file() {
        // git leaves new files out, so all of it is written as added lines.
        let bytes = std::fs::read(folder.join(file)).map_err(|why| Error::Failed(why.to_string()))?;
        let text = String::from_utf8_lossy(&bytes);
        if text.is_empty() {
            return Ok(String::new());
        }
        let added: String = text.lines().map(|line| format!("+{line}\n")).collect();
        return Ok(format!("@@ -0,0 +1,{} @@\n{added}", text.lines().count()));
    }
    let against = if has_commits(folder) { "HEAD" } else { "--cached" };
    let renames = if from.is_some() { "--find-renames" } else { "--no-renames" };
    Git::at(folder, ["diff", "--no-color", "--no-ext-diff", "--relative", renames, against, "--", file]).args(from).text()
}
