use git2::{Commit, Oid, Repository, build::CheckoutBuilder};
use std::path::Path;

fn e(x: git2::Error) -> String {
    x.message().to_string()
}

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
    let Ok(repo) = Repository::open(p) else { return vec![] };
    let mut found = vec![];
    let mut at = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    while let Some(commit) = at {
        if found.len() >= most || commit.parent_count() != 1 {
            break;
        }
        found.push(Step {
            id: commit.id().to_string(),
            message: commit.message().unwrap_or("").trim_end().to_string(),
            action: Action::Keep,
        });
        at = commit.parent(0).ok();
    }
    found.reverse();
    found
}

pub fn rewrite(p: &Path, steps: &[Step]) -> Result<String, String> {
    if !super::vcs::file_states(p).is_empty() {
        return Err("Commit, stash or discard your changes first".into());
    }
    let repo = Repository::open(p).map_err(e)?;
    if !repo.head().map_err(e)?.is_branch() {
        return Err("Switch to a branch first".into());
    }
    let before = editable(p, steps.len());
    let mut wanted: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
    let mut have: Vec<&str> = before.iter().map(|s| s.id.as_str()).collect();
    wanted.sort_unstable();
    have.sort_unstable();
    if wanted != have || before.is_empty() {
        return Err("The branch changed since this list was made. Reload it".into());
    }
    let first = repo.find_commit(Oid::from_str(&before[0].id).map_err(e)?).map_err(e)?;
    let mut tip: Commit = first.parent(0).map_err(e)?;
    let base = tip.id();
    let who = repo.signature().map_err(|_| "Set your name and email first (git user.name / user.email)".to_string())?;
    for step in steps {
        if step.action == Action::Drop {
            continue;
        }
        let source = repo.find_commit(Oid::from_str(&step.id).map_err(e)?).map_err(e)?;
        let mut merged = repo.cherrypick_commit(&source, &tip, 0, None).map_err(e)?;
        if merged.has_conflicts() {
            let subject = step.message.lines().next().unwrap_or("");
            return Err(format!("“{subject}” clashes with the new order. Nothing was changed"));
        }
        let tree = repo.find_tree(merged.write_tree_to(&repo).map_err(e)?).map_err(e)?;
        let made = if step.action == Action::Join {
            if tip.id() == base {
                return Err("The oldest kept commit has nothing above it to join. Nothing was changed".into());
            }
            let text = format!("{}\n\n{}", tip.message().unwrap_or("").trim_end(), step.message.trim_end());
            let parent = tip.parent(0).map_err(e)?;
            repo.commit(None, &tip.author(), &who, &text, &tree, &[&parent]).map_err(e)?
        } else {
            let original = source.message().unwrap_or("").trim_end();
            let text = if step.action == Action::Rename { step.message.trim_end() } else { original };
            if text.is_empty() {
                return Err("A commit needs a message. Nothing was changed".into());
            }
            repo.commit(None, &source.author(), &who, text, &tree, &[&tip]).map_err(e)?
        };
        tip = repo.find_commit(made).map_err(e)?;
    }
    repo.checkout_tree(tip.as_object(), Some(CheckoutBuilder::new().safe().remove_untracked(false))).map_err(e)?;
    let mut branch = repo.head().map_err(e)?;
    let old = branch.target().map(|id| id.to_string()).unwrap_or_default();
    branch.set_target(tip.id(), "kiln: rewrite history").map_err(e)?;
    Ok(format!("History rewritten. The old tip was {}", &old[..old.len().min(7)]))
}

pub fn submodules(p: &Path) -> Vec<(String, bool)> {
    let Ok(repo) = Repository::open(p) else { return vec![] };
    repo.submodules().unwrap_or_default().iter().map(|s| (s.path().to_string_lossy().into_owned(), s.open().is_ok())).collect()
}

pub fn update_submodules(p: &Path, token: &str) -> Result<String, String> {
    let repo = Repository::open(p).map_err(e)?;
    let mut count = 0;
    update_in(&repo, token, 0, &mut count)?;
    Ok(format!("Updated {count} submodule(s)"))
}

fn update_in(repo: &Repository, token: &str, depth: usize, count: &mut usize) -> Result<(), String> {
    if depth > 6 {
        return Ok(());
    }
    for mut module in repo.submodules().map_err(e)? {
        let name = module.path().display().to_string();
        let mut fetch = git2::FetchOptions::new();
        fetch.remote_callbacks(super::net::callbacks(token.to_string()));
        let mut options = git2::SubmoduleUpdateOptions::new();
        options.fetch(fetch);
        module.update(true, Some(&mut options)).map_err(|x| format!("{name}: {}", x.message()))?;
        *count += 1;
        let inner = module.open().map_err(|x| format!("{name}: {}", x.message()))?;
        update_in(&inner, token, depth + 1, count)?;
    }
    Ok(())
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
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix('-').filter(|_| !line.starts_with("--- ")) {
            gone.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix('+').filter(|_| !line.starts_with("+++ ")) {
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
#[path = "../../../tests/unit/modules/projects/history/tests.rs"]
mod tests;
