use crate::platform::git;
use crate::util::textmerge::line_hunks;
use std::collections::BTreeMap;
use std::path::Path;

pub const ADDED: u8 = 1;
pub const CHANGED: u8 = 2;
pub const REMOVED: u8 = 3;

/// The repository top folder and the file's path inside it, with forward slashes as git writes them.
fn repo_and_rel(path: &Path) -> Option<(std::path::PathBuf, String)> {
    let work = git::toplevel(path.parent()?)?.canonicalize().ok()?;
    let full = path.canonicalize().ok()?;
    let rel = full.strip_prefix(&work).ok()?.to_string_lossy().replace('\\', "/");
    Some((work, rel))
}

pub fn head_text(path: &Path) -> Option<String> {
    let (work, rel) = repo_and_rel(path)?;
    let bytes = git::show(&work, &format!("HEAD:{rel}"))?;
    Some(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

/// Gutter marks (0-based line → kind) for the lines that differ from the committed version.
pub fn line_marks(head: &str, now: &str) -> BTreeMap<u32, u8> {
    let mut marks = BTreeMap::new();
    let (old, new): (Vec<&str>, Vec<&str>) = (head.lines().collect(), now.lines().collect());
    let Some(hunks) = line_hunks(&old, &new) else { return marks };
    for h in hunks {
        if h.new.is_empty() {
            marks.insert(h.new.start as u32, REMOVED);
            continue;
        }
        let kind = if h.old.is_empty() { ADDED } else { CHANGED };
        for l in h.new {
            marks.insert(l as u32, kind);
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

/// Who last changed each committed line of the file as it is on disk (0-based line → who).
pub fn blame(path: &Path) -> BTreeMap<u32, BlameLine> {
    let mut out = BTreeMap::new();
    let Some((work, rel)) = repo_and_rel(path) else { return out };
    let Ok(lines) = git::blame(&work, &rel) else { return out };
    for (n, l) in lines.into_iter().enumerate() {
        let Some(id) = l.id else { continue };
        out.insert(n as u32, BlameLine { author: l.author, when: l.when, summary: l.summary, id: id.chars().take(8).collect() });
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
#[path = "../../../tests/unit/ui/code/git/tests.rs"]
mod tests;
