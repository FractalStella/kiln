//! Going back: discarding work, reverting commits, and copying one from another branch.

use std::fs;
use std::path::Path;

use crate::history::{commit_id, parents};
use crate::ignored::spare;
use crate::merge::{busy, clear_busy, conflicts};
use crate::repo::{Repo, fail};
use crate::run::{Error, Git, Result};

impl Repo<'_> {
    /// Puts a file back to the last commit, after a safety copy. A new file is deleted. A renamed one gets its old name back.
    pub fn discard(&self, file: &str) -> Result<()> {
        let _held = self.hold()?;
        self.not_halfway()?;
        self.nothing_in_place_of(&[file.into()])?;
        self.keep_all(&[file.into()])?;
        let from = self.status()?.changes.into_iter().find(|change| change.path == file).and_then(|change| change.from);
        // The new name goes first: where names that differ only in case are one file, the old one comes back after it.
        self.put_back(file)?;
        match from {
            // A new file that took the old name is another change, which nobody asked to discard.
            Some(from) if self.folder.join(&from).exists() => self.unstage(&[from]),
            Some(from) => self.put_back(&from),
            None => Ok(()),
        }
    }

    /// Puts every file of the project back to the last commit, after a safety copy. This is also the way out when stored work
    /// clashes: it stays stored.
    pub fn discard_all(&self) -> Result<()> {
        let _held = self.hold()?;
        self.not_halfway()?;
        let files: Vec<_> = self.changes()?.into_iter().map(|change| change.path).collect();
        self.nothing_in_place_of(&files)?;
        self.keep_all(&files)?;
        files.iter().try_for_each(|file| self.put_back(file))
    }

    /// Refuses when a file was replaced by a folder, or its folder by a file: git would delete what is there now, also what
    /// it ignores.
    fn nothing_in_place_of(&self, files: &[String]) -> Result<()> {
        for file in files {
            let at = self.folder.join(file);
            let is_folder = |path: &Path| path.is_dir() && !path.is_symlink();
            let above = at.ancestors().skip(1).take_while(|above| *above != self.folder);
            let blocked = above.filter(|above| above.symlink_metadata().is_ok() && !is_folder(above)).last();
            // A submodule is a folder too, and git leaves what is in it alone.
            let blocked = blocked.or_else(|| (is_folder(&at) && !at.join(".git").exists()).then_some(&at));
            if let Some(blocked) = blocked {
                return fail(format!("{} took the place of {file}. Move it away first. Nothing was changed", blocked.display()));
            }
        }
        Ok(())
    }

    /// Puts one file back to the last commit, and deletes it when it is not in there.
    fn put_back(&self, file: &str) -> Result<()> {
        self.unstage(&[file.into()])?;
        if Git::at(self.folder, ["cat-file", "-e", &format!("HEAD:./{file}")]).works() {
            return Git::at(self.folder, ["checkout", "-f", "HEAD", "--", file]).bytes().map(|_| ());
        }
        let file = self.folder.join(file);
        if file.is_file() || file.is_symlink() {
            fs::remove_file(&file).map_err(|why| Error::Failed(format!("{}: {why}", file.display())))?;
        }
        Ok(())
    }

    /// Takes the branch and all files back to a commit. What was not committed gets a safety copy.
    pub fn go_back_to(&self, commit: &str) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        let id = self.known(commit)?;
        spare(self.folder, "HEAD", &id, "reset")?;
        let files: Vec<_> = self.changes()?.into_iter().map(|change| change.path).collect();
        self.nothing_in_place_of(&files)?;
        self.keep_all(&files)?;
        self.files.before_change()?;
        Git::at(self.folder, ["reset", "-q", "--hard", &id]).bytes().map(|_| ())
    }

    /// Makes a commit that undoes another one, and gives its name.
    pub fn revert(&self, commit: &str) -> Result<String> {
        let _held = self.hold()?;
        let (id, before) = self.single(commit)?;
        spare(self.folder, &id, &before, "revert")?;
        let subject = Git::at(self.folder, ["log", "-1", "--format=%s", &id]).text()?;
        let message = format!("Revert \"{}\"\n\nThis reverts commit {id}.", subject.trim());
        self.replay("revert", &id, &message, "Later commits changed the same things, so this one cannot be undone by itself")
    }

    /// Makes a copy of a commit from another branch on this one, and gives its name.
    pub fn copy_commit(&self, commit: &str) -> Result<String> {
        let _held = self.hold()?;
        let (id, before) = self.single(commit)?;
        if Git::at(self.folder, ["merge-base", "--is-ancestor", &id, "HEAD"]).works() {
            return fail("This branch already has that commit");
        }
        spare(self.folder, &before, &id, "copy")?;
        let message = Git::at(self.folder, ["log", "-1", "--format=%B", &id]).text()?;
        let message = format!("{}\n\n(cherry picked from commit {id})", message.trim_end());
        self.replay("cherry-pick", &id, &message, "That commit clashes with this branch, so it cannot be copied by itself")
    }

    /// Runs `revert` or `cherry-pick`, puts together what git leaves open, and commits it. When that is not possible,
    /// everything is as before.
    fn replay(&self, job: &str, id: &str, message: &str, clash: &str) -> Result<String> {
        self.author()?;
        let job = self.as_me(&[job, "--no-commit", id])?;
        let work = || {
            let started = job.bytes();
            let open = conflicts(self.folder);
            if open.is_empty() {
                started?;
            } else if !self.combine(open)?.is_empty() {
                return fail(format!("{clash}. Nothing was changed"));
            }
            if self.changes()?.is_empty() {
                return fail("Those changes are here already. Nothing was changed");
            }
            // The commit is the user's own. git would credit the author of the other one while it thinks that a copy goes on.
            clear_busy(self.folder)?;
            self.commit_staged(message, &[])
        };
        self.or_as_before(|| {
            let done = work();
            if done.is_err() {
                Git::at(self.folder, ["reset", "-q", "--hard", "HEAD"]).bytes()?;
                clear_busy(self.folder)?;
            }
            done
        })
    }

    /// Checks that a commit can be undone or copied. Gives its name, and that of what was before it.
    fn single(&self, commit: &str) -> Result<(String, String)> {
        self.whole_only()?;
        self.ready()?;
        self.nothing_open()?;
        let id = self.known(commit)?;
        let before = match &parents(self.folder, &id)?[..] {
            // The first commit: nothing was before it. This is git's name for no files at all.
            [] => Git::at(self.folder, ["hash-object", "-t", "tree", "--stdin"]).text()?.trim().to_string(),
            [before] => before.clone(),
            _ => return fail("That commit is a merge. Use git in a terminal for it"),
        };
        Ok((id, before))
    }

    /// The full name of a commit.
    pub(crate) fn known(&self, commit: &str) -> Result<String> {
        commit_id(self.folder, commit).ok_or_else(|| Error::Failed(format!("There is no commit {commit}")))
    }

    /// Gives up a merge: every file is as it was before it. What was put together or fixed since gets a safety copy.
    pub fn cancel_merge(&self) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        if crate::repo::in_terminal(self.folder).is_some() || !busy(self.folder) {
            return fail("No merge is waiting any more");
        }
        let changed = |from: &str| -> Result<Vec<String>> {
            let list = Git::at(self.folder, ["diff", "--name-only", "--no-renames", "--relative", "-z", from]).text()?;
            Ok(list.split_terminator('\0').map(String::from).collect())
        };
        // A file that is as one of the two sides has it is in a commit already.
        let theirs = if commit_id(self.folder, "MERGE_HEAD").is_some() { changed("MERGE_HEAD")? } else { changed("HEAD")? };
        let mut fixed = changed("HEAD")?;
        fixed.retain(|file| theirs.contains(file));
        fixed.dedup();
        self.keep_all(&fixed)?;
        self.files.before_change()?;
        Git::at(self.folder, ["reset", "-q", "--hard", "HEAD"]).bytes()?;
        clear_busy(self.folder)
    }
}
