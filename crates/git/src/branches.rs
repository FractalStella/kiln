//! Branches and tags.

use std::path::Path;
use std::process::Output;

use crate::folder::branch;
use crate::history::{commit_id, has_commits};
use crate::ignored::{spare, spare_each};
use crate::merge::conflicts;
use crate::repo::{Repo, fail, in_terminal};
use crate::run::{Git, Result, why};

/// The branches on this computer.
pub fn branches(folder: &Path) -> Result<Vec<String>> {
    let list = Git::at(folder, ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"]).text()?;
    Ok(list.lines().map(String::from).collect())
}

/// The branches of the server that are not on this computer, as they were when it was last asked.
pub fn on_server(folder: &Path) -> Result<Vec<String>> {
    let here = branches(folder)?;
    let list = Git::at(folder, ["for-each-ref", "--format=%(refname:lstrip=3)", "refs/remotes/origin"]).text()?;
    // `HEAD` only points at another branch.
    Ok(list.lines().filter(|name| *name != "HEAD" && !here.iter().any(|own| own == name)).map(String::from).collect())
}

/// The tags, by name.
pub fn tags(folder: &Path) -> Result<Vec<String>> {
    Ok(Git::at(folder, ["tag", "--list"]).text()?.lines().map(String::from).collect())
}

impl Repo<'_> {
    /// Changes to another branch. One that is only on the server is made here first.
    pub fn switch(&self, name: &str) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        let places = ["heads", "remotes/origin"].map(|place| format!("refs/{place}/{name}"));
        let id = places.iter().find_map(|place| commit_id(self.folder, place));
        if let Some(id) = id.filter(|_| has_commits(self.folder)) {
            spare(self.folder, "HEAD", &id, "switch")?;
        }
        self.files.before_change()?;
        Git::at(self.folder, ["switch", "-q", name]).bytes().map(|_| ())
    }

    /// Makes a branch from here and changes to it.
    pub fn new_branch(&self, name: &str) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        self.has_started()?;
        Git::at(self.folder, ["switch", "-q", "-c", name]).bytes().map(|_| ())
    }

    /// Deletes a branch, also when no other one has its commits.
    pub fn delete_branch(&self, name: &str) -> Result<()> {
        let _held = self.hold()?;
        if branch(self.folder).as_deref() == Some(name) {
            return fail("Switch to another branch first");
        }
        Git::at(self.folder, ["branch", "-q", "-D", "--", name]).bytes().map(|_| ())
    }

    /// Gives a branch another name.
    pub fn rename_branch(&self, old: &str, new: &str) -> Result<()> {
        let _held = self.hold()?;
        Git::at(self.folder, ["branch", "-m", "--", old, new]).bytes().map(|_| ())
    }

    /// Makes the commits of this branch again on top of another one, and tells how many there were. When they clash,
    /// everything is as before.
    pub fn rebase(&self, onto: &str) -> Result<usize> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        self.nothing_open()?;
        let onto = self.known(&format!("refs/heads/{onto}"))?;
        let range = format!("{onto}..HEAD");
        spare(self.folder, "HEAD", &onto, "rebase")?;
        spare_each(self.folder, &range, "rebase")?;
        let count = Git::at(self.folder, ["rev-list", "--count", "--no-merges", &range]).text()?;
        let job = || {
            let done = self.rebase_steps(&onto);
            if done.is_err() && in_terminal(self.folder).is_some() {
                self.rebase_step(&["--abort"])?;
            }
            done
        };
        self.or_as_before(job).map(|()| count.trim().parse().unwrap_or(0))
    }

    /// Runs a rebase to its end, and puts files together at each commit that git cannot make by itself.
    fn rebase_steps(&self, onto: &str) -> Result<()> {
        let mut step = self.rebase_step(&["-q", onto])?;
        while in_terminal(self.folder).is_some() {
            let open = conflicts(self.folder);
            if open.is_empty() || !self.combine(open)?.is_empty() {
                return fail("The commits of both branches clash, so nothing was changed. Merge the branch instead");
            }
            // A commit that brings nothing any more is left out.
            let is_empty = Git::at(self.folder, ["diff", "--cached", "--quiet"]).works();
            if !is_empty {
                self.files.before_commit()?;
            }
            step = self.rebase_step(&[if is_empty { "--skip" } else { "--continue" }])?;
        }
        if step.status.success() { Ok(()) } else { Err(why(&step)) }
    }

    /// Runs a part of a rebase. It never opens an editor for a message.
    fn rebase_step(&self, args: &[&str]) -> Result<Output> {
        self.as_me(&["rebase"])?.args(args).env("GIT_EDITOR", "true").output()
    }

    /// Makes a tag on the last commit. With a message, it also holds who made it and when.
    pub fn tag(&self, name: &str, message: &str) -> Result<()> {
        let _held = self.hold()?;
        let git = if message.trim().is_empty() {
            Git::at(self.folder, ["tag", "--", name])
        } else {
            self.as_me(&["tag", "-a", "-m", message, "--", name])?
        };
        git.bytes().map(|_| ())
    }

    /// Deletes a tag on this computer.
    pub fn delete_tag(&self, name: &str) -> Result<()> {
        let _held = self.hold()?;
        Git::at(self.folder, ["tag", "-d", "--", name]).bytes().map(|_| ())
    }
}
