use git2::{BlameOptions, DiffOptions, Patch, Repository};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const ADDED: u8 = 1;
pub const CHANGED: u8 = 2;
pub const REMOVED: u8 = 3;

fn repo_and_rel(path: &Path) -> Option<(Repository, PathBuf)> {
    let repo = Repository::discover(path.parent()?).ok()?;
    let work = repo.workdir()?.canonicalize().ok()?;
    let full = path.canonicalize().ok()?;
    let rel = full.strip_prefix(&work).ok()?.to_path_buf();
    Some((repo, rel))
}

pub fn head_text(path: &Path) -> Option<String> {
    let (repo, rel) = repo_and_rel(path)?;
    let tree = repo.head().ok()?.peel_to_tree().ok()?;
    let entry = tree.get_path(&rel).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;
    Some(String::from_utf8_lossy(blob.content()).replace("\r\n", "\n"))
}

pub fn line_marks(head: &str, now: &str) -> BTreeMap<u32, u8> {
    let mut marks = BTreeMap::new();
    let Ok(patch) = Patch::from_buffers(head.as_bytes(), None, now.as_bytes(), None, Some(DiffOptions::new().context_lines(0))) else {
        return marks;
    };
    for h in 0..patch.num_hunks() {
        let Ok((hunk, _)) = patch.hunk(h) else { continue };
        let (old_n, new_start, new_n) = (hunk.old_lines(), hunk.new_start(), hunk.new_lines());
        if new_n == 0 {
            marks.insert(new_start, REMOVED);
            continue;
        }
        let kind = if old_n == 0 { ADDED } else { CHANGED };
        for l in new_start..new_start + new_n {
            marks.insert(l.saturating_sub(1), kind);
        }
    }
    marks
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlameLine {
    pub author: String,
    pub when: i64,
    pub summary: String,
    pub id: String,
}

pub fn blame(path: &Path) -> BTreeMap<u32, BlameLine> {
    let mut out = BTreeMap::new();
    let Some((repo, rel)) = repo_and_rel(path) else { return out };
    let Ok(b) = repo.blame_file(&rel, Some(&mut BlameOptions::new())) else { return out };
    for hunk in b.iter() {
        let id = hunk.final_commit_id();
        let summary = repo.find_commit(id).ok().and_then(|c| c.summary().map(String::from)).unwrap_or_default();
        let sig = hunk.final_signature();
        let line = BlameLine {
            author: sig.name().unwrap_or("").to_string(),
            when: sig.when().seconds(),
            summary,
            id: id.to_string().chars().take(8).collect(),
        };
        let start = hunk.final_start_line().saturating_sub(1) as u32;
        for l in start..start + hunk.lines_in_hunk() as u32 {
            out.insert(l, line.clone());
        }
    }
    out
}

pub fn ago(when: i64, now: i64) -> String {
    let s = (now - when).max(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        86400..=2_591_999 => format!("{} days ago", s / 86400),
        2_592_000..=31_535_999 => format!("{} months ago", s / 2_592_000),
        _ => format!("{} years ago", s / 31_536_000),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/git_tests.rs"]
mod tests;
