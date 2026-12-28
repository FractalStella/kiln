//! Putting the work of two people together, and what is left of it when that stops halfway.

use std::fs;
use std::path::Path;

use crate::folder::git_dir;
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
