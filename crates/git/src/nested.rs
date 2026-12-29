//! Repositories inside others. A game or an add-on can bring a git history of its own into a folder that git keeps already.
//! git cannot follow one inside another: it stores a link, which is an empty folder on other computers. So Kiln asks the
//! user what to do with it. The exception are submodules, where the link says where to get the rest.

use std::fs;
use std::path::{Path, PathBuf};

use kiln_base::files::{edit_text, slashed};
use kiln_base::text::numbered_name;

use crate::repo::Repo;
use crate::run::{Error, Git, Result};

/// The name that an old history gets with `Choice::Fresh`. With the name `.git` it works again.
pub const ASIDE: &str = ".git-before-kiln";

/// What to do with a history inside another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// It stays a repository of its own, and the one around it leaves out the folder.
    Keep,
    /// The one around it keeps the files, and the old history is put aside.
    Fresh,
}

/// The folders in `inner` with a history that is or would be inside the one of `project`: `inner` itself, unless it is the
/// project, and any folder in it. Also works before git keeps the project, since it may later.
pub fn histories(inner: &Path, project: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    look(inner, &mut found);
    found.retain(|folder| folder != project && !is_submodule(folder, &[inner, project]));
    found
}

/// Collects the folders with a history, from the outside in.
fn look(folder: &Path, found: &mut Vec<PathBuf>) {
    if folder.join(".git").exists() {
        found.push(folder.into());
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        // A link is not followed: it can lead back up.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !entry.file_name().to_string_lossy().starts_with('.') {
            look(&entry.path(), found);
        }
    }
}

/// Whether the repository of one of `around` follows a folder: its `.git` is a file that names a place in there. That of a
/// worktree, or of a history kept elsewhere, names another.
fn is_submodule(folder: &Path, around: &[&Path]) -> bool {
    let Ok(text) = fs::read_to_string(folder.join(".git")) else { return false };
    let place = text.strip_prefix("gitdir:").and_then(|to| folder.join(to.trim()).canonicalize().ok());
    let Some(place) = place else { return false };
    around.iter().any(|around| around.join(".git").canonicalize().is_ok_and(|git| place.starts_with(git)))
}

/// Does what the user chose with every folder that `histories` finds.
pub fn settle(inner: &Path, project: &Path, choice: Choice) -> Result<()> {
    let found = histories(inner, project);
    for folder in &found {
        match choice {
            Choice::Fresh => put_aside(folder)?,
            // What is in a folder that stays apart is its own matter.
            Choice::Keep if found.iter().any(|other| other != inner && other != folder && folder.starts_with(other)) => {}
            Choice::Keep => leave_out(if folder == inner { project } else { inner }, folder)?,
        }
    }
    Ok(())
}

/// Gives the history of a folder another name, so that git does not see it.
fn put_aside(folder: &Path) -> Result<()> {
    let aside = folder.join(numbered_name(ASIDE, "-", |name| folder.join(name).exists()));
    let failed = |why| Error::Failed(format!("The old history in {} could not be put aside ({why})", folder.display()));
    fs::rename(folder.join(".git"), &aside).map_err(failed)?;
    if aside.is_dir() {
        // It keeps itself out of the new history.
        fs::write(aside.join(".gitignore"), "*\n").map_err(failed)?;
    }
    Ok(())
}

/// Adds a line to the `.gitignore` of `around`, so that git leaves out a folder in it.
fn leave_out(around: &Path, folder: &Path) -> Result<()> {
    let path = slashed(folder.strip_prefix(around).unwrap_or(folder));
    // These mean something in `.gitignore`.
    let path: String = path.chars().flat_map(|c| "*?[\\".contains(c).then_some('\\').into_iter().chain([c])).collect();
    let line = format!("/{path}/");
    let add = |old: &str| {
        if old.lines().any(|there| there == line) {
            return old.into();
        }
        let gap = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
        format!("{old}{gap}{line}\n")
    };
    let file = around.join(".gitignore");
    edit_text(&file, add).map(|_| ()).map_err(|why| Error::Failed(format!("{}: {why}", file.display())))
}

/// The submodules of a repository, and whether each one was downloaded.
pub fn submodules(folder: &Path) -> Vec<(String, bool)> {
    let list = Git::at(folder, ["config", "-z", "-f", ".gitmodules", "--get-regexp", r"^submodule\..*\.path$"]).text();
    let list = list.unwrap_or_default();
    let paths = list.split_terminator('\0').filter_map(|entry| entry.split_once('\n')).map(|(_, path)| path.to_string());
    paths.map(|path| (path.clone(), folder.join(&path).join(".git").exists())).collect()
}

impl Repo<'_> {
    /// Downloads what the submodules of a repository need, and puts each one at the commit that the project names.
    pub fn update_submodules(&self) -> Result<()> {
        let _held = self.hold()?;
        self.files.before_change()?;
        Git::at(self.folder, ["submodule", "update", "--init", "--recursive"]).bytes().map(|_| ())
    }
}
