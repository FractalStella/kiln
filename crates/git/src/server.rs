//! The server that a project is shared through. git calls it `origin`.

use crate::folder::{branch, remote_url};
use crate::history::commit_id;
use crate::merge::Merged;
use crate::repo::{Repo, fail};
use crate::run::{Error, Git, Result, why};

impl Repo<'_> {
    /// Asks the server for its new commits. No file changes.
    pub fn fetch(&self) -> Result<()> {
        if remote_url(self.folder, "origin").is_none() {
            return fail("This project is not on a server yet");
        }
        Git::at(self.folder, ["fetch", "-q", "origin"]).bytes().map(|_| ())
    }

    /// Gets the new commits of the server into this branch.
    pub fn pull(&self) -> Result<Merged> {
        let _held = self.hold()?;
        // Before the server is asked, which can take long.
        self.ready()?;
        self.fetch()?;
        let branch = self.on_branch()?;
        let theirs = commit_id(self.folder, "@{upstream}").or_else(|| commit_id(self.folder, &format!("refs/remotes/origin/{branch}")));
        let missing = || Error::Failed(format!("The branch {branch} is not on the server yet. Push it first"));
        self.bring(&theirs.ok_or_else(missing)?, "pull", "Merge remote changes")
    }

    /// Sends the commits of this branch to the server.
    pub fn push(&self) -> Result<()> {
        let _held = self.hold()?;
        if remote_url(self.folder, "origin").is_none() {
            return fail("This project is not on a server yet");
        }
        let branch = self.on_branch()?;
        if let Some(message) = self.files.before_push()? {
            self.ready()?;
            self.files.before_commit()?;
            // What the user staged is not part of it.
            self.as_me(&["commit", "-q", "-m", &message, "--only", "--"])?.args(self.files.own_folders()).bytes()?;
        }
        let both = format!("refs/heads/{branch}:refs/heads/{branch}");
        let output = Git::at(self.folder, ["push", "--porcelain", "-u", "origin", &both]).output()?;
        if output.status.success() {
            return Ok(());
        }
        // Each refused branch is `!`, the two names, and `[rejected] (reason)`, with tabs between.
        let said = String::from_utf8_lossy(&output.stdout);
        let refused = said.lines().find(|line| line.starts_with('!')).map(|line| line.rsplit('\t').next().unwrap_or_default());
        match refused {
            // The newest commit of the server was on this branch once: it was replaced here, and nobody else pushed.
            Some(why) if why.contains("non-fast-forward") && self.was_here(&branch) => {
                fail("Commits that you pushed before were changed here. Pull to have both, or push with --force-with-lease in a terminal")
            }
            Some(why) if why.contains("[rejected]") => fail("Your team pushed first. Pull, then push again"),
            Some(why) => fail(format!("The server refused the push, so your commits are not shared yet: {why}")),
            None => Err(why(&output)),
        }
    }

    /// Gives the project a server, and sends it this branch.
    pub fn publish(&self, address: &str) -> Result<()> {
        self.whole_only()?;
        self.on_branch()?;
        self.has_started()?;
        // Not held here: the push does that itself.
        Git::at(self.folder, ["remote", "add", "--", "origin", address]).bytes()?;
        self.push()
    }

    /// The branch, for a job that needs one.
    pub(crate) fn on_branch(&self) -> Result<String> {
        branch(self.folder).ok_or_else(|| Error::Failed("Switch to a branch first".into()))
    }

    /// Whether the commit that the server has for a branch was the newest one of the branch here at some time.
    fn was_here(&self, branch: &str) -> bool {
        let Some(theirs) = commit_id(self.folder, &format!("refs/remotes/origin/{branch}")) else { return false };
        let once = Git::at(self.folder, ["log", "-g", "--format=%H", &format!("refs/heads/{branch}"), "--"]).text();
        once.is_ok_and(|ids| ids.lines().any(|id| id == theirs))
    }
}
