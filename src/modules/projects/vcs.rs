use git2::{BranchType, Repository, Status, StatusOptions};
use std::path::Path;

fn e(x: git2::Error) -> String {
    x.message().to_string()
}
fn open(p: &Path) -> Result<Repository, String> {
    Repository::open(p).map_err(e)
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileState {
    pub path: String,
    pub staged: Option<char>,
    pub unstaged: Option<char>,
    pub conflicted: bool,
}

pub fn file_states(p: &Path) -> Vec<FileState> {
    #[cfg(feature = "m-engine")]
    crate::modules::engine::newgame::tidy_git_once(p);
    let Ok(repo) = Repository::open(p) else { return vec![] };
    let mut o = StatusOptions::new();
    o.include_untracked(true).recurse_untracked_dirs(true).renames_head_to_index(true);
    let Ok(st) = repo.statuses(Some(&mut o)) else { return vec![] };
    st.iter()
        .filter(|s| !s.status().contains(Status::IGNORED))
        .map(|s| {
            let f = s.status();
            let staged = if f.contains(Status::INDEX_NEW) {
                Some('A')
            } else if f.contains(Status::INDEX_MODIFIED) {
                Some('M')
            } else if f.contains(Status::INDEX_DELETED) {
                Some('D')
            } else if f.contains(Status::INDEX_RENAMED) {
                Some('R')
            } else {
                None
            };
            let unstaged = if f.contains(Status::WT_NEW) {
                Some('A')
            } else if f.contains(Status::WT_MODIFIED) {
                Some('M')
            } else if f.contains(Status::WT_DELETED) {
                Some('D')
            } else if f.contains(Status::WT_RENAMED) {
                Some('R')
            } else {
                None
            };
            FileState { path: s.path().unwrap_or("").to_string(), staged, unstaged, conflicted: f.contains(Status::CONFLICTED) }
        })
        .collect()
}

pub fn stage(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    if p.join(file).exists() {
        idx.add_path(Path::new(file)).map_err(e)?;
    } else {
        idx.remove_path(Path::new(file)).map_err(e)?;
    }
    idx.write().map_err(e)
}
pub fn unstage(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?;
    match repo.head().ok().and_then(|h| h.peel_to_commit().ok()) {
        Some(c) => repo.reset_default(Some(c.as_object()), [file]).map_err(e),
        None => {
            let mut idx = repo.index().map_err(e)?;
            idx.remove_path(Path::new(file)).map_err(e)?;
            idx.write().map_err(e)
        }
    }
}
pub fn stage_all(p: &Path) -> Result<(), String> {
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    idx.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None).map_err(e)?;
    idx.update_all(["*"].iter(), None).map_err(e)?;
    idx.write().map_err(e)
}

pub fn diff(p: &Path, file: &str, staged: bool) -> Result<String, String> {
    let repo = open(p)?;
    let mut o = git2::DiffOptions::new();
    o.pathspec(file).include_untracked(true).show_untracked_content(true).recurse_untracked_dirs(true);
    let d = if staged {
        let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
        repo.diff_tree_to_index(head.as_ref(), None, Some(&mut o))
    } else {
        repo.diff_index_to_workdir(None, Some(&mut o))
    }
    .map_err(e)?;
    let mut out = String::new();
    d.print(git2::DiffFormat::Patch, |_, _, l| {
        let c = l.origin();
        if matches!(c, '+' | '-' | ' ') {
            out.push(c);
        }
        out.push_str(&String::from_utf8_lossy(l.content()));
        true
    })
    .map_err(e)?;
    Ok(out)
}

pub const RESCUE: &str = "kiln-rescue";
const RESCUES_KEPT: usize = 30;

pub fn rescue(p: &Path, only: Option<&str>) -> Result<Option<std::path::PathBuf>, String> {
    let repo = open(p)?;
    let files: Vec<String> =
        file_states(p).into_iter().map(|f| f.path).filter(|f| only.is_none_or(|o| o == f) && p.join(f).is_file()).collect();
    if files.is_empty() {
        return Ok(None);
    }
    let root = repo.path().join(RESCUE);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let folder = (0..).map(|n| root.join(format!("{stamp}-{n:03}"))).find(|f| !f.exists()).ok_or("No free rescue folder")?;
    for file in files {
        let to = folder.join(&file);
        let copied = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(p.join(&file), &to).map(|_| ()));
        copied.map_err(|x| format!("Nothing was changed: a safety copy of {file} could not be made ({x})"))?;
    }
    let mut old: Vec<std::path::PathBuf> = std::fs::read_dir(&root).map_err(|x| x.to_string())?.flatten().map(|e| e.path()).collect();
    old.sort();
    for extra in old.iter().take(old.len().saturating_sub(RESCUES_KEPT)) {
        let _ = std::fs::remove_dir_all(extra);
    }
    Ok(Some(folder))
}

fn restore(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?;
    let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
    let committed = head.as_ref().is_some_and(|t| t.get_path(Path::new(file)).is_ok());
    unstage(p, file)?;
    if !committed {
        let full = p.join(file);
        return if full.is_file() { std::fs::remove_file(full).map_err(|x| x.to_string()) } else { Ok(()) };
    }
    let repo = open(p)?;
    let mut co = git2::build::CheckoutBuilder::new();
    co.force().disable_pathspec_match(true).path(file);
    repo.checkout_head(Some(&mut co)).map_err(e)
}

pub fn discard(p: &Path, file: &str) -> Result<(), String> {
    rescue(p, Some(file))?;
    restore(p, file)
}

pub fn discard_all(p: &Path) -> Result<(), String> {
    if in_merge(p) {
        return merge_abort(p);
    }
    rescue(p, None)?;
    for f in file_states(p) {
        restore(p, &f.path)?;
    }
    Ok(())
}

pub fn has_tracked_changes(p: &Path) -> bool {
    file_states(p).iter().any(|f| !(f.staged.is_none() && f.unstaged == Some('A')))
}

pub fn author(repo: &Repository) -> Result<git2::Signature<'static>, String> {
    let configured = repo.signature().ok().map(|s| (s.name().unwrap_or("").to_string(), s.email().unwrap_or("").to_string()));
    let (name, email) = who_commits(crate::team::identity(), configured)?;
    git2::Signature::now(&name, &email).map_err(e)
}

pub fn who_commits(me: Option<crate::team::Member>, configured: Option<(String, String)>) -> Result<(String, String), String> {
    if let Some(me) = me.filter(|m| !m.name.trim().is_empty()) {
        let handle = me.github.trim().trim_start_matches('@').to_string();
        let email = if !me.email.trim().is_empty() {
            me.email.trim().to_string()
        } else if let Some(mail) = configured.as_ref().map(|c| c.1.clone()).filter(|m| !m.is_empty()) {
            mail
        } else if !handle.is_empty() {
            format!("{handle}@users.noreply.github.com")
        } else {
            return Err(format!("Add your e-mail to {} in Team, so your commits can be matched to you", me.name.trim()));
        };
        return Ok((me.name.trim().to_string(), email));
    }
    configured.filter(|c| !c.0.is_empty()).ok_or_else(|| "Choose who you are first: press “Who are you?” at the top of Kiln".to_string())
}

pub fn commit_staged(p: &Path, msg: &str, amend: bool) -> Result<String, String> {
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
    let sig = author(&repo)?;
    let head = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    if amend {
        let c = head.ok_or("Nothing to amend")?;
        let id =
            c.amend(Some("HEAD"), None, Some(&sig), None, if msg.trim().is_empty() { None } else { Some(msg) }, Some(&tree)).map_err(e)?;
        return Ok(id.to_string()[..7].to_string());
    }
    if let Some(h) = &head {
        if h.tree_id() == tree.id() {
            return Err("Nothing staged".into());
        }
    } else if tree.is_empty() {
        return Err("Nothing staged".into());
    }
    let parents: Vec<&git2::Commit> = head.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).map(|i| i.to_string()[..7].to_string()).map_err(e)
}

pub fn revert(p: &Path, hash: &str) -> Result<(), String> {
    let repo = open(p)?;
    let c = repo.find_commit(git2::Oid::from_str(hash).map_err(e)?).map_err(e)?;
    repo.revert(&c, None).map_err(e)?;
    if repo.index().map_err(e)?.has_conflicts() {
        return Err("The revert has conflicts: resolve them, then commit".into());
    }
    Ok(())
}

pub fn reset_hard(p: &Path, rev: &str) -> Result<(), String> {
    rescue(p, None)?;
    let repo = open(p)?;
    let target = repo.revparse_single(rev).map_err(e)?.peel(git2::ObjectType::Commit).map_err(e)?;
    repo.reset(&target, git2::ResetType::Hard, None).map_err(e)?;
    repo.cleanup_state().map_err(e)
}

pub fn revert_commit(p: &Path, rev: &str) -> Result<String, String> {
    if !file_states(p).is_empty() {
        return Err("Commit, stash or discard your changes first".into());
    }
    let repo = open(p)?;
    let target = repo.revparse_single(rev).map_err(e)?.peel_to_commit().map_err(e)?;
    if target.parent_count() > 1 {
        return Err("That is a merge commit: revert it with git on the command line".into());
    }
    repo.revert(&target, None).map_err(e)?;
    if repo.index().map_err(e)?.has_conflicts() {
        repo.cleanup_state().map_err(e)?;
        reset_hard(p, "HEAD")?;
        return Err("Later commits changed the same lines, so this one cannot be reverted by itself. Nothing was changed".into());
    }
    let subject = target.message().and_then(|m| m.lines().next()).unwrap_or("commit").to_string();
    let made = commit_staged(p, &format!("Revert \"{subject}\"\n\nThis reverts commit {}.", target.id()), false);
    repo.cleanup_state().map_err(e)?;
    made
}

pub fn cherry_pick(p: &Path, rev: &str) -> Result<String, String> {
    if !file_states(p).is_empty() {
        return Err("Commit, stash or discard your changes first".into());
    }
    let repo = open(p)?;
    let target = repo.revparse_single(rev).map_err(e)?.peel_to_commit().map_err(e)?;
    if target.parent_count() > 1 {
        return Err("That is a merge commit: pick it with git on the command line".into());
    }
    let head = repo.head().and_then(|h| h.peel_to_commit()).map_err(e)?;
    if head.id() == target.id() || repo.graph_descendant_of(head.id(), target.id()).map_err(e)? {
        return Err("This branch already has that commit".into());
    }
    repo.cherrypick(&target, None).map_err(e)?;
    if repo.index().map_err(e)?.has_conflicts() {
        repo.cleanup_state().map_err(e)?;
        reset_hard(p, "HEAD")?;
        return Err("That commit clashes with this branch, so it cannot be copied by itself. Nothing was changed".into());
    }
    if file_states(p).is_empty() {
        repo.cleanup_state().map_err(e)?;
        return Err("That change is already here. Nothing was changed".into());
    }
    let message = target.message().unwrap_or("commit").trim_end().to_string();
    let made = commit_staged(p, &format!("{message}\n\n(cherry picked from commit {})", target.id()), false);
    repo.cleanup_state().map_err(e)?;
    made
}

pub fn stash_save(p: &Path, msg: &str) -> Result<(), String> {
    let mut repo = open(p)?;
    let sig = author(&repo)?;
    repo.stash_save(&sig, msg, Some(git2::StashFlags::INCLUDE_UNTRACKED)).map(|_| ()).map_err(e)
}
pub fn stash_list(p: &Path) -> Vec<String> {
    let Ok(mut repo) = Repository::open(p) else { return vec![] };
    let mut v = vec![];
    let _ = repo.stash_foreach(|i, m, _| {
        v.push(format!("{i}: {m}"));
        true
    });
    v
}
pub fn stash_pop(p: &Path, index: usize) -> Result<(), String> {
    let mut repo = open(p)?;
    repo.stash_pop(index, None).map_err(e)
}
pub fn stash_drop(p: &Path, index: usize) -> Result<(), String> {
    let mut repo = open(p)?;
    repo.stash_drop(index).map_err(e)
}

pub fn tags(p: &Path) -> Vec<String> {
    open(p).ok().and_then(|r| r.tag_names(None).ok()).map(|t| t.iter().flatten().map(String::from).collect()).unwrap_or_default()
}
pub fn tag_create(p: &Path, name: &str, msg: &str) -> Result<(), String> {
    let repo = open(p)?;
    let obj = repo.head().and_then(|h| h.peel(git2::ObjectType::Commit)).map_err(e)?;
    if msg.trim().is_empty() {
        repo.tag_lightweight(name, &obj, false).map(|_| ()).map_err(e)
    } else {
        let sig = author(&repo)?;
        repo.tag(name, &obj, &sig, msg, false).map(|_| ()).map_err(e)
    }
}
pub fn tag_delete(p: &Path, name: &str) -> Result<(), String> {
    open(p)?.tag_delete(name).map_err(e)
}

pub fn branches(p: &Path) -> Vec<(String, bool)> {
    let Ok(repo) = Repository::open(p) else { return vec![] };
    repo.branches(Some(BranchType::Local))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|(b, _)| Some((b.name().ok()??.to_string(), b.is_head())))
        .collect()
}
pub fn branch_delete(p: &Path, name: &str) -> Result<(), String> {
    let repo = open(p)?;
    let mut b = repo.find_branch(name, BranchType::Local).map_err(e)?;
    if b.is_head() {
        return Err("Switch to another branch first".into());
    }
    b.delete().map_err(e)
}
pub fn branch_rename(p: &Path, old: &str, new: &str) -> Result<(), String> {
    let repo = open(p)?;
    repo.find_branch(old, BranchType::Local).map_err(e)?.rename(new, false).map(|_| ()).map_err(e)
}

#[derive(Debug, PartialEq)]
pub enum Merged {
    UpToDate,
    FastForward,
    Merged(String),
    Conflicts(Vec<String>),
}

pub fn merge(p: &Path, branch: &str) -> Result<Merged, String> {
    if !has_tracked_changes(p) {
        return merge_clean(p, branch);
    }
    let shelf = super::net::shelve(p)?;
    let r = merge_clean(p, branch);
    if !in_merge(p) {
        super::net::put_back(p, &shelf, matches!(r, Ok(Merged::Merged(_) | Merged::FastForward)));
    }
    r
}

fn merge_clean(p: &Path, branch: &str) -> Result<Merged, String> {
    let repo = open(p)?;
    let their = repo.find_branch(branch, BranchType::Local).map_err(e)?.get().peel_to_commit().map_err(e)?;
    let ann = repo.find_annotated_commit(their.id()).map_err(e)?;
    let (an, _) = repo.merge_analysis(&[&ann]).map_err(e)?;
    if an.is_up_to_date() {
        return Ok(Merged::UpToDate);
    }
    if an.is_fast_forward() {
        let name = repo.head().map_err(e)?.name().ok_or("Detached HEAD")?.to_string();
        super::net::forward(&repo, &name, their.id(), "fast-forward")?;
        return Ok(Merged::FastForward);
    }
    if let Err(x) = repo.merge(&[&ann], None, Some(git2::build::CheckoutBuilder::new().safe())) {
        let _ = repo.cleanup_state();
        return Err(format!("The merge could not start. Nothing was changed ({})", x.message()));
    }
    let mut idx = repo.index().map_err(e)?;
    if idx.has_conflicts() {
        combine_all(p);
        idx.read(true).map_err(e)?;
    }
    if idx.has_conflicts() {
        let c: Vec<String> = idx
            .conflicts()
            .map_err(e)?
            .flatten()
            .filter_map(|c| c.our.or(c.their).or(c.ancestor).and_then(|x| String::from_utf8(x.path).ok()))
            .collect();
        return Ok(Merged::Conflicts(c));
    }
    let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
    let sig = author(&repo)?;
    let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
    let id = repo.commit(Some("HEAD"), &sig, &sig, &format!("Merge branch '{branch}'"), &tree, &[&head, &their]).map_err(e)?;
    repo.cleanup_state().map_err(e)?;
    Ok(Merged::Merged(id.to_string()[..7].to_string()))
}
pub fn merge_abort(p: &Path) -> Result<(), String> {
    rescue(p, None)?;
    let repo = open(p)?;
    repo.cleanup_state().map_err(e)?;
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).map_err(e)
}
pub fn in_merge(p: &Path) -> bool {
    open(p).map(|r| r.state() != git2::RepositoryState::Clean).unwrap_or(false)
}

pub fn resolve(p: &Path, file: &str, side: &str) -> Result<(), String> {
    rescue(p, Some(file))?;
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    let want = if side == "theirs" { 3 } else { 2 };
    if let Some(other) = idx.get_path(Path::new(file), 5 - want)
        && let Ok(blob) = repo.find_blob(other.id)
    {
        let label = if want == 3 { "mine" } else { "theirs" };
        let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let folder = repo.path().join(RESCUE).join(format!("{stamp}-not-kept"));
        let to = folder.join(Path::new(file).parent().unwrap_or(Path::new(""))).join(format!("{label}-{name}"));
        to.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&to, blob.content()))
            .map_err(|x| format!("Nothing was changed: the other version of {file} could not be kept ({x})"))?;
    }
    let Some(entry) = idx.get_path(Path::new(file), want) else {
        if p.join(file).is_file() {
            std::fs::remove_file(p.join(file)).map_err(|x| x.to_string())?;
        }
        idx.conflict_remove(Path::new(file)).map_err(e)?;
        return idx.write().map_err(e);
    };
    let blob = repo.find_blob(entry.id).map_err(e)?;
    std::fs::write(p.join(file), blob.content()).map_err(|x| x.to_string())?;
    idx.conflict_remove(Path::new(file)).map_err(e)?;
    idx.add_path(Path::new(file)).map_err(e)?;
    idx.write().map_err(e)
}
pub fn auto_combine(p: &Path) -> usize {
    combine_all(p).0
}
pub fn combine_all(p: &Path) -> (usize, Vec<String>) {
    let Ok(repo) = open(p) else { return (0, vec![]) };
    let Ok(idx) = repo.index() else { return (0, vec![]) };
    let mut files: Vec<String> = idx
        .conflicts()
        .map(|c| c.flatten().filter_map(|c| c.our.or(c.their).or(c.ancestor).and_then(|x| String::from_utf8(x.path).ok())).collect())
        .unwrap_or_default();
    files.dedup();
    let mut notes = vec![];
    let mut done = 0;
    for f in &files {
        match combine_conflict(p, f) {
            Ok(note) => {
                done += 1;
                if !note.is_empty() {
                    notes.push(format!("{f}: {note}"));
                }
            }
            Err(x) => notes.push(format!("{f}: {x}")),
        }
    }
    (done, notes)
}
pub fn can_combine(_file: &str) -> bool {
    true
}
fn merge_one(file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<(Vec<u8>, String), String> {
    #[cfg(feature = "m-engine")]
    if [".tscn", ".tres", ".escn"].iter().any(|x| file.ends_with(x))
        && let (Ok(b), Ok(m), Ok(t)) = (std::str::from_utf8(base.unwrap_or(b"")), std::str::from_utf8(mine), std::str::from_utf8(theirs))
        && let Ok(merged) = crate::tabs::engine::merge::merge_scene(b, m, t)
    {
        return Ok((merged.text.into_bytes(), merged.notes.join("; ")));
    }
    let (bytes, report) = super::kiln_merge::merge_file(file, base, mine, theirs)?;
    Ok((bytes, report.summary()))
}
pub fn combine_conflict(p: &Path, file: &str) -> Result<String, String> {
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    let side = |stage: i32| -> Option<Vec<u8>> {
        let entry = idx.get_path(Path::new(file), stage)?;
        Some(repo.find_blob(entry.id).ok()?.content().to_vec())
    };
    let (base, mine, theirs) = (side(1), side(2), side(3));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let keep = |label: &str, bytes: &[u8]| {
        let to = repo
            .path()
            .join(RESCUE)
            .join(format!("{stamp}-merged"))
            .join(Path::new(file).parent().unwrap_or(Path::new("")))
            .join(format!("{label}-{name}"));
        let _ = to.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(to, bytes);
    };
    let (merged, note) = match (&mine, &theirs) {
        (Some(m), Some(t)) => {
            keep("mine", m);
            keep("theirs", t);
            merge_one(file, base.as_deref(), m, t)?
        }
        (Some(m), None) => (m.clone(), "they deleted it, you changed it: kept yours".into()),
        (None, Some(t)) => (t.clone(), "you deleted it, they changed it: kept theirs".into()),
        (None, None) => return Err("No version to keep".into()),
    };
    crate::util::files::save_file(p.join(file), &merged).map_err(|x| x.to_string())?;
    idx.conflict_remove(Path::new(file)).map_err(e)?;
    idx.add_path(Path::new(file)).map_err(e)?;
    idx.write().map_err(e)?;
    Ok(note)
}

pub fn conflict_text(p: &Path, file: &str) -> String {
    std::fs::read_to_string(p.join(file)).unwrap_or_default()
}
pub fn mark_resolved(p: &Path, file: &str) -> Result<(), String> {
    let repo = open(p)?;
    let mut idx = repo.index().map_err(e)?;
    let _ = idx.conflict_remove(Path::new(file));
    idx.add_path(Path::new(file)).map_err(e)?;
    idx.write().map_err(e)
}
pub fn finish_merge(p: &Path, msg: &str) -> Result<String, String> {
    let repo = open(p)?;
    if repo.index().map_err(e)?.has_conflicts() {
        return Err("Resolve every conflicted file first".into());
    }
    let mut idx = repo.index().map_err(e)?;
    let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
    let sig = author(&repo)?;
    let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
    let mut parents = vec![head];
    if let Ok(m) = repo.find_reference("MERGE_HEAD").and_then(|r| r.peel_to_commit()) {
        parents.push(m);
    }
    let refs: Vec<&git2::Commit> = parents.iter().collect();
    let id = repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &refs).map_err(e)?;
    repo.cleanup_state().map_err(e)?;
    Ok(id.to_string()[..7].to_string())
}

pub fn rebase(p: &Path, onto: &str) -> Result<String, String> {
    let repo = open(p)?;
    let up = repo.find_branch(onto, BranchType::Local).map_err(e)?.get().peel_to_commit().map_err(e)?;
    let upa = repo.find_annotated_commit(up.id()).map_err(e)?;
    let mut rb = repo.rebase(None, Some(&upa), None, None).map_err(e)?;
    let sig = author(&repo)?;
    let mut n = 0;
    while let Some(op) = rb.next() {
        op.map_err(e)?;
        if repo.index().map_err(e)?.has_conflicts() {
            let _ = rb.abort();
            return Err("The rebase hit a conflict and was cancelled; merge instead".into());
        }
        rb.commit(None, &sig, None).map_err(e)?;
        n += 1;
    }
    rb.finish(Some(&sig)).map_err(e)?;
    Ok(format!("Rebased {n} commit(s) onto {onto}"))
}

pub fn amend_message(p: &Path) -> String {
    let Ok(r) = Repository::open(p) else { return String::new() };
    let Ok(h) = r.head() else { return String::new() };
    let Ok(c) = h.peel_to_commit() else { return String::new() };
    c.message().map(|m| m.trim().to_string()).unwrap_or_default()
}

pub const GITIGNORES: &[(&str, &str)] = &[
    ("Godot", ".godot/\n*.translation\n.import/\nexport.cfg\nexport_presets.cfg\n.mono/\ndata_*/\nbuilds/\n"),
    ("Rust", "/target\n**/*.rs.bk\n"),
    ("Python", "__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.env\ndist/\n*.egg-info/\n"),
    ("Node", "node_modules/\ndist/\n.env\n*.log\n"),
    ("Unity", "[Ll]ibrary/\n[Tt]emp/\n[Oo]bj/\n[Bb]uild/\n[Ll]ogs/\n.vs/\n*.csproj\n*.sln\n"),
    ("Web", "node_modules/\ndist/\n.cache/\n.env\n"),
];
pub const LICENSES: &[(&str, &str)] = &[
    (
        "MIT",
        "MIT License\n\nCopyright (c) {year} {name}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.\n",
    ),
    (
        "CC0-1.0",
        "CC0 1.0 Universal\n\nCopyright (c) {year} {name} dedicates this work to the public domain worldwide, to the extent permitted by law. See https://creativecommons.org/publicdomain/zero/1.0/legalcode for the full text.\n",
    ),
    (
        "Proprietary",
        "Copyright (c) {year} {name}. All rights reserved.\n\nNo part of this project may be copied, modified or distributed without written permission from the copyright holder.\n",
    ),
];
pub fn add_ignore_and_license(p: &Path, ignore: Option<&str>, license: Option<&str>, owner: &str) -> Result<(), String> {
    if let Some(i) = ignore {
        let t = GITIGNORES.iter().find(|g| g.0 == i).ok_or("Unknown .gitignore template")?.1;
        let f = p.join(".gitignore");
        let old = std::fs::read_to_string(&f).unwrap_or_default();
        let mut out = old.clone();
        for l in t.lines() {
            if !old.lines().any(|x| x == l) {
                out.push_str(l);
                out.push('\n');
            }
        }
        crate::util::files::save_file(f, out).map_err(|x| x.to_string())?;
    }
    if let Some(l) = license {
        let t = LICENSES.iter().find(|g| g.0 == l).ok_or("Unknown licence")?.1;
        let year = 1970 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952;
        std::fs::write(p.join("LICENSE"), t.replace("{year}", &year.to_string()).replace("{name}", owner)).map_err(|x| x.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/vcs/tests.rs"]
mod tests;
