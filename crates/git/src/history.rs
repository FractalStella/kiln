//! The commits of a repository.

use std::path::Path;

use crate::run::{Git, Result};

/// A commit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// When it was written, in seconds since 1970.
    pub when: i64,
    /// The first line of its message.
    pub subject: String,
}

/// Lists commits, the newest first. `args` says which, as after `git log`: a branch, `-20`, or `--` and paths.
pub fn log(folder: &Path, args: &[&str]) -> Result<Vec<Commit>> {
    // Two characters that no text holds stand between the parts and at the end.
    let git = Git::at(folder, ["log", "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1e"]);
    let raw = git.args(args).text()?;
    Ok(raw.split('\x1e').filter_map(|commit| read_commit(commit.trim_start())).collect())
}

/// Reads one commit of `log`.
fn read_commit(raw: &str) -> Option<Commit> {
    let parts: Vec<&str> = raw.split('\x1f').collect();
    let [id, parents, author, email, when, subject] = parts[..] else { return None };
    let [id, author, email, subject] = [id, author, email, subject].map(String::from);
    let parents = parents.split_whitespace().map(String::from).collect();
    Some(Commit { id, parents, author, email, when: when.parse().unwrap_or(0), subject })
}

/// Tells whether a repository has any commit yet.
pub fn has_commits(folder: &Path) -> bool {
    commit_id(folder, "HEAD").is_some()
}

/// The full name of a commit, from a branch, a tag or a short name.
pub fn commit_id(folder: &Path, name: &str) -> Option<String> {
    Git::at(folder, ["rev-parse", "-q", "--verify", "--end-of-options", &format!("{name}^{{commit}}")]).line()
}

/// The names of the commits that a commit was made on: none for the first one, and two for a merge.
pub fn parents(folder: &Path, commit: &str) -> Result<Vec<String>> {
    let line = Git::at(folder, ["rev-list", "--parents", "-n", "1", commit]).text()?;
    Ok(line.split_whitespace().skip(1).map(String::from).collect())
}

/// The commits since the last tag, the newest first and `most` at the most, and that tag.
pub fn since_last_tag(folder: &Path, most: usize) -> Result<(Vec<Commit>, Option<String>)> {
    // Not the last commit's own tag: that is the version that is being described.
    let tag = Git::at(folder, ["describe", "--tags", "--abbrev=0", "HEAD^"]).line();
    let range = tag.as_ref().map_or("HEAD".into(), |tag| format!("refs/tags/{tag}..HEAD"));
    Ok((log(folder, &["-n", &most.to_string(), &range])?, tag))
}

/// The whole message of the last commit, to change it.
pub fn last_message(folder: &Path) -> Option<String> {
    Git::at(folder, ["log", "-1", "--format=%B"]).text().ok().map(|text| text.trim().to_string())
}

/// The version of a project by its tags, such as `v1.2` or `v1.2-3-gabc1234` for three commits later. None without a tag.
pub fn version(folder: &Path) -> Option<String> {
    Git::at(folder, ["describe", "--tags"]).line()
}

/// Reads a file as git keeps it: `HEAD:path` in the last commit, `:path` in the next one. None when it is not there.
pub fn show(folder: &Path, file: &str) -> Option<Vec<u8>> {
    Git::at(folder, ["show", "--end-of-options", file]).bytes().ok()
}

/// Who last changed a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlameLine {
    /// The commit. None when the line is not in one yet.
    pub id: Option<String>,
    pub author: String,
    pub email: String,
    /// In seconds since 1970.
    pub when: i64,
    /// The first line of the commit's message.
    pub summary: String,
}

/// Tells who last changed each line of a file, as it is on the disk now.
pub fn blame(folder: &Path, file: &str) -> Result<Vec<BlameLine>> {
    let raw = Git::at(folder, ["blame", "--line-porcelain", "--", file]).text()?;
    let (mut lines, mut line) = (vec![], BlameLine::default());
    let mut first = true;
    for text in raw.split('\n') {
        // The line of the file itself ends what is said about it.
        if text.starts_with('\t') {
            lines.push(std::mem::take(&mut line));
            first = true;
            continue;
        }
        let (name, value) = text.split_once(' ').unwrap_or((text, ""));
        match name {
            id if first => line.id = id.contains(|c| c != '0').then(|| id.to_string()),
            "author" => line.author = value.to_string(),
            "author-mail" => line.email = value.trim_matches(['<', '>']).to_string(),
            "author-time" => line.when = value.parse().unwrap_or(0),
            "summary" => line.summary = value.to_string(),
            _ => {}
        }
        first = false;
    }
    Ok(lines)
}
