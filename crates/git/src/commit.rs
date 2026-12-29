//! Making commits: exactly the files that the user ticked.

use std::collections::BTreeSet;
use std::fs;

use tempfile::TempPath;

use crate::folder::{git_dir, prefix, toplevel};
use crate::history::{commit_id, has_commits, parents};
use crate::merge::{busy, conflicts};
use crate::repo::{Repo, fail, in_terminal, zeros};
use crate::run::{Error, Git, Result};

impl Repo<'_> {
    /// Commits these files and gives the name of the commit. Everything else stays as it is. Files are named as `status`
    /// lists them.
    pub fn commit(&self, files: &[&str], message: &str) -> Result<String> {
        let _held = self.hold()?;
        self.ready()?;
        if message.trim().is_empty() {
            return fail("A commit needs a message");
        }
        self.author()?;
        self.stage_only(files)?;
        self.commit_staged(message, &[])
    }

    /// Puts these files into the last commit too, and gives its new name. An empty message keeps the one it has.
    pub fn amend(&self, files: &[&str], message: &str) -> Result<String> {
        let _held = self.hold()?;
        self.ready()?;
        if !has_commits(self.folder) {
            return fail("There is no commit to change yet");
        }
        self.last_is_ours()?;
        self.author()?;
        self.stage_only(files)?;
        self.files.before_commit()?;
        let message = if message.trim().is_empty() { vec!["--no-edit"] } else { vec!["-m", message] };
        self.run_commit(&[&["--amend", "--allow-empty"][..], &message].concat())
    }

    /// Commits what is staged.
    pub(crate) fn commit_staged(&self, message: &str, extra: &[&str]) -> Result<String> {
        let may_be_empty = extra.contains(&"--allow-empty");
        // This works when nothing is staged.
        if !may_be_empty && Git::at(self.folder, ["diff", "--cached", "--quiet", "--", "."]).works() {
            return fail("There is nothing to commit");
        }
        self.files.before_commit()?;
        self.run_commit(&[extra, &["-m", message]].concat())
    }

    /// Runs `git commit`. In a larger repository it takes only what is staged in the project's folder: what is staged
    /// elsewhere stays staged.
    fn run_commit(&self, args: &[&str]) -> Result<String> {
        // Keeps the lines of the message that start with #.
        // With `--amend`, git keeps the author of the last commit.
        let mut git = self.as_me(&["commit", "-q", "--cleanup=whitespace"])?.args(args);
        let index = self.own_index()?;
        if let Some(index) = &index {
            git = git.env("GIT_INDEX_FILE", index);
        }
        git.bytes()?;
        commit_id(self.folder, "HEAD").ok_or_else(|| Error::Failed("git made no commit".into()))
    }

    /// Stages exactly these files. Files that changed since the list was shown stay out.
    fn stage_only(&self, files: &[&str]) -> Result<()> {
        let mut wanted: BTreeSet<String> = files.iter().map(|file| file.to_string()).collect();
        // Both names of a renamed file go together.
        let renamed = self.status()?.changes.into_iter().filter(|change| wanted.contains(&change.path));
        let old: Vec<_> = renamed.filter_map(|change| change.from).collect();
        wanted.extend(old);
        let (mut out, mut add) = (vec![], vec![]);
        for change in self.changes()? {
            if !wanted.contains(&change.path) {
                out.extend(change.staged.map(|_| change.path));
            } else if change.unstaged.is_some() {
                add.push(change.path);
            }
        }
        self.unstage(&out)?;
        if !add.is_empty() {
            // `-A` stages a deleted file as deleted.
            let git = Git::at(self.folder, ["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"]);
            git.input(zeros(add)).bytes()?;
        }
        Ok(())
    }

    /// Takes files out of the next commit. On the disk they stay as they are.
    pub(crate) fn unstage(&self, files: &[String]) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        let git = if has_commits(self.folder) {
            Git::at(self.folder, ["reset", "-q", "HEAD"])
        } else {
            Git::at(self.folder, ["rm", "--cached", "-q", "--ignore-unmatch"])
        };
        git.args(["--pathspec-from-file=-", "--pathspec-file-nul"]).input(zeros(files)).bytes().map(|_| ())
    }

    /// A copy of git's list of staged files in which only the project's folder of a larger repository has changes. None
    /// when that is so already. `git commit --only` is no help: it takes files from the disk, and would commit one that is
    /// staged to leave the repository and stays in the folder.
    fn own_index(&self) -> Result<Option<TempPath>> {
        let prefix = prefix(self.folder)?;
        if prefix.is_empty() {
            return Ok(None);
        }
        if busy(self.folder) {
            // The commit that ends a merge holds what it brought to every folder.
            let top = toplevel(self.folder).unwrap_or_default();
            return fail(format!("A merge is not finished in {}. Open that folder as a project, or use a terminal", top.display()));
        }
        let list = ["diff", "--cached", "--raw", "--no-abbrev", "--no-renames", "--no-relative", "--ignore-submodules=none", "-z"];
        let staged = Git::at(self.folder, list).bytes()?;
        let mut before = vec![];
        let mut parts = staged.split(|byte| *byte == 0);
        // Each is `:old-mode new-mode old-id new-id letter`, then the path from the top of the repository.
        while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
            let about = String::from_utf8_lossy(about);
            let words: Vec<_> = about.trim_start_matches(':').split(' ').collect();
            let [mode, _, id, _, _] = words[..] else { return fail("git gave a list that Kiln cannot read") };
            if !path.starts_with(prefix.as_bytes()) {
                before.extend(format!("{mode} {id}\t").bytes().chain(path.iter().copied()).chain([0]));
            }
        }
        if before.is_empty() {
            return Ok(None);
        }
        let folder = git_dir(self.folder)?;
        let failed = |why: std::io::Error| Error::Failed(why.to_string());
        let index = tempfile::Builder::new().prefix("kiln-index-").tempfile_in(&folder).map_err(failed)?.into_temp_path();
        fs::copy(folder.join("index"), &index).map_err(failed)?;
        Git::at(self.folder, ["update-index", "-z", "--index-info"]).env("GIT_INDEX_FILE", &index).input(before).bytes()?;
        Ok(Some(index))
    }

    /// Refuses to change the last commit when it holds more than this project.
    fn last_is_ours(&self) -> Result<()> {
        let prefix = prefix(self.folder)?;
        if prefix.is_empty() {
            return Ok(());
        }
        if parents(self.folder, "HEAD")?.len() > 1 {
            return fail("The last commit is a merge, so it cannot be changed here. Make a new commit instead");
        }
        let list = ["diff-tree", "-r", "--root", "--no-commit-id", "--name-only", "--no-renames", "--no-relative", "-z", "HEAD"];
        if !Git::at(self.folder, list).text()?.split_terminator('\0').all(|file| file.starts_with(&prefix)) {
            return fail(
                "The last commit also changes files outside this project, so it cannot be changed here. Make a new commit instead",
            );
        }
        Ok(())
    }

    /// Ends a merge with a commit. What changed since in the files of the merge goes with it.
    pub fn finish_merge(&self, message: &str) -> Result<String> {
        let _held = self.hold()?;
        self.whole_only()?;
        if let Some(name) = in_terminal(self.folder) {
            return fail(format!("A git {name} is not finished. End it in a terminal first"));
        }
        if !busy(self.folder) {
            return fail("No merge is waiting any more");
        }
        if !conflicts(self.folder).is_empty() {
            return fail("Choose a version of every file that both sides changed first");
        }
        let fixed = self.changes()?.into_iter().filter(|change| change.staged.is_some() && change.unstaged.is_some());
        let fixed: Vec<_> = fixed.map(|change| change.path).collect();
        if !fixed.is_empty() {
            let git = Git::at(self.folder, ["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"]);
            git.input(zeros(fixed)).bytes()?;
        }
        self.commit_merge(message)
    }

    /// Commits a merge in which nothing clashes any more.
    pub(crate) fn commit_merge(&self, message: &str) -> Result<String> {
        let id = self.commit_staged(message, &["--allow-empty"])?;
        crate::merge::clear_busy(self.folder)?;
        Ok(id)
    }
}
