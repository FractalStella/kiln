//! Files that git ignores here and that a commit from elsewhere has. git writes over them without a word, and its
//! `--no-overwrite-ignore` does nothing in a merge of two sides, so whatever brings such a commit in looks first.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use crate::folder::toplevel;
use crate::repo::{fail, zeros};
use crate::run::{Error, Git, Result, why};

/// How many files a message names before it only counts the rest.
const NAMED: usize = 5;

/// A file that a commit brings: its path, and the id of its text where that matters.
type Coming<'a> = (&'a str, Option<&'a str>);

/// Refuses to take the files from one commit to another when that would replace a file that git ignores here. One that
/// holds the same as the file to come is no loss. `what` names the job in the message.
pub(crate) fn spare(folder: &Path, from: &str, to: &str, what: &str) -> Result<()> {
    let top = top(folder)?;
    let args = ["diff", "--raw", "--no-abbrev", "--no-ext-diff", "--no-renames", "--diff-filter=d", "-z", from, to, "--"];
    let raw = Git::at(&top, args).text()?;
    let mut parts = raw.split('\0');
    let mut coming = vec![];
    // `:old-mode new-mode old-id new-id letter`, then the path.
    while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
        coming.push((path, about.split(' ').nth(3)));
    }
    refuse(&top, &coming, what)
}

/// The same for commits that are made again one after the other. A file that one adds and a later one deletes is on the disk
/// for a moment, so its text does not matter.
pub(crate) fn spare_each(folder: &Path, range: &str, what: &str) -> Result<()> {
    let top = top(folder)?;
    let names = Git::at(&top, ["log", "--format=", "--name-only", "--no-ext-diff", "--no-renames", "-z", range, "--"]).text()?;
    let coming: Vec<Coming> = names.split('\0').filter(|file| !file.is_empty()).map(|file| (file, None)).collect();
    refuse(&top, &coming, what)
}

/// The top folder: git names the files of a commit from there.
fn top(folder: &Path) -> Result<std::path::PathBuf> {
    toplevel(folder).ok_or_else(|| Error::Failed("This folder is not in git".into()))
}

/// Refuses when a file is lost.
fn refuse(top: &Path, coming: &[Coming], what: &str) -> Result<()> {
    let lost = lost(top, coming)?;
    if lost.is_empty() {
        return Ok(());
    }
    let more = if lost.len() > NAMED { format!(" and {} more", lost.len() - NAMED) } else { String::new() };
    let names = lost[..lost.len().min(NAMED)].join(", ");
    fail(format!(
        "The {what} would replace files that git ignores here: {names}{more}. Nothing was changed. Move or delete them, then try again"
    ))
}

/// The ignored files that `coming` would replace.
fn lost(top: &Path, coming: &[Coming]) -> Result<Vec<String>> {
    let (mut files, mut folders, mut seen) = (BTreeMap::new(), vec![], HashSet::new());
    for (path, id) in coming {
        match in_the_way(top, path, &mut seen) {
            Some((at, true)) => folders.push(at),
            Some((at, false)) => {
                files.insert(at, id.filter(|_| at == *path));
            }
            None => {}
        }
    }
    let mut lost = ignored(top, files.keys().copied())?;
    let known = lost.iter().filter_map(|file| files.get_key_value(file.as_str())).filter_map(|(file, id)| Some((*file, (*id)?)));
    let same = same_text(top, &known.collect::<Vec<_>>());
    lost.retain(|file| !same.contains(file.as_str()));
    if !folders.is_empty() {
        let list = Git::at(top, ["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--"]).args(folders);
        lost.extend(list.text()?.split_terminator('\0').map(String::from));
    }
    Ok(lost)
}

/// What stands on the disk where `file` goes, and whether that is a folder: something at its own place, or a file where one
/// of its folders has to be. The disk is asked, because only it knows whether `A.cfg` and `a.cfg` are one file here.
/// `folders` collects those that are there.
fn in_the_way<'a>(top: &Path, file: &'a str, folders: &mut HashSet<&'a str>) -> Option<(&'a str, bool)> {
    let is_folder = |path: &str| fs::symlink_metadata(top.join(path)).ok().map(|about| about.is_dir());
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
fn ignored<'a>(top: &Path, files: impl Iterator<Item = &'a str>) -> Result<Vec<String>> {
    // `./` stops a name that starts with a colon from being read as a pattern.
    let asked = zeros(files.map(|file| format!("./{file}")));
    if asked.is_empty() {
        return Ok(vec![]);
    }
    // `check-ignore` refuses literal names. It would take `[1].log` for kept when `1.log` is, so what git keeps is asked apart.
    let git = Git::at(top, ["check-ignore", "--no-index", "-z", "--stdin"]).env("GIT_LITERAL_PATHSPECS", "0");
    let said = git.input(asked).output()?;
    match said.status.code() {
        Some(0) => {}
        // None of them.
        Some(1) => return Ok(vec![]),
        _ => return Err(why(&said)),
    }
    let kept = Git::at(top, ["ls-files", "-z"]).text()?;
    let kept: HashSet<&str> = kept.split('\0').collect();
    let found = String::from_utf8_lossy(&said.stdout);
    Ok(found.split('\0').filter_map(|file| file.strip_prefix("./")).filter(|file| !kept.contains(file)).map(String::from).collect())
}

/// Those of `files` whose text has the id beside them. One that cannot be read counts as another text.
fn same_text<'a>(top: &Path, files: &[(&'a str, &str)]) -> HashSet<&'a str> {
    // git reads one name from each line, and takes a quote for the start of an escaped one.
    let is_plain = |file: &str| !file.contains('\n') && !file.starts_with('"') && !top.join(file).is_symlink();
    let asked: Vec<_> = files.iter().filter(|(file, _)| is_plain(file)).collect();
    if asked.is_empty() {
        return HashSet::new();
    }
    let names: String = asked.iter().map(|(file, _)| format!("{file}\n")).collect();
    let ids = Git::at(top, ["hash-object", "--stdin-paths"]).input(names).text().unwrap_or_default();
    asked.iter().zip(ids.lines()).filter(|((_, id), now)| id == now).map(|((file, _), _)| *file).collect()
}
