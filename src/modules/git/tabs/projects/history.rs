use crate::platform::git;
use anyhow::{Context, Result, bail};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Keep,
    Rename,
    Join,
    Drop,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub id: String,
    pub message: String,
    pub action: Action,
}

pub fn editable(p: &Path, most: usize) -> Vec<Step> {
    // Records end with \x1e; fields are id, parents, full message.
    let raw = git::run(p, &["log", "--first-parent", "-n", &most.to_string(), "--format=%H%x1f%P%x1f%B%x1e", "HEAD"]).unwrap_or_default();
    let mut found = vec![];
    for record in raw.split('\x1e') {
        let mut f = record.trim_start_matches('\n').splitn(3, '\x1f');
        let (Some(id), Some(parents), Some(message)) = (f.next(), f.next(), f.next()) else { break };
        if parents.split(' ').filter(|x| !x.is_empty()).count() != 1 {
            break;
        }
        found.push(Step { id: id.to_string(), message: message.trim_end().to_string(), action: Action::Keep });
    }
    found.reverse();
    found
}

/// A commit's author and date, so a rewritten copy keeps them.
fn authored(p: &Path, id: &str) -> Result<[(String, String); 3]> {
    let raw = git::run(p, &["log", "-1", "--format=%an%x1f%ae%x1f%ad", "--date=raw", id])?;
    let mut f = raw.trim_end().splitn(3, '\x1f');
    let mut next = || f.next().unwrap_or("").to_string();
    Ok([("GIT_AUTHOR_NAME".into(), next()), ("GIT_AUTHOR_EMAIL".into(), next()), ("GIT_AUTHOR_DATE".into(), next())])
}

/// Applies `steps` (oldest first) on top of the commit below them. Each step is cherry-picked in a detached checkout;
/// the branch only moves at the end, so a clash leaves it as it was.
pub fn rewrite(p: &Path, steps: &[Step]) -> Result<String> {
    super::vcs::own_only(p)?;
    super::vcs::nothing_open(p)?;
    let branch = git::branch(p).context("Switch to a branch first")?;
    let before = editable(p, steps.len());
    let mut wanted: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
    let mut have: Vec<&str> = before.iter().map(|s| s.id.as_str()).collect();
    wanted.sort_unstable();
    have.sort_unstable();
    if wanted != have || before.is_empty() {
        bail!("The branch changed since this list was made. Reload it");
    }
    let old = git::commit_id(p, "HEAD").context("No commits")?;
    let base = git::commit_id(p, &format!("{}^", before[0].id)).context("The oldest commit has no parent")?;
    super::ignored::spare_replayed(p, &format!("{base}..HEAD"), "rewrite")?;
    crate::project::store::before_git(p, false)?;
    git::run(p, &["switch", "-q", "--detach", &base])?;
    let done = replay(p, steps, &base);
    if done.is_err() {
        let _ = git::run(p, &["cherry-pick", "--abort"]);
        let _ = git::run(p, &["reset", "-q", "--hard"]);
        let _ = git::run(p, &["switch", "-q", "--force", &branch]);
        done?;
    }
    git::run(p, &["switch", "-q", "-C", &branch])?;
    Ok(format!("History rewritten. The old tip was {}", &old[..old.len().min(7)]))
}

fn replay(p: &Path, steps: &[Step], base: &str) -> Result<()> {
    for step in steps {
        if step.action == Action::Drop {
            continue;
        }
        let picked = git::output(git::command(p).args(["cherry-pick", "--no-commit", "--allow-empty", &step.id]))?;
        if !picked.status.success() {
            let subject = step.message.lines().next().unwrap_or("");
            bail!("“{subject}” clashes with the new order. Nothing was changed");
        }
        // The authors are set below; a left-over CHERRY_PICK_HEAD would also stop --amend.
        git::clear_busy(p)?;
        let mut c = super::vcs::as_me(p)?;
        if step.action == Action::Join {
            if git::commit_id(p, "HEAD").as_deref() == Some(base) {
                bail!("The oldest kept commit has nothing above it to join. Nothing was changed");
            }
            let tip = git::run(p, &["log", "-1", "--format=%B"])?;
            let text = format!("{}\n\n{}", tip.trim_end(), step.message.trim_end());
            // --amend keeps the joined commit's author.
            c.args(["commit", "-q", "--amend", "--allow-empty", "--cleanup=whitespace", "-m", &text]);
        } else {
            let original = git::run(p, &["log", "-1", "--format=%B", &step.id])?;
            let text = if step.action == Action::Rename { step.message.trim_end() } else { original.trim_end() };
            if text.is_empty() {
                bail!("A commit needs a message. Nothing was changed");
            }
            for (key, value) in authored(p, &step.id)? {
                c.env(key, value);
            }
            c.args(["commit", "-q", "--allow-empty", "--cleanup=whitespace", "-m", text]);
        }
        git::run_command(&mut c)?;
    }
    Ok(())
}

pub fn submodules(p: &Path) -> Vec<(String, bool)> {
    let raw = git::run(p, &["config", "-f", ".gitmodules", "--get-regexp", "^submodule\\..*\\.path$"]).unwrap_or_default();
    raw.lines()
        .filter_map(|l| l.split_once(' ').map(|(_, path)| path.to_string()))
        .map(|path| {
            let fetched = p.join(&path).join(".git").exists();
            (path, fetched)
        })
        .collect()
}

pub fn update_submodules(p: &Path) -> Result<String> {
    git::run(p, &["submodule", "update", "--init", "--recursive"])?;
    Ok(format!("Updated {} submodule(s)", submodules(p).len()))
}

pub fn side_by_side(patch: &str) -> Vec<(Option<String>, Option<String>)> {
    let mut rows = vec![];
    let (mut gone, mut came): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let flush = |rows: &mut Vec<(Option<String>, Option<String>)>, gone: &mut Vec<String>, came: &mut Vec<String>| {
        for i in 0..gone.len().max(came.len()) {
            rows.push((gone.get(i).cloned(), came.get(i).cloned()));
        }
        gone.clear();
        came.clear();
    };
    // The names of the files stand before the first @@; after it "--- " can be a line of the file.
    for line in patch.lines().skip_while(|l| !l.starts_with("@@")) {
        if let Some(rest) = line.strip_prefix('-') {
            gone.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix('+') {
            came.push(rest.to_string());
        } else {
            flush(&mut rows, &mut gone, &mut came);
            if let Some(rest) = line.strip_prefix(' ') {
                rows.push((Some(rest.to_string()), Some(rest.to_string())));
            } else if line.starts_with("@@") {
                rows.push((Some(line.to_string()), Some(line.to_string())));
            }
        }
    }
    flush(&mut rows, &mut gone, &mut came);
    rows
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/history/tests.rs"]
mod tests;
