//! What is left of Kiln's git jobs; the rest is in `crates/git/`. The safety copies, `merge_one` and the names of the two
//! versions go with `sharing/`, `who_commits` with the people of `project/`, the templates with the screen that makes a project.
use crate::platform::git;
use anyhow::{Context, Result};
use std::path::Path;

pub const RESCUE: &str = "kiln-rescue";
const RESCUES_KEPT: usize = 30;
/// One merge can make more folders than are kept, so a newer one than this is never deleted.
const RESCUED_FOR: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);

pub fn rescue(p: &Path, only: Option<&str>) -> Result<Option<std::path::PathBuf>> {
    let files: Vec<String> =
        changes(p)?.into_iter().map(|f| f.path).filter(|f| only.is_none_or(|o| o == f) && p.join(f).is_file()).collect();
    if files.is_empty() {
        return Ok(None);
    }
    let root = git::git_dir(p)?.join(RESCUE);
    let stamp = stamp();
    let folder = (0..).map(|n| root.join(format!("{stamp}-{n:03}"))).find(|f| !f.exists()).context("No free rescue folder")?;
    for file in files {
        let to = folder.join(&file);
        let copied = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(p.join(&file), &to).map(|_| ()));
        copied.with_context(|| format!("Nothing was changed: a safety copy of {file} could not be made"))?;
    }
    let mut old: Vec<std::path::PathBuf> = std::fs::read_dir(&root)?.flatten().map(|e| e.path()).collect();
    old.sort();
    let is_old = |f: &Path| f.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age > RESCUED_FOR));
    for extra in old.iter().take(old.len().saturating_sub(RESCUES_KEPT)).filter(|f| is_old(f)) {
        let _ = std::fs::remove_dir_all(extra);
    }
    Ok(Some(folder))
}

pub fn who_commits(me: Option<crate::team::Member>, configured: Option<(String, String)>) -> anyhow::Result<(String, String)> {
    if let Some(me) = me.filter(|m| !m.name.trim().is_empty()) {
        let handle = me.github.trim().trim_start_matches('@').to_string();
        let email = if !me.email.trim().is_empty() {
            me.email.trim().to_string()
        } else if let Some(mail) = configured.as_ref().map(|c| c.1.clone()).filter(|m| !m.is_empty()) {
            mail
        } else if !handle.is_empty() {
            format!("{handle}@users.noreply.github.com")
        } else {
            return Err(anyhow::anyhow!("Add your e-mail to {} in Team, so your commits can be matched to you", me.name.trim()));
        };
        return Ok((me.name.trim().to_string(), email));
    }
    configured
        .filter(|c| !c.0.is_empty())
        .ok_or_else(|| "Choose who you are first: press “Who are you?” in Changes".to_string())
        .map_err(anyhow::Error::msg)
}

pub(crate) fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Keeps a version of a conflicted file in .git/kiln-rescue/<time>-<what>/ as `<label>-<name>`.
pub(crate) fn keep_copy(p: &Path, what: &str, file: &str, label: &str, bytes: &[u8]) -> Result<()> {
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = git::git_dir(p)?.join(RESCUE).join(format!("{}-{what}", stamp()));
    let to = folder.join(Path::new(file).parent().unwrap_or(Path::new(""))).join(format!("{label}-{name}"));
    to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&to, bytes)?;
    Ok(())
}

/// What one of the two versions of a clashing file is called.
pub struct Version {
    pub button: &'static str,
    /// In git's conflict markers.
    mark: &'static str,
    /// In the name of its copy in the rescue folder.
    copy: &'static str,
}

/// The names of git's "ours" and "theirs". Where stored changes clash, "ours" is the newer commit and "theirs" the
/// stored work, so there "mine" would name the wrong one.
pub fn versions(merging: bool) -> [Version; 2] {
    if merging {
        [Version { button: "Keep mine", mark: "yours", copy: "mine" }, Version { button: "Use theirs", mark: "theirs", copy: "theirs" }]
    } else {
        [
            Version { button: "Keep the newer version", mark: "newer", copy: "newer" },
            Version { button: "Use the stored version", mark: "stored", copy: "stored" },
        ]
    }
}

pub fn merge_one(file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<Merge> {
    if [".tscn", ".tres", ".escn"].iter().any(|x| file.ends_with(x))
        && let (Ok(b), Ok(m), Ok(t)) = (std::str::from_utf8(base.unwrap_or(b"")), std::str::from_utf8(mine), std::str::from_utf8(theirs))
        && let Ok(merged) = crate::project::scene_merge::merge_scene(b, m, t)
    {
        // Every note of the scene merge is a spot where it had to pick a side.
        let clash = !merged.notes.is_empty();
        return Ok(Merge { bytes: merged.text.into_bytes(), note: merged.notes.join("; "), clash });
    }
    let (bytes, report) = super::kiln_merge::merge_file(file, base, mine, theirs)?;
    Ok(Merge { bytes, note: report.summary(), clash: !report.both_changed.is_empty() })
}


