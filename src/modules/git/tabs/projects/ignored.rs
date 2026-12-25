//! Files that git ignores here and that a commit from elsewhere has. git writes over them without a word, and its
//! `--no-overwrite-ignore` does nothing in a merge of two sides, so whatever brings such a commit in looks first.
use super::vcs;
use crate::platform::git;
use anyhow::{Context, Result, bail};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

/// How many file names a message lists before it only counts the rest.
const NAMED: usize = 5;

/// Refuses what takes the files from `from` to `to` (commits, or trees) while it would replace a file that git ignores
/// here. One that holds the same as the file to come is no loss. `what` names the task in the message.
pub fn spare(p: &Path, from: &str, to: &str, what: &str) -> Result<()> {
    let root = git::toplevel(p).context("Not a git project")?;
    let args = ["diff", "--raw", "--no-abbrev", "--no-ext-diff", "--no-renames", "--diff-filter=d", "-z", from, to, "--"];
    let raw = git::run(&root, &args)?;
    let mut fields = raw.split('\0');
    let mut coming = vec![];
    // `:<old mode> <new mode> <old id> <new id> <letter>`, then the path.
    while let (Some(about), Some(path)) = (fields.next(), fields.next()) {
        coming.push((path, about.split(' ').nth(3)));
    }
    stop(&root, &coming, what)
}

/// [`spare`] for the commits of `range` that are made again one after the other. A file that one of them adds and a later
/// one deletes is on disk for a moment, so here its text does not matter.
pub fn spare_replayed(p: &Path, range: &str, what: &str) -> Result<()> {
    let root = git::toplevel(p).context("Not a git project")?;
    let names = git::run(&root, &["log", "--format=", "--name-only", "--no-ext-diff", "--no-renames", "-z", range, "--"])?;
    let coming: Vec<_> = names.split('\0').filter(|f| !f.is_empty()).map(|f| (f, None)).collect();
    stop(&root, &coming, what)
}

fn stop(root: &Path, coming: &[(&str, Option<&str>)], what: &str) -> Result<()> {
    let lost = replaced(root, coming)?;
    if lost.is_empty() {
        return Ok(());
    }
    let more = if lost.len() > NAMED { format!(" and {} more", lost.len() - NAMED) } else { String::new() };
    let names = lost[..lost.len().min(NAMED)].join(", ");
    bail!("The {what} would replace files that git ignores here: {names}{more}. Nothing was changed. Move or delete them, then try again")
}

/// The ignored files that writing `coming` would replace: each path with the id of its text, where one is known.
fn replaced(root: &Path, coming: &[(&str, Option<&str>)]) -> Result<Vec<String>> {
    let (mut files, mut folders, mut seen) = (BTreeMap::new(), vec![], HashSet::new());
    for (path, id) in coming {
        match in_the_way(root, path, &mut seen) {
            Some((at, true)) => folders.push(at),
            Some((at, false)) => drop(files.insert(at, id.filter(|_| at == *path))),
            None => {}
        }
    }
    let mut lost = ignored(root, files.keys().copied())?;
    let known: Vec<(&str, &str)> =
        lost.iter().filter_map(|f| files.get_key_value(f.as_str())).filter_map(|(f, id)| Some((*f, (*id)?))).collect();
    let same = unchanged(root, &known);
    lost.retain(|f| !same.contains(f.as_str()));
    if !folders.is_empty() {
        let args = ["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--"];
        let inside = git::run(root, &args.into_iter().chain(folders).collect::<Vec<_>>())?;
        lost.extend(inside.split('\0').filter(|f| !f.is_empty()).map(String::from));
    }
    Ok(lost)
}

/// What stands on disk where `file` goes, and whether that is a folder: something at its own place, or a file where one of
/// its folders has to be. The disk is asked, as only it knows whether `A.cfg` and `a.cfg` are one file here. `folders`
/// collects the ones that are there.
fn in_the_way<'a>(root: &Path, file: &'a str, folders: &mut HashSet<&'a str>) -> Option<(&'a str, bool)> {
    let is_folder = |path: &str| std::fs::symlink_metadata(root.join(path)).ok().map(|m| m.is_dir());
    for (at, _) in file.match_indices('/') {
        let above = &file[..at];
        if folders.contains(above) {
            continue;
        }
        if !is_folder(above)? {
            return Some((above, false));
        }
        folders.insert(above);
    }
    Some((file, is_folder(file)?))
}

/// Those of `files` that git ignores and does not keep.
fn ignored<'a>(root: &Path, files: impl Iterator<Item = &'a str>) -> Result<Vec<String>> {
    // `./` stops a name that starts with a colon from being read as one of git's patterns.
    let asked: Vec<u8> = files.flat_map(|f| b"./".iter().copied().chain(f.bytes()).chain([0])).collect();
    if asked.is_empty() {
        return Ok(vec![]);
    }
    // `check-ignore` refuses to run with literal names. It would take `[1].log` for kept when `1.log` is, so what git keeps
    // is asked apart.
    let mut c = git::command(root);
    let c = c.env("GIT_LITERAL_PATHSPECS", "0").args(["check-ignore", "--no-index", "-z", "--stdin"]);
    let said = git::output_with_input(c, &asked)?;
    match said.status.code() {
        Some(0) => {}
        // None of them.
        Some(1) => return Ok(vec![]),
        _ => bail!("{}", git::friendly(&String::from_utf8_lossy(&said.stderr))),
    }
    let kept = git::run(root, &["ls-files", "-z"])?;
    let kept: HashSet<&str> = kept.split('\0').collect();
    let found = String::from_utf8_lossy(&said.stdout);
    Ok(found.split('\0').filter_map(|f| f.strip_prefix("./")).filter(|f| !kept.contains(f)).map(String::from).collect())
}

/// Those of `files` whose text has the id beside them already. One that cannot be read counts as another text.
fn unchanged<'a>(root: &Path, files: &[(&'a str, &str)]) -> HashSet<&'a str> {
    // git reads one name from each line, and takes a quote for the start of an escaped one.
    let plain = |f: &str| !f.contains('\n') && !f.starts_with('"') && !vcs::is_link(&root.join(f));
    let asked: Vec<_> = files.iter().filter(|(f, _)| plain(f)).collect();
    if asked.is_empty() {
        return HashSet::new();
    }
    let names: String = asked.iter().map(|(f, _)| format!("{f}\n")).collect();
    let ids = git::run_with_input(root, &["hash-object", "--stdin-paths"], names.as_bytes()).unwrap_or_default();
    asked.iter().zip(ids.lines()).filter(|((_, id), now)| id == now).map(|((f, _), _)| *f).collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/ignored/tests.rs"]
mod tests;
