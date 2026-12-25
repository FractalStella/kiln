//! A game or an add-on that brings a git history of its own into a folder that git keeps already. Git cannot follow one
//! repository inside another (it stores a link, which is empty on other computers), so Kiln asks what to do with it
//! (`ui::histories`).
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// What the old history's folder is called after [`Choice::Fresh`]. Named back to `.git`, it works again.
pub const ASIDE: &str = ".git-before-kiln";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    /// It stays a repository of its own, and the one around it skips the folder.
    Keep,
    /// The one around it tracks the files, and the old history is put aside.
    Fresh,
}

/// The folders in `game` whose history would sit inside another one once the game is a part of `project`: the game itself,
/// unless it is the whole project, and add-ons that were cloned into it. Also asked where git does not keep the project
/// yet, since it may later.
pub fn inside(game: &Path, project: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    look(game, &mut found);
    found.retain(|f| f != project && !is_submodule(f, &[game, project]));
    found
}

/// Whether the repository of one of `around` follows `folder` itself: its `.git` is a file that names a place in there. The
/// file of a worktree, or of a history kept elsewhere, names another.
fn is_submodule(folder: &Path, around: &[&Path]) -> bool {
    let Ok(text) = std::fs::read_to_string(folder.join(".git")) else { return false };
    let Some(place) = text.strip_prefix("gitdir:").and_then(|to| folder.join(to.trim()).canonicalize().ok()) else { return false };
    around.iter().any(|a| a.join(".git").canonicalize().is_ok_and(|git| place.starts_with(git)))
}

fn look(folder: &Path, found: &mut Vec<PathBuf>) {
    if folder.join(".git").exists() {
        found.push(folder.to_path_buf());
    }
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        // A link is not followed: it can lead back up.
        if entry.file_type().is_ok_and(|t| t.is_dir()) && !entry.file_name().to_string_lossy().starts_with('.') {
            look(&entry.path(), found);
        }
    }
}

/// Does it, once the game is where it stays.
pub fn settle(game: &Path, project: &Path, choice: Choice) -> Result<()> {
    let found = inside(game, project);
    for folder in &found {
        match choice {
            Choice::Fresh => put_aside(folder)?,
            // What a kept folder holds is its own matter.
            Choice::Keep if found.iter().any(|f| f != game && f != folder && folder.starts_with(f)) => {}
            Choice::Keep => skip(if folder == game { project } else { game }, folder)?,
        }
    }
    Ok(())
}

fn put_aside(folder: &Path) -> Result<()> {
    let mut aside = folder.join(ASIDE);
    let mut n = 2;
    while aside.exists() {
        aside = folder.join(format!("{ASIDE}-{n}"));
        n += 1;
    }
    std::fs::rename(folder.join(".git"), &aside)
        .with_context(|| format!("The old history in {} could not be put aside", folder.display()))?;
    // It keeps itself out of the new history.
    if aside.is_dir() {
        std::fs::write(aside.join(".gitignore"), "*\n")?;
    }
    Ok(())
}

/// Has the repository around `folder` skip it, with a line in the `.gitignore` of `around`.
fn skip(around: &Path, folder: &Path) -> Result<()> {
    let path = folder.strip_prefix(around)?.to_string_lossy().replace('\\', "/");
    let mut line = String::from("/");
    for c in path.chars() {
        if matches!(c, '*' | '?' | '[') {
            line.push('\\');
        }
        line.push(c);
    }
    line.push('/');
    let file = around.join(".gitignore");
    let mut text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("{} could not be read", file.display())),
    };
    if text.lines().any(|l| l == line) {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text += &format!("{line}\n");
    crate::util::files::save_file(&file, text).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))
}

#[cfg(test)]
#[path = "../../tests/unit/project/histories/tests.rs"]
mod tests;
