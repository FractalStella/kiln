//! What git knows about a folder. A project can be a repository of its own, or one folder of a larger one.

use std::env::home_dir;
use std::path::{Path, PathBuf};

use crate::run::{Git, Result};

/// Tells whether a folder is in a repository.
pub fn is_repo(folder: &Path) -> bool {
    folder.is_dir() && Git::at(folder, ["rev-parse", "--git-dir"]).works()
}

/// The top folder of the repository that holds a folder.
pub fn toplevel(folder: &Path) -> Option<PathBuf> {
    Git::at(folder, ["rev-parse", "--show-toplevel"]).line().map(PathBuf::from)
}

/// The folder where git keeps its own files (`.git`).
pub fn git_dir(folder: &Path) -> Result<PathBuf> {
    Ok(PathBuf::from(Git::at(folder, ["rev-parse", "--absolute-git-dir"]).text()?.trim()))
}

/// The top folder of a larger repository that a folder is part of. None when the folder has a repository of its own, is
/// in none, or is ignored by the larger one.
pub fn larger(folder: &Path) -> Option<PathBuf> {
    if is_top(folder) {
        return None;
    }
    // Asked often, so git only starts where a folder above has a repository.
    folder.canonicalize().ok()?.ancestors().skip(1).find(|above| is_top(above))?;
    let top = toplevel(folder)?;
    // `check-ignore` refuses literal names.
    let ignored = Git::at(folder, ["check-ignore", "-q", "."]).env("GIT_LITERAL_PATHSPECS", "0").works();
    // Some people keep their settings in a repository that is their whole home folder. A project there is part of it
    // only once it holds some of the project's files.
    let is_home = home_dir().is_some_and(|home| same(&top, &home));
    let apart = is_home && Git::at(folder, ["ls-files", "--", "."]).text().is_ok_and(|files| files.is_empty());
    (!ignored && !apart).then_some(top)
}

/// Tells whether git keeps the files of a folder, in its own repository or in a larger one.
pub fn tracked(folder: &Path) -> bool {
    is_top(folder) || larger(folder).is_some()
}

/// Makes a repository of a folder, unless git keeps its files already.
pub fn track(folder: &Path) -> Result<()> {
    if tracked(folder) { Ok(()) } else { Git::new(["init", "-q", "--"]).args([folder]).bytes().map(|_| ()) }
}

/// The path of a folder in its repository, with a `/` at the end. Empty for the top folder. git counts paths from the
/// top, and Kiln from the project.
pub fn prefix(folder: &Path) -> Result<String> {
    if is_top(folder) {
        return Ok(String::new());
    }
    Ok(Git::at(folder, ["rev-parse", "--show-prefix"]).text()?.trim_end_matches(['\r', '\n']).to_string())
}

/// The name and e-mail that git signs commits with here, or everywhere when there is no folder.
pub fn identity(folder: Option<&Path>) -> Option<(String, String)> {
    let setting = |name: &str| match folder {
        Some(folder) => Git::at(folder, ["config", "--get", name]).line(),
        None => Git::new(["config", "--global", "--get", name]).line(),
    };
    Some((setting("user.name")?, setting("user.email").unwrap_or_default()))
}

/// The address of a remote, such as "origin".
pub fn remote_url(folder: &Path, name: &str) -> Option<String> {
    Git::at(folder, ["remote", "get-url", "--", name]).line()
}

/// The branch the folder is on. None when it is on a commit without a branch.
pub fn branch(folder: &Path) -> Option<String> {
    Git::at(folder, ["symbolic-ref", "--short", "-q", "HEAD"]).line()
}

/// Tells whether a folder is the top of a repository.
fn is_top(folder: &Path) -> bool {
    folder.join(".git").exists()
}

/// Tells whether two paths are the same folder.
fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}
