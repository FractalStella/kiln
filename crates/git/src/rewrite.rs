//! Changing commits that were made before: another message, another order, two in one, or one left out.

use std::path::Path;

use crate::history::commit_id;
use crate::ignored::spare_each;
use crate::merge::{clear_busy, conflicts};
use crate::repo::{Repo, fail};
use crate::run::{Error, Git, Result};

/// What becomes of a commit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Keep,
    /// The message of the step is its new one.
    Rename,
    /// It becomes one with the commit before it.
    Join,
    Drop,
}

/// A commit in the list to change.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub id: String,
    pub message: String,
    pub action: Action,
}

/// The newest commits that can be changed, the oldest first: at most `most`, and only those after the last merge.
pub fn steps(folder: &Path, most: usize) -> Result<Vec<Step>> {
    let git = Git::at(folder, ["log", "--first-parent", "-n", &most.to_string(), "--format=%H%x1f%P%x1f%B%x1e", "HEAD"]);
    let raw = git.text()?;
    let mut steps = vec![];
    for record in raw.split_terminator('\x1e') {
        let mut parts = record.trim_start().splitn(3, '\x1f');
        let (Some(id), Some(parents), Some(message)) = (parts.next(), parts.next(), parts.next()) else { break };
        // The first commit has no parent, and a merge has two.
        if parents.split_whitespace().count() != 1 {
            break;
        }
        steps.push(Step { id: id.into(), message: message.trim_end().into(), action: Action::Keep });
    }
    steps.reverse();
    Ok(steps)
}

impl Repo<'_> {
    /// Makes the newest commits again as `steps` says, the oldest first. The branch moves only at the end, so when
    /// something clashes everything is as before.
    pub fn rewrite(&self, steps: &[Step]) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        self.nothing_open()?;
        self.author()?;
        let branch = self.on_branch()?;
        let now = self::steps(self.folder, steps.len())?;
        let sorted = |steps: &[Step]| {
            let mut ids: Vec<_> = steps.iter().map(|step| step.id.clone()).collect();
            ids.sort();
            ids
        };
        let Some(oldest) = now.first().filter(|_| sorted(steps) == sorted(&now)) else {
            return fail("The branch changed since this list was made. Open it again");
        };
        let base = self.known(&format!("{}^", oldest.id))?;
        spare_each(self.folder, &format!("{base}..HEAD"), "change")?;
        self.or_as_before(|| {
            Git::at(self.folder, ["switch", "-q", "--detach", &base]).bytes()?;
            let done = steps.iter().try_for_each(|step| self.make_again(step, &base));
            if done.is_err() {
                clear_busy(self.folder)?;
                Git::at(self.folder, ["reset", "-q", "--hard"]).bytes()?;
                Git::at(self.folder, ["switch", "-q", &branch]).bytes()?;
                return done;
            }
            Git::at(self.folder, ["switch", "-q", "-C", &branch]).bytes().map(|_| ())
        })
    }

    /// Makes one commit again, on top of those before it.
    fn make_again(&self, step: &Step, base: &str) -> Result<()> {
        if step.action == Action::Drop {
            return Ok(());
        }
        let picked = self.as_me(&["cherry-pick", "--no-commit", "--allow-empty", &step.id])?.bytes();
        let open = conflicts(self.folder);
        if (picked.is_err() && open.is_empty()) || !self.combine(open)?.is_empty() {
            let subject = step.message.lines().next().unwrap_or_default();
            return fail(format!("“{subject}” clashes with the other changes. Nothing was changed"));
        }
        // git would refuse `--amend` while it thinks that a copy goes on.
        clear_busy(self.folder)?;
        // A commit that is left out can have brought something that this one needs.
        self.files.before_commit()?;
        let whole = |id: &str| Git::at(self.folder, ["log", "-1", "--format=%B", id]).text();
        let mut git = self.as_me(&["commit", "-q", "--allow-empty", "--cleanup=whitespace"])?;
        let message = if step.action == Action::Join {
            if commit_id(self.folder, "HEAD").as_deref() == Some(base) {
                return fail("There is no commit before the oldest one to join it with. Nothing was changed");
            }
            git = git.args(["--amend"]);
            format!("{}\n\n{}", whole("HEAD")?.trim_end(), whole(&step.id)?.trim_end())
        } else {
            // The commit keeps its author and date.
            let about = Git::at(self.folder, ["log", "-1", "--format=%an%x1f%ae%x1f%ad", "--date=raw", &step.id]).text()?;
            let parts: Vec<_> = about.trim_end().split('\x1f').collect();
            let [name, email, date] = parts[..] else { return Err(Error::Failed("git gave a commit without an author".into())) };
            git = git.env("GIT_AUTHOR_NAME", name).env("GIT_AUTHOR_EMAIL", email).env("GIT_AUTHOR_DATE", date);
            if step.action == Action::Rename { step.message.trim_end().into() } else { whole(&step.id)?.trim_end().to_string() }
        };
        if message.is_empty() {
            return fail("A commit needs a message. Nothing was changed");
        }
        git.args(["-m", &message]).bytes().map(|_| ())
    }
}
