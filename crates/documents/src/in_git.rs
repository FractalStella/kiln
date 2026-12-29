//! Keeps the pieces of documents safe from what git does with the files: a commit has all that its documents use, and no job
//! of git takes a piece away that something still needs.

use std::collections::HashSet;
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use kiln_base::files::files_in;
use kiln_git::history::{commit_id, has_commits};
use kiln_git::run::Git;
use kiln_project::project::Project;

use crate::data::{self, EXTENSION, FOLDER, pack_name};
use crate::pieces::{Name, Pieces, names_in};

/// How many documents of old commits are read at once.
const AT_ONCE: usize = 100;

/// Prepares the pieces for a commit, and stages them. What a document in the project uses and is not there comes back from
/// git's history, if it is anywhere in there.
pub fn before_commit(project: &Project) -> Result<()> {
    let gone = changed(project, "D")?;
    if !gone.is_empty() {
        git(project, &["checkout", "-q", "HEAD", "--"], &gone)?;
    }
    data::with(project, |data| {
        let mut used = data.used()?;
        let missing: Vec<_> = used.iter().filter(|name| !data.has(name)).copied().collect();
        if !missing.is_empty() {
            data.recover(&missing)?;
        }
        // Commits from a terminal can lack a pack, and stored work and staged files are not in the project's files.
        let mut unused = data.in_open_packs()?;
        unused.retain(|name| !used.contains(name));
        used.extend(used_in_commits(project, &["--all", "--reflog", "--indexed-objects", "--not", "--remotes"], unused)?);
        data.trim_and_seal(&used)
    })?;
    if project.folder.join(FOLDER).is_dir() {
        git(project, &["add", "-A", "--"], &[FOLDER.into()])?;
    }
    Ok(())
}

/// Prepares the pieces for anything else that git does with the files. After this no pack changes any more, and those that
/// are in no commit are unknown to git, so that it leaves them where they are.
pub fn before_change(project: &Project) -> Result<()> {
    if !project.folder.join(FOLDER).is_dir() {
        return Ok(());
    }
    data::with(project, |data| data.seal())?;
    if !has_commits(&project.folder) {
        return git(project, &["rm", "-r", "-q", "--cached", "--ignore-unmatch", "--"], &[FOLDER.into()]);
    }
    let mut staged = names(project, &["diff", "--cached", "--name-only", "--no-renames", "--relative", "--diff-filter=A", "-z", "HEAD"])?;
    if commit_id(&project.folder, "MERGE_HEAD").is_some() {
        // Those that a merge brought go away with it.
        let brought: HashSet<_> = names(project, &["ls-tree", "-r", "--name-only", "-z", "MERGE_HEAD"])?.into_iter().collect();
        staged.retain(|pack| !brought.contains(pack));
    }
    if !staged.is_empty() {
        git(project, &["reset", "-q", "HEAD", "--"], &staged)?;
    }
    // A commit from a terminal can have a pack that Kiln still added to. What came since goes on under a new name.
    for pack in changed(project, "M")?.into_iter().filter(|pack| pack.ends_with(EXTENSION)) {
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(Error::other)?;
        let copy = project.folder.join(FOLDER).join(pack_name(&random));
        fs::create_dir_all(copy.parent().unwrap_or(Path::new("")))?;
        fs::copy(project.folder.join(&pack), copy)?;
        git(project, &["checkout", "-q", "HEAD", "--"], &[pack])?;
    }
    Ok(())
}

/// Keeps a second name for the packs that git does not know, before a job that can put them into a commit and then give that
/// commit up. Stored work can need them. Call `before_change` first.
pub fn put_aside(project: &Project) -> Result<()> {
    // From a Kiln that did not end well.
    bring_back(project)?;
    for pack in names(project, &["ls-files", "--others", "--exclude-standard", "-z"])? {
        let (from, to) = (project.folder.join(&pack), aside(project).join(&pack));
        fs::create_dir_all(to.parent().unwrap_or(Path::new("")))?;
        // A link takes no time and no space. Not every disk has them.
        if fs::hard_link(&from, &to).is_err() {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

/// Puts the packs of `put_aside` back that are gone.
pub fn bring_back(project: &Project) -> Result<()> {
    let folder = aside(project);
    if !folder.is_dir() {
        return Ok(());
    }
    for file in files_in(&folder, |_| false, |_| true) {
        let place = project.folder.join(file.strip_prefix(&folder).unwrap_or(&file));
        if !place.exists() {
            fs::create_dir_all(place.parent().unwrap_or(Path::new("")))?;
            fs::rename(file, place)?;
        }
    }
    fs::remove_dir_all(folder)
}

/// Where `put_aside` keeps them.
fn aside(project: &Project) -> PathBuf {
    project.folder.join(".kiln/state/project/packs")
}

/// Whether commits that the server does not have use pieces that are in no commit. `git commit -a` in a terminal does that: it
/// leaves out new packs.
pub fn is_lacking(project: &Project) -> Result<bool> {
    let mut new = names(project, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    if has_commits(&project.folder) {
        new.extend(names(project, &["diff", "--name-only", "--no-renames", "--relative", "-z", "HEAD"])?);
    }
    if new.is_empty() {
        return Ok(false);
    }
    let start = format!("{FOLDER}/");
    let new: HashSet<_> = new.iter().filter_map(|pack| pack.strip_prefix(&start)).collect();
    let only_here = data::with(project, |data| Ok(data.only_in(|pack| new.contains(pack))))?;
    Ok(!used_in_commits(project, &["HEAD", "--not", "--remotes"], only_here)?.is_empty())
}

/// Which of these pieces the documents in some commits use. `commits` are arguments of `git rev-list`. It knows documents by
/// their extension, which begins with a `k` for every module.
fn used_in_commits(project: &Project, commits: &[&str], mut wanted: HashSet<Name>) -> Result<HashSet<Name>> {
    let mut used = HashSet::new();
    if wanted.is_empty() {
        return Ok(used);
    }
    let list = Git::at(&project.folder, ["rev-list", "--objects"]).args(commits).text().map_err(Error::other)?;
    let is_document = |path: &str| {
        let extension = Path::new(path).extension().unwrap_or_default().to_string_lossy();
        extension.starts_with('k') && extension != EXTENSION
    };
    let ids: Vec<_> =
        list.lines().filter_map(|line| line.split_once(' ')).filter(|(_, path)| is_document(path)).map(|(id, _)| id).collect();
    for some in ids.chunks(AT_ONCE) {
        if wanted.is_empty() {
            break;
        }
        let texts = Git::at(&project.folder, ["cat-file", "--batch"]).input(some.join("\n") + "\n").bytes().map_err(Error::other)?;
        used.extend(names_in(&texts).filter(|name| wanted.remove(name)));
    }
    Ok(used)
}

/// The files of `project-data/` that differ from the last commit in this way: `D` for those that are gone, `M` for those with
/// other contents.
fn changed(project: &Project, how: &str) -> Result<Vec<String>> {
    if !has_commits(&project.folder) {
        return Ok(vec![]);
    }
    names(project, &["diff", "--name-only", "--no-renames", "--relative", &format!("--diff-filter={how}"), "-z", "HEAD"])
}

/// The files of `project-data/` that a command of git lists.
fn names(project: &Project, command: &[&str]) -> Result<Vec<String>> {
    let list = Git::at(&project.folder, command).args(["--", FOLDER]).text().map_err(Error::other)?;
    Ok(list.split_terminator('\0').map(String::from).collect())
}

/// Runs git with these files, however many there are.
fn git(project: &Project, command: &[&str], files: &[String]) -> Result<()> {
    // Windows takes about 32,000 letters for a whole command.
    files.chunks(200).try_for_each(|some| Git::at(&project.folder, command).args(some).bytes().map(|_| ()).map_err(Error::other))
}
