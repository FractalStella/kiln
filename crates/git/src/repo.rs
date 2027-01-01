//! A repository that Kiln changes: who does it, and what git cannot know about the files in it.

use std::fs::{File, OpenOptions};
use std::path::Path;

use crate::changes::{Change, Status, changed_paths, status};
use crate::folder::{git_dir, identity, larger};
use crate::history::has_commits;
use crate::merge::{busy, conflicts};
use crate::run::{Error, Git, Result};

/// What the owner of the files knows about them and git does not. Every file is named from the project's folder.
pub trait Files {
    /// Folders that only Kiln writes to. They are left out of lists, stay where they are when work is stored for later, and
    /// go into commits by `before_commit` alone.
    fn own_folders(&self) -> Vec<String> {
        vec![]
    }

    /// Called before git changes files here for anything but a commit.
    fn before_change(&self) -> Result<()> {
        Ok(())
    }

    /// Called before a job that makes commits and can still give up, such as a rebase. What git does not know in the own folders
    /// can go into one of these commits, and would be deleted with it.
    fn put_aside(&self) -> Result<()> {
        Ok(())
    }

    /// Called after such a job, whether it worked or not. What `put_aside` found is there again.
    fn bring_back(&self) -> Result<()> {
        Ok(())
    }

    /// Called before each commit that Kiln makes, to stage what the files in it need.
    fn before_commit(&self) -> Result<()> {
        Ok(())
    }

    /// Called before a push. When commits lack something that is only on this computer, gives the message for one more commit,
    /// which `before_commit` prepares and which holds only the own folders.
    fn before_push(&self) -> Result<Option<String>> {
        Ok(None)
    }

    /// Makes a safety copy of a version of a file that is about to be replaced.
    fn keep(&self, file: &str, bytes: &[u8]) -> Result<()>;

    /// Puts two versions of a file together. None for a type it does not know: then it is merged as text.
    fn merge(&self, file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Combined>;

    /// Called with [`Combined::told`] when such a file was put together, whatever job needed it.
    fn tell(&self, _file: &str, _told: &[String]) {}
}

/// Two versions of a file in one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Combined {
    /// Where both changed the same thing, it is as in mine.
    pub bytes: Vec<u8>,
    /// What both changed. When there is any, the user is asked.
    pub clashes: Vec<String>,
    /// What was settled without asking, and the user should know, such as a layer that one deleted and the other changed.
    pub told: Vec<String>,
}

/// The folder of a project, for everything that changes it with git. One job runs at a time, also with several Kilns open.
pub struct Repo<'a> {
    pub folder: &'a Path,
    /// The name and e-mail for commits. None takes those of git's settings.
    pub me: Option<(String, String)>,
    pub files: &'a dyn Files,
}

impl Repo<'_> {
    /// The state of the project, to show it.
    pub fn status(&self) -> Result<Status> {
        let mut status = status(self.folder)?;
        status.changes.retain(|change| !self.is_own(&change.path));
        Ok(status)
    }

    /// Every changed path. A renamed file is two of them: its old name is deleted, and the new one is added.
    pub fn changes(&self) -> Result<Vec<Change>> {
        let mut changes = changed_paths(self.folder)?;
        changes.retain(|change| !self.is_own(&change.path));
        Ok(changes)
    }

    /// The files that git knows and that are not committed. New ones are left out: nothing that git does touches them.
    pub fn uncommitted(&self) -> Result<Vec<String>> {
        Ok(self.changes()?.into_iter().filter(|change| change.unstaged != Some('?')).map(|change| change.path).collect())
    }

    /// Whether a path is in a folder that only Kiln writes to.
    fn is_own(&self, path: &str) -> bool {
        self.files.own_folders().iter().any(|folder| path.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/')))
    }

    /// The name and e-mail for commits.
    pub fn author(&self) -> Result<(String, String)> {
        let known = self.me.clone().or_else(|| identity(Some(self.folder)));
        let known = known.filter(|(name, email)| !name.trim().is_empty() && !email.trim().is_empty());
        known.ok_or_else(|| Error::Failed("Kiln does not know your name and e-mail yet, and a commit needs both".into()))
    }

    /// Prepares a command that makes a commit, a tag or stored work, signed by the user. Kiln puts its own files together,
    /// so git must stop at them: a file that `.gitattributes` gives to the merge program `kiln` counts as a clash here.
    pub(crate) fn as_me(&self, args: &[&str]) -> Result<Git> {
        let (name, email) = self.author()?;
        let mut git = Git::at(self.folder, ["-c", "merge.kiln.driver=false"]).args(args);
        for who in ["AUTHOR", "COMMITTER"] {
            git = git.env(&format!("GIT_{who}_NAME"), &name).env(&format!("GIT_{who}_EMAIL"), &email);
        }
        Ok(git)
    }

    /// Waits until nothing else changes this project, and holds it until the result goes out of scope. Jobs that call each
    /// other take it once: a second one would wait for the first for ever.
    pub(crate) fn hold(&self) -> Result<File> {
        let file = git_dir(self.folder)?.join("kiln.lock");
        let failed = |why| Error::Failed(format!("{}: {why}", file.display()));
        let lock = OpenOptions::new().write(true).create(true).truncate(false).open(&file).map_err(failed)?;
        lock.lock().map_err(failed)?;
        Ok(lock)
    }

    /// Refuses what cannot be limited to one folder of a larger repository.
    pub(crate) fn whole_only(&self) -> Result<()> {
        match larger(self.folder) {
            Some(top) => fail(format!(
                "This works on the whole repository in {}, and this project is only one folder of it. Open that folder as a project, or use a terminal",
                top.display()
            )),
            None => Ok(()),
        }
    }

    /// Refuses while there is work that is not committed, new files too.
    pub(crate) fn nothing_open(&self) -> Result<()> {
        if self.changes()?.is_empty() { Ok(()) } else { fail("Commit, store or discard your changes first") }
    }

    /// Refuses while a merge or anything like it is not finished, or a file still clashes.
    pub fn ready(&self) -> Result<()> {
        self.not_halfway()?;
        if !conflicts(self.folder).is_empty() {
            return fail("Choose a version of each file that clashes first, or discard all changes");
        }
        Ok(())
    }

    /// Refuses while a merge or anything like it is not finished. Files of stored work may still clash.
    pub(crate) fn not_halfway(&self) -> Result<()> {
        if let Some(name) = in_terminal(self.folder) {
            return fail(format!("A git {name} is not finished. End it in a terminal first"));
        }
        if busy(self.folder) { fail("Finish or cancel the merge first") } else { Ok(()) }
    }

    /// Runs a job that makes commits and can still give up.
    pub(crate) fn or_as_before<T>(&self, job: impl FnOnce() -> Result<T>) -> Result<T> {
        self.files.before_change()?;
        self.files.put_aside()?;
        let done = job();
        let back = self.files.bring_back();
        done.and_then(|done| back.map(|()| done))
    }

    /// Refuses before the first commit.
    pub(crate) fn has_started(&self) -> Result<()> {
        if has_commits(self.folder) { Ok(()) } else { fail("Make a first commit first") }
    }

    /// Makes a safety copy of files as they are on the disk. Those that are not there are left out.
    pub(crate) fn keep_all(&self, files: &[String]) -> Result<()> {
        for file in files.iter().filter(|file| self.folder.join(file).is_file()) {
            let bytes = std::fs::read(self.folder.join(file)).map_err(|why| Error::Failed(why.to_string()));
            let kept = bytes.and_then(|bytes| self.files.keep(file, &bytes));
            kept.map_err(|why| Error::Failed(format!("Nothing was changed: a safety copy of {file} could not be made ({why})")))?;
        }
        Ok(())
    }
}

/// A rebase or a search that is not finished. Kiln finishes its own, so this one is from a terminal, and only ends there.
pub fn in_terminal(folder: &Path) -> Option<&'static str> {
    let git = git_dir(folder).ok()?;
    let signs = [("rebase-merge", "rebase"), ("rebase-apply", "rebase"), ("BISECT_LOG", "bisect")];
    signs.into_iter().find(|(file, _)| git.join(file).exists()).map(|(_, name)| name)
}

/// An error in words.
pub(crate) fn fail<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Failed(why.into()))
}

/// Joins texts for git to read: each one ends with a zero byte.
pub(crate) fn zeros<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> Vec<u8> {
    texts.into_iter().flat_map(|text| text.as_ref().bytes().chain([0]).collect::<Vec<_>>()).collect()
}
