//! Putting the work of two people together, and what is left of it when that stops halfway.

use std::fs;
use std::path::Path;

use kiln_base::files::save_file;

use crate::folder::git_dir;
use crate::history::{Commit, log};
use crate::ignored::spare;
use crate::repo::{Repo, fail, in_terminal};
use crate::run::{Error, Git, Result, why};

/// What `merge_text` writes where both sides changed the same lines.
pub enum OnClash<'a> {
    /// Both, between marks that name mine, the common version and theirs.
    Mark([&'a str; 3]),
    KeepMine,
}

/// Puts two versions of a text together with git, and tells whether nothing clashed. Unlike `kiln_base::diff::merge`,
/// this gives a text even when they do clash.
pub fn merge_text(base: &[u8], mine: &[u8], theirs: &[u8], clash: OnClash) -> Result<(Vec<u8>, bool)> {
    let failed = |e: std::io::Error| Error::Failed(e.to_string());
    let folder = tempfile::tempdir().map_err(failed)?;
    let mut git = Git::new(["merge-file", "-p"]);
    git = match clash {
        OnClash::Mark(names) => git.args(names.iter().flat_map(|name| ["-L", *name])),
        OnClash::KeepMine => git.args(["--ours"]),
    };
    for (name, text) in [("mine", mine), ("base", base), ("theirs", theirs)] {
        let file = folder.path().join(name);
        fs::write(&file, text).map_err(failed)?;
        git = git.args([file]);
    }
    let output = git.output()?;
    match output.status.code() {
        Some(0) => Ok((output.stdout, true)),
        // How many places clash. git fails with 128 and more.
        Some(1..128) => Ok((output.stdout, false)),
        _ => Err(why(&output)),
    }
}

/// The files in a folder that two people changed in ways git cannot put together.
pub fn conflicts(folder: &Path) -> Vec<String> {
    let raw = Git::at(folder, ["diff", "--name-only", "--relative", "--diff-filter=U", "-z"]).text().unwrap_or_default();
    let mut files: Vec<String> = raw.split_terminator('\0').map(String::from).collect();
    files.dedup();
    files
}

/// Tells whether git waits for the end of a merge, a revert, a copied commit, a rebase or a search.
pub fn busy(folder: &Path) -> bool {
    let signs = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "BISECT_LOG"];
    git_dir(folder).is_ok_and(|git| signs.iter().any(|sign| git.join(sign).exists()))
}

/// Makes git forget a merge, a revert or a copied commit that is finished or given up. The files stay as they are.
pub fn clear_busy(folder: &Path) -> Result<()> {
    let git = git_dir(folder)?;
    for file in ["MERGE_HEAD", "MERGE_MSG", "MERGE_MODE", "AUTO_MERGE", "CHERRY_PICK_HEAD", "REVERT_HEAD"] {
        let _ = fs::remove_file(git.join(file));
    }
    let _ = fs::remove_dir_all(git.join("sequencer"));
    Ok(())
}

/// What a merge or a pull did.
#[derive(Clone, Debug, PartialEq)]
pub enum Merged {
    /// There was nothing new.
    UpToDate,
    /// The new commits are here, the newest first. `combined` are the files that both sides changed and Kiln put together.
    Done { commits: Vec<Commit>, combined: Vec<String> },
    /// The merge waits: both sides changed something in these files, and the user chooses.
    Clashes(Vec<String>),
    /// Nothing was done, because these files have to be committed first.
    CommitFirst(Vec<String>),
}

/// One of the two versions of a file that clashes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// Of a merge, the own version. Where stored work is put back, the newer one, which is committed.
    Mine,
    /// Of a merge, the other version. Where stored work is put back, the stored one.
    Theirs,
}

/// A version that git keeps, such as `HEAD:./path` or `:2:./path`, as it would be on the disk. None when it is not there.
pub(crate) fn stored(folder: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    if !Git::at(folder, ["cat-file", "-e", name]).works() {
        return Ok(None);
    }
    Git::at(folder, ["cat-file", "--filters", name]).bytes().map(Some)
}

/// Whether a text still has the marks of a clash. A line of only `=======` can also underline a title, so it does not count.
pub fn has_marks(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("<<<<<<< ") || line.starts_with(">>>>>>> "))
}

/// The common version, mine and theirs of a file that clashes. Each is None where the file did not exist.
type Versions = [Option<Vec<u8>>; 3];

impl Repo<'_> {
    /// Merges a branch into this one.
    pub fn merge(&self, branch: &str) -> Result<Merged> {
        let _held = self.hold()?;
        let theirs = self.known(&format!("refs/heads/{branch}"))?;
        self.bring(&theirs, "merge", &format!("Merge branch '{branch}'"))
    }

    /// Brings the commits up to `theirs` into this branch, with a merge when both sides have new ones.
    pub(crate) fn bring(&self, theirs: &str, what: &str, message: &str) -> Result<Merged> {
        let is_in = |old: &str, new: &str| Git::at(self.folder, ["merge-base", "--is-ancestor", old, new]).works();
        self.ready()?;
        self.has_started()?;
        if is_in(theirs, "HEAD") {
            return Ok(Merged::UpToDate);
        }
        let open = self.uncommitted()?;
        if !open.is_empty() {
            return Ok(Merged::CommitFirst(open));
        }
        let commits = log(self.folder, &[&format!("HEAD..{theirs}")])?;
        if is_in("HEAD", theirs) {
            spare(self.folder, "HEAD", theirs, what)?;
            self.files.before_change()?;
            Git::at(self.folder, ["merge", "--ff-only", "-q", theirs]).bytes()?;
            return Ok(Merged::Done { commits, combined: vec![] });
        }
        self.whole_only()?;
        self.author()?;
        // Without a common commit git refuses the merge, and says so.
        if let Some(base) = Git::at(self.folder, ["merge-base", "HEAD", theirs]).line() {
            spare(self.folder, &base, theirs, what)?;
        }
        self.files.before_change()?;
        let started = self.as_me(&["merge", "--no-commit", "--no-ff", "-q", theirs])?.output()?;
        if !started.status.success() && !busy(self.folder) {
            return fail(format!("The {what} could not start. Nothing was changed ({})", why(&started)));
        }
        let mut combined = conflicts(self.folder);
        let left = self.combine(combined.clone())?;
        if !left.is_empty() {
            return Ok(Merged::Clashes(left));
        }
        combined.retain(|file| self.folder.join(file).exists());
        self.commit_merge(message)?;
        Ok(Merged::Done { commits, combined })
    }

    /// Puts together what a merge from another program left. Only files that nobody wrote since it stopped: one that is being
    /// fixed by hand is never written over. Gives those that are left for the user.
    pub fn combine_waiting(&self) -> Result<Vec<String>> {
        let _held = self.hold()?;
        let time = |file: &Path| fs::metadata(file).and_then(|about| about.modified()).ok();
        let stopped = time(&git_dir(self.folder)?.join("MERGE_HEAD"));
        let open = conflicts(self.folder).into_iter();
        self.combine(open.filter(|file| stopped.is_some() && time(&self.folder.join(file)) <= stopped).collect())?;
        Ok(conflicts(self.folder))
    }

    /// Puts together files that clash, as git left them. Gives those that are left for the user. A text
    /// gets git's marks at each clash. A type that `Files` knows never does, because nothing could open it then: it stays as
    /// in mine until the user chooses.
    pub(crate) fn combine(&self, files: Vec<String>) -> Result<Vec<String>> {
        let mut left = vec![];
        for file in files {
            let versions = self.versions(&file)?;
            let [base, Some(mine), Some(theirs)] = &versions else {
                left.push(file);
                continue;
            };
            let at = self.folder.join(&file);
            if at.is_symlink() {
                left.push(file);
                continue;
            }
            let mut told = vec![];
            let (bytes, is_done) = match self.files.merge(&file, base.as_deref(), mine, theirs) {
                Some(made) if made.clashes.is_empty() => {
                    told = made.told;
                    (made.bytes, true)
                }
                Some(_) => (mine.clone(), false),
                None => match merge_as_text(base.as_deref(), mine, theirs, OnClash::Mark(self.marks())) {
                    Some(made) => made,
                    None => (mine.clone(), false),
                },
            };
            save_file(&at, bytes).map_err(|why| Error::Failed(format!("{file}: {why}")))?;
            if !told.is_empty() {
                self.files.tell(&file, &told);
            }
            if is_done { self.settle(&file)? } else { left.push(file) }
        }
        Ok(left)
    }

    /// What clashes in a file, in words. Empty for a type that `Files` does not know.
    pub fn clashes_in(&self, file: &str) -> Result<Vec<String>> {
        let [base, Some(mine), Some(theirs)] = self.versions(file)? else { return Ok(vec![]) };
        Ok(self.files.merge(file, base.as_deref(), &mine, &theirs).map(|made| made.clashes).unwrap_or_default())
    }

    /// Settles a file that clashes with one of its versions. What only the other one changed stays in it, where that is
    /// possible. The other version, and what is on the disk now, get a safety copy.
    pub fn choose(&self, file: &str, side: Side) -> Result<()> {
        let _held = self.hold()?;
        self.is_open(file)?;
        if self.is_submodule(file)? {
            return fail(format!("{file} is a repository of its own. Switch it to the commit you want, then mark it as fixed"));
        }
        let [base, mine, theirs] = self.versions(file)?;
        let (chosen, other) = if side == Side::Mine { (mine, theirs) } else { (theirs, mine) };
        let at = self.folder.join(file);
        if at.is_symlink() && chosen.is_some() {
            let side = if side == Side::Mine { "--ours" } else { "--theirs" };
            Git::at(self.folder, ["checkout", side, "--", file]).bytes()?;
            return self.settle(file);
        }
        self.keep_all(&[file.into()])?;
        if let Some(other) = &other {
            self.files.keep(file, other)?;
        }
        let Some(chosen) = chosen else {
            if at.is_file() || at.is_symlink() {
                fs::remove_file(&at).map_err(|why| Error::Failed(format!("{file}: {why}")))?;
            }
            return Git::at(self.folder, ["rm", "--cached", "-q", "--ignore-unmatch", "--", file]).bytes().map(|_| ());
        };
        let mut told = vec![];
        let both = other.and_then(|other| match self.files.merge(file, base.as_deref(), &chosen, &other) {
            Some(made) => {
                told = made.told;
                Some(made.bytes)
            }
            None => merge_as_text(base.as_deref(), &chosen, &other, OnClash::KeepMine).map(|(bytes, _)| bytes),
        });
        save_file(&at, both.unwrap_or(chosen)).map_err(|why| Error::Failed(format!("{file}: {why}")))?;
        if !told.is_empty() {
            self.files.tell(file, &told);
        }
        self.settle(file)
    }

    /// Settles a file that clashes as it is on the disk, after the user fixed it by hand.
    pub fn is_fixed(&self, file: &str) -> Result<()> {
        let _held = self.hold()?;
        self.is_open(file)?;
        if fs::read(self.folder.join(file)).is_ok_and(|bytes| has_marks(&String::from_utf8_lossy(&bytes))) {
            return fail(format!("{file} still has the marks of a clash. Choose what to keep at each one first"));
        }
        self.settle(file)
    }

    /// Refuses a file that does not clash: git has no versions of it, which would look as if both had deleted it.
    fn is_open(&self, file: &str) -> Result<()> {
        if conflicts(self.folder).iter().any(|open| open == file) {
            return Ok(());
        }
        fail(format!("{file} does not clash any more. Nothing was changed"))
    }

    /// Whether a path that clashes is a submodule: git keeps the name of a commit for it, and no contents.
    fn is_submodule(&self, file: &str) -> Result<bool> {
        let list = Git::at(self.folder, ["ls-files", "--unmerged", "-z", "--", file]).text()?;
        Ok(list.split('\0').any(|entry| entry.starts_with("160000")))
    }

    /// Tells git that a file is settled.
    fn settle(&self, file: &str) -> Result<()> {
        Git::at(self.folder, ["add", "-A", "--", file]).bytes().map(|_| ())
    }

    /// The three versions of a file that clashes.
    fn versions(&self, file: &str) -> Result<Versions> {
        let version = |n: usize| stored(self.folder, &format!(":{n}:./{file}"));
        Ok([version(1)?, version(2)?, version(3)?])
    }

    /// The names in the marks of a clash. Where stored work is put back, `mine` is the newer commit, so other names say which
    /// is which.
    fn marks(&self) -> [&'static str; 3] {
        if in_merge(self.folder) { ["yours", "before both", "theirs"] } else { ["newer", "before both", "stored"] }
    }
}

/// Puts two versions together as text, and tells whether nothing clashed. None when one is not a text.
fn merge_as_text(base: Option<&[u8]>, mine: &[u8], theirs: &[u8], clash: OnClash) -> Option<(Vec<u8>, bool)> {
    let base = base.unwrap_or_default();
    let is_text = |bytes: &[u8]| !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok();
    [base, mine, theirs].into_iter().all(is_text).then(|| merge_text(base, mine, theirs, clash).ok()).flatten()
}

/// Tells whether a merge waits for the user, and not a rebase or a search from a terminal.
pub fn in_merge(folder: &Path) -> bool {
    in_terminal(folder).is_none() && busy(folder)
}
