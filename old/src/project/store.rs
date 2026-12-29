//! What git does with the project store, for part 4 of Projects (working with others). The store itself is `data` in
//! `documents/`, documents are `document` there. `kiln-store/` is called `project-data/` now.
//!
//! To solve there: `git commit -a` in a terminal leaves out new packs, so a commit can hold a drawing without its pieces. When
//! the user then switches branch, `trim_and_seal` must not take these pieces out of the pack.

use super::doc::Hash;
use super::pack;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Every blob a commit may still need from this project: the documents in the
/// working tree, their staged versions, and their versions in each stash.
pub fn referenced_for_commit(root: &Path) -> Vec<Hash> {
    use crate::platform::git;
    let mut out = referenced_in(root);
    if !git::is_repo(root) {
        return out;
    }
    let is_doc = |n: &&str| crate::suite::module_for(Path::new(n)).is_some();
    let mut add = |names: String, rev: &str| {
        for n in names.lines().filter(is_doc) {
            if let Ok(b) = git::run_bytes(root, &["show", &format!("{rev}:./{n}")]) {
                out.extend(pack::referenced_bytes(&b));
            }
        }
    };
    if let Ok(names) = git::run(root, &["diff", "--cached", "--name-only", "--relative"]) {
        add(names, "");
    }
    // The empty tree: diffing against it lists every file of a stash's untracked part.
    const EMPTY: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    for s in git::run(root, &["stash", "list", "--format=%gd"]).unwrap_or_default().lines() {
        for (from, to) in [(format!("{s}^1"), s.to_string()), (format!("{s}^1"), format!("{s}^2")), (EMPTY.into(), format!("{s}^3"))] {
            if let Ok(names) = git::run(root, &["diff", "--name-only", "--relative", &from, &to]) {
                add(names, &to);
            }
        }
    }
    out
}

/// The Kiln projects of a git work tree that have a store: the project the tree
/// is in, and projects inside it.
pub fn roots_in(repo: &Path) -> Vec<PathBuf> {
    // Projects above the work tree are not in this repository: their store is not ours to stage.
    let top = crate::platform::git::run(repo, &["rev-parse", "--show-toplevel"])
        .ok()
        .map(|t| PathBuf::from(t.trim()))
        .and_then(|t| std::fs::canonicalize(t).ok());
    let inside = |d: &Path| top.as_ref().is_none_or(|t| std::fs::canonicalize(d).is_ok_and(|d| d.starts_with(t)));
    let mut out: Vec<PathBuf> =
        repo.ancestors().filter(|d| d.join(super::workspace::MARK).is_file() && inside(d)).map(Path::to_path_buf).collect();
    let mut marks = vec![];
    crate::util::files::files_into(
        repo,
        &|name| matches!(name, ".git" | ".godot" | ".kiln" | DIR | "node_modules" | "target"),
        &|p| p.file_name().is_some_and(|n| n == super::workspace::MARK),
        &mut marks,
    );
    out.extend(marks.iter().filter_map(|m| m.parent().map(Path::to_path_buf)));
    out.sort();
    out.dedup();
    out.retain(|r| r.join(DIR).is_dir());
    out
}

fn rel_to(repo: &Path, path: &Path) -> String {
    let repo = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    path.strip_prefix(&repo).map_or_else(|_| path.display().to_string(), |r| r.to_string_lossy().replace('\\', "/"))
}

/// Before Kiln runs a git command that changes the working tree (stash,
/// checkout, reset, revert, cherry-pick, merge, pull): seal every pack, so none
/// grows on two branches. Before a commit (`commit`), packs are first trimmed to
/// what the documents use and then staged with them.
pub fn before_git(repo: &Path, commit: bool) -> Result<()> {
    for root in roots_in(repo) {
        let store = Store::shared(&root)?;
        let mut s = store.lock().map_err(|_| anyhow::anyhow!("the project store is unusable after an earlier error"))?;
        if commit {
            let missing: Vec<Hash> = referenced_in(&root).into_iter().filter(|h| !s.has(h)).collect();
            if !missing.is_empty() {
                let found = s.recover(&missing);
                if found < missing.len() {
                    crate::modules::notify(
                        crate::modules::Level::Warn,
                        format!("{} pieces of picture data used by documents in {} are missing", missing.len() - found, root.display()),
                    );
                }
            }
        }
        s.seal_all(commit)?;
        drop(s);
        let dir = rel_to(repo, &root.join(DIR));
        if commit {
            crate::platform::git::run(repo, &["add", "-A", "--", &dir])?;
        } else {
            // Staged but uncommitted packs leave the index, so a stash, reset or
            // checkout never moves or deletes them: packs only gain records, and
            // the files stay where they are.
            let has_head = crate::platform::git::run(repo, &["rev-parse", "-q", "--verify", "HEAD"]).is_ok();
            let _ = if has_head {
                crate::platform::git::run(repo, &["reset", "-q", "--", &dir])
            } else {
                crate::platform::git::run(repo, &["rm", "-r", "--cached", "-q", "--ignore-unmatch", "--", &dir])
            };
        }
    }
    Ok(())
}

/// Stages the stores with a document, so a commit never lacks the data it uses. The commit form stages
/// everything, so only the tests stage one document.
#[cfg(test)]
pub fn stage_with(repo: &Path) {
    for root in roots_in(repo) {
        let _ = crate::platform::git::run(repo, &["add", "-A", "--", &rel_to(repo, &root.join(DIR))]);
    }
}

/// After a revert: packs are add-only, so the store comes back as it was.
pub fn restore_after_revert(repo: &Path) {
    for root in roots_in(repo) {
        let _ = crate::platform::git::run(repo, &["checkout", "HEAD", "--", &rel_to(repo, &root.join(DIR))]);
    }
}

/// Pathspecs that keep stores out of a stash: packs only ever gain records, so
/// leaving them in place is always safe, and stashing one would take it from
/// under a running Kiln.
pub fn stash_pathspecs(repo: &Path) -> Vec<String> {
    // git refuses a pathspec that matches no file, so only stores that exist are named.
    let mut out = vec![".".to_string()];
    out.extend(roots_in(repo).iter().map(|r| format!(":(exclude){}", rel_to(repo, &r.join(DIR)))));
    out
}

const ATTR_START: &str = "# Kiln (written by Kiln, do not edit this block)";
const ATTR_END: &str = "# end Kiln";

/// The project's .gitattributes block: documents are merged by Kiln's driver
/// where it is set up (git's own merge elsewhere), packs are binary. No eol
/// rule: a single-file document is binary and must never be converted.
pub fn ensure_attributes(root: &Path) {
    let mut exts: Vec<&str> = crate::suite::MODULES.iter().map(|m| m.ext).filter(|e| !e.is_empty()).collect();
    exts.extend(["kbuild", "kfoley", "ksfx", "kanim", "kpose", "kroom"]);
    exts.sort();
    exts.dedup();
    let mut block = format!("{ATTR_START}\n");
    for e in exts {
        block.push_str(&format!("*.{e} merge=kiln\n"));
    }
    block.push_str(&format!("{DIR}/** binary\n{ATTR_END}\n"));
    let path = root.join(".gitattributes");
    let Ok(old) = crate::util::files::read_or_empty(&path) else { return };
    let new = match (old.find(ATTR_START), old.find(ATTR_END)) {
        (Some(a), Some(b)) if b > a => {
            let end = old[b..].find('\n').map_or(old.len(), |n| b + n + 1);
            format!("{}{block}{}", &old[..a], &old[end..])
        }
        _ if old.is_empty() || old.ends_with('\n') => format!("{old}{block}"),
        _ => format!("{old}\n{block}"),
    };
    if new != old {
        let _ = crate::util::files::save_file(&path, new);
    }
}
