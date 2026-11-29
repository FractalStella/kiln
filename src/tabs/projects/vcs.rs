use git2::{BranchType, Repository, Status, StatusOptions};
use std::path::Path;

fn e(x: git2::Error) -> String { x.message().to_string() }
fn open(p: &Path) -> Result<Repository, String> { Repository::open(p).map_err(e) }

#[derive(Clone, Debug, PartialEq)]
pub struct FileState { pub path: String, pub staged: Option<char>, pub unstaged: Option<char>, pub conflicted: bool }

pub fn file_states(p: &Path) -> Vec<FileState> {
    let Ok(repo) = Repository::open(p) else { return vec![] };
    let mut o = StatusOptions::new(); o.include_untracked(true).recurse_untracked_dirs(true).renames_head_to_index(true);
    let Ok(st) = repo.statuses(Some(&mut o)) else { return vec![] };
    st.iter().filter(|s| !s.status().contains(Status::IGNORED)).map(|s| { let f = s.status();
        let staged = if f.contains(Status::INDEX_NEW) { Some('A') } else if f.contains(Status::INDEX_MODIFIED) { Some('M') } else if f.contains(Status::INDEX_DELETED) { Some('D') } else if f.contains(Status::INDEX_RENAMED) { Some('R') } else { None };
        let unstaged = if f.contains(Status::WT_NEW) { Some('A') } else if f.contains(Status::WT_MODIFIED) { Some('M') } else if f.contains(Status::WT_DELETED) { Some('D') } else if f.contains(Status::WT_RENAMED) { Some('R') } else { None };
        FileState { path: s.path().unwrap_or("").to_string(), staged, unstaged, conflicted: f.contains(Status::CONFLICTED) } }).collect()
}

pub fn stage(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?; let mut idx = repo.index().map_err(e)?;
    if p.join(file).exists() { idx.add_path(Path::new(file)).map_err(e)?; } else { idx.remove_path(Path::new(file)).map_err(e)?; }
    idx.write().map_err(e)
}
pub fn unstage(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?;
    match repo.head().ok().and_then(|h| h.peel_to_commit().ok()) { Some(c) => repo.reset_default(Some(c.as_object()), [file]).map_err(e), None => { let mut idx = repo.index().map_err(e)?; idx.remove_path(Path::new(file)).map_err(e)?; idx.write().map_err(e) } }
}
pub fn stage_all(p: &Path) -> Result<(), String> { let repo = open(p)?; let mut idx = repo.index().map_err(e)?; idx.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None).map_err(e)?; idx.update_all(["*"].iter(), None).map_err(e)?; idx.write().map_err(e) }

pub fn diff(p: &Path, file: &str, staged: bool) -> Result<String, String> {
    let repo = open(p)?; let mut o = git2::DiffOptions::new(); o.pathspec(file).include_untracked(true).show_untracked_content(true).recurse_untracked_dirs(true);
    let d = if staged { let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok()); repo.diff_tree_to_index(head.as_ref(), None, Some(&mut o)) } else { repo.diff_index_to_workdir(None, Some(&mut o)) }.map_err(e)?;
    let mut out = String::new();
    d.print(git2::DiffFormat::Patch, |_, _, l| { let c = l.origin(); if matches!(c, '+' | '-' | ' ') { out.push(c); } out.push_str(&String::from_utf8_lossy(l.content())); true }).map_err(e)?; Ok(out)
}

pub fn discard(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?; let st = repo.status_file(Path::new(file)).map_err(e)?;
    if st.contains(Status::WT_NEW) { return std::fs::remove_file(p.join(file)).map_err(|x| x.to_string()); }
    let mut co = git2::build::CheckoutBuilder::new(); co.force().path(file); repo.checkout_head(Some(&mut co)).map_err(e)
}

pub fn commit_staged(p: &Path, msg: &str, amend: bool) -> Result<String, String> {
    let repo = open(p)?; let mut idx = repo.index().map_err(e)?; let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
    let sig = repo.signature().map_err(|_| "Set your name and email first (git user.name / user.email)".to_string())?; let head = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    if amend { let c = head.ok_or("Nothing to amend")?; let id = c.amend(Some("HEAD"), None, Some(&sig), None, if msg.trim().is_empty() { None } else { Some(msg) }, Some(&tree)).map_err(e)?; return Ok(id.to_string()[..7].to_string()); }
    if let Some(h) = &head { if h.tree_id() == tree.id() { return Err("Nothing staged".into()); } } else if tree.is_empty() { return Err("Nothing staged".into()); }
    let parents: Vec<&git2::Commit> = head.iter().collect(); repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).map(|i| i.to_string()[..7].to_string()).map_err(e)
}

pub fn revert(p: &Path, hash: &str) -> Result<(), String> {
    let repo = open(p)?; let c = repo.find_commit(git2::Oid::from_str(hash).map_err(e)?).map_err(e)?; repo.revert(&c, None).map_err(e)?;
    if repo.index().map_err(e)?.has_conflicts() { return Err("The revert has conflicts: resolve them, then commit".into()); } Ok(())
}

pub fn reset_hard(p: &Path, rev: &str) -> Result<(), String> {
    let repo = open(p)?; let target = repo.revparse_single(rev).map_err(e)?.peel(git2::ObjectType::Commit).map_err(e)?;
    repo.reset(&target, git2::ResetType::Hard, None).map_err(e)?; repo.cleanup_state().map_err(e)
}

pub fn revert_commit(p: &Path, rev: &str) -> Result<String, String> {
    if !file_states(p).is_empty() { return Err("Commit, stash or discard your changes first".into()); }
    let repo = open(p)?; let target = repo.revparse_single(rev).map_err(e)?.peel_to_commit().map_err(e)?;
    if target.parent_count() > 1 { return Err("That is a merge commit: revert it with git on the command line".into()); }
    repo.revert(&target, None).map_err(e)?;
    if repo.index().map_err(e)?.has_conflicts() { repo.cleanup_state().map_err(e)?; reset_hard(p, "HEAD")?; return Err("Later commits changed the same lines, so this one cannot be reverted by itself. Nothing was changed".into()); }
    let subject = target.message().and_then(|m| m.lines().next()).unwrap_or("commit").to_string();
    let made = commit_staged(p, &format!("Revert \"{subject}\"\n\nThis reverts commit {}.", target.id()), false);
    repo.cleanup_state().map_err(e)?; made
}

pub fn stash_save(p: &Path, msg: &str) -> Result<(), String> { let mut repo = open(p)?; let sig = repo.signature().map_err(e)?; repo.stash_save(&sig, msg, Some(git2::StashFlags::INCLUDE_UNTRACKED)).map(|_| ()).map_err(e) }
pub fn stash_list(p: &Path) -> Vec<String> { let Ok(mut repo) = Repository::open(p) else { return vec![] }; let mut v = vec![]; let _ = repo.stash_foreach(|i, m, _| { v.push(format!("{i}: {m}")); true }); v }
pub fn stash_pop(p: &Path, index: usize) -> Result<(), String> { let mut repo = open(p)?; repo.stash_pop(index, None).map_err(e) }
pub fn stash_drop(p: &Path, index: usize) -> Result<(), String> { let mut repo = open(p)?; repo.stash_drop(index).map_err(e) }

pub fn tags(p: &Path) -> Vec<String> { open(p).ok().and_then(|r| r.tag_names(None).ok()).map(|t| t.iter().flatten().map(String::from).collect()).unwrap_or_default() }
pub fn tag_create(p: &Path, name: &str, msg: &str) -> Result<(), String> {
    let repo = open(p)?; let obj = repo.head().and_then(|h| h.peel(git2::ObjectType::Commit)).map_err(e)?;
    if msg.trim().is_empty() { repo.tag_lightweight(name, &obj, false).map(|_| ()).map_err(e) } else { let sig = repo.signature().map_err(e)?; repo.tag(name, &obj, &sig, msg, false).map(|_| ()).map_err(e) }
}
pub fn tag_delete(p: &Path, name: &str) -> Result<(), String> { open(p)?.tag_delete(name).map_err(e) }

pub fn branches(p: &Path) -> Vec<(String, bool)> { let Ok(repo) = Repository::open(p) else { return vec![] }; repo.branches(Some(BranchType::Local)).into_iter().flatten().flatten().filter_map(|(b, _)| Some((b.name().ok()??.to_string(), b.is_head()))).collect() }
pub fn branch_delete(p: &Path, name: &str) -> Result<(), String> { let repo = open(p)?; let mut b = repo.find_branch(name, BranchType::Local).map_err(e)?; if b.is_head() { return Err("Switch to another branch first".into()); } b.delete().map_err(e) }
pub fn branch_rename(p: &Path, old: &str, new: &str) -> Result<(), String> { let repo = open(p)?; repo.find_branch(old, BranchType::Local).map_err(e)?.rename(new, false).map(|_| ()).map_err(e) }

#[derive(Debug, PartialEq)]
pub enum Merged { UpToDate, FastForward, Merged(String), Conflicts(Vec<String>) }

pub fn merge(p: &Path, branch: &str) -> Result<Merged, String> {
    let repo = open(p)?; let their = repo.find_branch(branch, BranchType::Local).map_err(e)?.get().peel_to_commit().map_err(e)?; let ann = repo.find_annotated_commit(their.id()).map_err(e)?;
    let (an, _) = repo.merge_analysis(&[&ann]).map_err(e)?;
    if an.is_up_to_date() { return Ok(Merged::UpToDate); }
    if an.is_fast_forward() { let mut r = repo.head().map_err(e)?; r.set_target(their.id(), "fast-forward").map_err(e)?; repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).map_err(e)?; return Ok(Merged::FastForward); }
    repo.merge(&[&ann], None, Some(git2::build::CheckoutBuilder::new().safe())).map_err(e)?;
    let mut idx = repo.index().map_err(e)?;
    if idx.has_conflicts() { let c: Vec<String> = idx.conflicts().map_err(e)?.flatten().filter_map(|c| c.our.or(c.their).or(c.ancestor).and_then(|x| String::from_utf8(x.path).ok())).collect(); return Ok(Merged::Conflicts(c)); }
    let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?; let sig = repo.signature().map_err(e)?; let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
    let id = repo.commit(Some("HEAD"), &sig, &sig, &format!("Merge branch '{branch}'"), &tree, &[&head, &their]).map_err(e)?; repo.cleanup_state().map_err(e)?; Ok(Merged::Merged(id.to_string()[..7].to_string()))
}
pub fn merge_abort(p: &Path) -> Result<(), String> { let repo = open(p)?; repo.cleanup_state().map_err(e)?; repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).map_err(e) }
pub fn in_merge(p: &Path) -> bool { open(p).map(|r| r.state() != git2::RepositoryState::Clean).unwrap_or(false) }

pub fn resolve(p: &Path, file: &str, side: &str) -> Result<(), String> {
    let repo = open(p)?; let mut idx = repo.index().map_err(e)?; let want = if side == "theirs" { 3 } else { 2 };
    let entry = idx.get_path(Path::new(file), want).ok_or("That side has no version of the file (deleted there)")?; let blob = repo.find_blob(entry.id).map_err(e)?;
    std::fs::write(p.join(file), blob.content()).map_err(|x| x.to_string())?; idx.conflict_remove(Path::new(file)).map_err(e)?; idx.add_path(Path::new(file)).map_err(e)?; idx.write().map_err(e)
}
pub fn conflict_text(p: &Path, file: &str) -> String { std::fs::read_to_string(p.join(file)).unwrap_or_default() }
pub fn mark_resolved(p: &Path, file: &str) -> Result<(), String> { let repo = open(p)?; let mut idx = repo.index().map_err(e)?; let _ = idx.conflict_remove(Path::new(file)); idx.add_path(Path::new(file)).map_err(e)?; idx.write().map_err(e) }
pub fn finish_merge(p: &Path, msg: &str) -> Result<String, String> {
    let repo = open(p)?; if repo.index().map_err(e)?.has_conflicts() { return Err("Resolve every conflicted file first".into()); }
    let mut idx = repo.index().map_err(e)?; let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?; let sig = repo.signature().map_err(e)?; let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
    let mut parents = vec![head]; if let Ok(m) = repo.find_reference("MERGE_HEAD").and_then(|r| r.peel_to_commit()) { parents.push(m); }
    let refs: Vec<&git2::Commit> = parents.iter().collect(); let id = repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &refs).map_err(e)?; repo.cleanup_state().map_err(e)?; Ok(id.to_string()[..7].to_string())
}

pub fn rebase(p: &Path, onto: &str) -> Result<String, String> {
    let repo = open(p)?; let up = repo.find_branch(onto, BranchType::Local).map_err(e)?.get().peel_to_commit().map_err(e)?; let upa = repo.find_annotated_commit(up.id()).map_err(e)?;
    let mut rb = repo.rebase(None, Some(&upa), None, None).map_err(e)?; let sig = repo.signature().map_err(e)?; let mut n = 0;
    while let Some(op) = rb.next() { op.map_err(e)?; if repo.index().map_err(e)?.has_conflicts() { let _ = rb.abort(); return Err("The rebase hit a conflict and was cancelled; merge instead".into()); } rb.commit(None, &sig, None).map_err(e)?; n += 1; }
    rb.finish(Some(&sig)).map_err(e)?; Ok(format!("Rebased {n} commit(s) onto {onto}"))
}

pub fn amend_message(p: &Path) -> String { let Ok(r) = Repository::open(p) else { return String::new() }; let Ok(h) = r.head() else { return String::new() }; let Ok(c) = h.peel_to_commit() else { return String::new() }; c.message().map(|m| m.trim().to_string()).unwrap_or_default() }

pub const GITIGNORES: &[(&str, &str)] = &[
    ("Godot", ".godot/\n*.translation\n.import/\nexport.cfg\nexport_presets.cfg\n.mono/\ndata_*/\nbuilds/\n"),
    ("Rust", "/target\n**/*.rs.bk\n"), ("Python", "__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.env\ndist/\n*.egg-info/\n"), ("Node", "node_modules/\ndist/\n.env\n*.log\n"),
    ("Unity", "[Ll]ibrary/\n[Tt]emp/\n[Oo]bj/\n[Bb]uild/\n[Ll]ogs/\n.vs/\n*.csproj\n*.sln\n"), ("Web", "node_modules/\ndist/\n.cache/\n.env\n"),
];
pub const LICENSES: &[(&str, &str)] = &[
    ("MIT", "MIT License\n\nCopyright (c) {year} {name}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.\n"),
    ("CC0-1.0", "CC0 1.0 Universal\n\nCopyright (c) {year} {name} dedicates this work to the public domain worldwide, to the extent permitted by law. See https://creativecommons.org/publicdomain/zero/1.0/legalcode for the full text.\n"),
    ("Proprietary", "Copyright (c) {year} {name}. All rights reserved.\n\nNo part of this project may be copied, modified or distributed without written permission from the copyright holder.\n"),
];
pub fn add_ignore_and_license(p: &Path, ignore: Option<&str>, license: Option<&str>, owner: &str) -> Result<(), String> {
    if let Some(i) = ignore { let t = GITIGNORES.iter().find(|g| g.0 == i).ok_or("Unknown .gitignore template")?.1; let f = p.join(".gitignore"); let old = std::fs::read_to_string(&f).unwrap_or_default(); let mut out = old.clone(); for l in t.lines() { if !old.lines().any(|x| x == l) { out.push_str(l); out.push('\n'); } } std::fs::write(f, out).map_err(|x| x.to_string())?; }
    if let Some(l) = license { let t = LICENSES.iter().find(|g| g.0 == l).ok_or("Unknown licence")?.1; let year = 1970 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952; std::fs::write(p.join("LICENSE"), t.replace("{year}", &year.to_string()).replace("{name}", owner)).map_err(|x| x.to_string())?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repo(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kiln-vcs-{tag}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); let r = Repository::init(&d).unwrap(); let mut c = r.config().unwrap(); c.set_str("user.name", "T").unwrap(); c.set_str("user.email", "t@t").unwrap(); d
    }
    fn commit(d: &Path, f: &str, text: &str, msg: &str) { std::fs::write(d.join(f), text).unwrap(); stage(d, f).unwrap(); commit_staged(d, msg, false).unwrap(); }
    #[test] fn stage_diff_discard_amend() {
        let d = repo("a"); commit(&d, "a.txt", "one\n", "first"); std::fs::write(d.join("a.txt"), "one\ntwo\n").unwrap(); std::fs::write(d.join("b.txt"), "new").unwrap();
        let s = file_states(&d); assert!(s.iter().any(|f| f.path == "a.txt" && f.unstaged == Some('M') && f.staged.is_none())); assert!(diff(&d, "a.txt", false).unwrap().contains("+two"));
        stage(&d, "a.txt").unwrap(); assert!(file_states(&d).iter().any(|f| f.path == "a.txt" && f.staged == Some('M'))); assert!(diff(&d, "a.txt", true).unwrap().contains("+two")); unstage(&d, "a.txt").unwrap(); assert!(file_states(&d).iter().any(|f| f.path == "a.txt" && f.staged.is_none()));
        discard(&d, "a.txt").unwrap(); assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one\n"); discard(&d, "b.txt").unwrap(); assert!(!d.join("b.txt").exists());
        std::fs::write(d.join("a.txt"), "x\n").unwrap(); stage(&d, "a.txt").unwrap(); commit_staged(&d, "first (fixed)", true).unwrap(); assert_eq!(amend_message(&d), "first (fixed)"); assert_eq!(Repository::open(&d).unwrap().head().unwrap().peel_to_commit().unwrap().parent_count(), 0); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn stash_tags_branches() {
        let d = repo("b"); commit(&d, "a.txt", "1\n", "c1"); std::fs::write(d.join("a.txt"), "2\n").unwrap(); stash_save(&d, "wip").unwrap(); assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "1\n"); assert_eq!(stash_list(&d).len(), 1); stash_pop(&d, 0).unwrap(); assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "2\n");
        tag_create(&d, "v1", "").unwrap(); tag_create(&d, "v2", "release").unwrap(); assert_eq!(tags(&d).len(), 2); tag_delete(&d, "v1").unwrap(); assert_eq!(tags(&d), vec!["v2".to_string()]);
        let r = Repository::open(&d).unwrap(); let h = r.head().unwrap().peel_to_commit().unwrap(); r.branch("topic", &h, false).unwrap(); branch_rename(&d, "topic", "topic2").unwrap(); assert!(branches(&d).iter().any(|b| b.0 == "topic2")); branch_delete(&d, "topic2").unwrap(); assert!(branch_delete(&d, &branches(&d)[0].0).is_err()); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn merge_ff_clean_conflict_and_resolution() {
        let d = repo("c"); commit(&d, "a.txt", "base\n", "base"); let r = Repository::open(&d).unwrap(); let main = r.head().unwrap().shorthand().unwrap().to_string(); let h = r.head().unwrap().peel_to_commit().unwrap(); r.branch("feat", &h, false).unwrap();
        r.set_head("refs/heads/feat").unwrap(); r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap(); commit(&d, "f.txt", "f\n", "feat file"); commit(&d, "a.txt", "feat\n", "feat edit");
        r.set_head(&format!("refs/heads/{main}")).unwrap(); r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap(); assert_eq!(merge(&d, "feat").unwrap(), Merged::FastForward); assert!(d.join("f.txt").exists());
        r.branch("other", &r.head().unwrap().peel_to_commit().unwrap(), false).unwrap(); commit(&d, "a.txt", "main side\n", "main edit"); r.set_head("refs/heads/other").unwrap(); r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap(); commit(&d, "a.txt", "other side\n", "other edit");
        r.set_head(&format!("refs/heads/{main}")).unwrap(); r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
        match merge(&d, "other").unwrap() { Merged::Conflicts(c) => assert_eq!(c, vec!["a.txt".to_string()]), x => panic!("{x:?}") }
        assert!(in_merge(&d)); assert!(file_states(&d).iter().any(|f| f.conflicted)); resolve(&d, "a.txt", "theirs").unwrap(); assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "other side\n"); finish_merge(&d, "Merge other").unwrap(); assert!(!in_merge(&d)); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn rebase_and_revert() {
        let d = repo("d"); commit(&d, "a.txt", "1\n", "c1"); let r = Repository::open(&d).unwrap(); let main = r.head().unwrap().shorthand().unwrap().to_string(); r.branch("feat", &r.head().unwrap().peel_to_commit().unwrap(), false).unwrap();
        commit(&d, "m.txt", "m\n", "main work"); r.set_head("refs/heads/feat").unwrap(); r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap(); commit(&d, "f.txt", "f\n", "feat work");
        assert!(rebase(&d, &main).unwrap().contains("1 commit")); assert!(d.join("m.txt").exists() && d.join("f.txt").exists());
        let h = r.head().unwrap().peel_to_commit().unwrap().id().to_string(); revert(&d, &h).unwrap(); assert!(!d.join("f.txt").exists()); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn ignore_and_licence_templates() { let d = repo("e"); add_ignore_and_license(&d, Some("Godot"), Some("MIT"), "Ann").unwrap(); add_ignore_and_license(&d, Some("Godot"), None, "").unwrap(); let g = std::fs::read_to_string(d.join(".gitignore")).unwrap(); assert_eq!(g.matches(".godot/").count(), 1); assert!(std::fs::read_to_string(d.join("LICENSE")).unwrap().contains("Ann")); let _ = std::fs::remove_dir_all(&d); }
}
