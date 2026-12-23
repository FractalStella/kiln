use crate::platform::git;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct FileState {
    pub path: String,
    pub staged: Option<char>,
    pub unstaged: Option<char>,
    pub conflicted: bool,
}

pub fn file_states(p: &Path) -> Vec<FileState> {
    #[cfg(feature = "m-engine")]
    crate::modules::forge::tabs::forge::newgame::tidy_git_once(p);
    super::kiln_merge::install_driver_once(p);
    let Ok(status) = git::status(p) else { return vec![] };
    let store = format!("{}/", crate::project::store::DIR);
    status
        .changes
        .into_iter()
        // The project store is Kiln's own: it is staged and sealed with the documents, never by hand.
        .filter(|c| !(c.path.starts_with(&store) || c.path.contains(&format!("/{store}"))))
        .map(|c| {
            // Untracked files count as added in the working tree; a type change counts as a change.
            let shown = |x: Option<char>| match x {
                Some('?') => Some('A'),
                Some('T') => Some('M'),
                other => other,
            };
            FileState { path: c.path, staged: shown(c.staged), unstaged: shown(c.unstaged), conflicted: c.conflicted }
        })
        .collect()
}

/// One file only, to set up tests: the commit form stages everything and takes out what is not ticked.
#[cfg(test)]
pub fn stage(p: &Path, file: &str) -> Result<()> {
    // -A stages a deleted file as a deletion too.
    git::run(p, &["add", "-A", "--", file])?;
    if crate::suite::module_for(Path::new(file)).is_some() {
        crate::project::store::stage_with(p);
    }
    Ok(())
}
pub fn unstage(p: &Path, file: &str) -> Result<()> {
    if git::has_commits(p) {
        git::run(p, &["reset", "-q", "HEAD", "--", file]).map(|_| ())
    } else {
        git::run(p, &["rm", "--cached", "-q", "--ignore-unmatch", "--", file]).map(|_| ())
    }
}
pub fn stage_all(p: &Path) -> Result<()> {
    git::run(p, &["add", "-A"]).map(|_| ())
}

pub fn diff(p: &Path, file: &str, staged: bool) -> Result<String> {
    let untracked = !staged && git::status(p)?.changes.iter().any(|c| c.path == file && c.unstaged == Some('?'));
    if untracked {
        // git diff leaves new files out: show the whole file as added lines.
        let text = std::fs::read_to_string(p.join(file)).unwrap_or_default();
        let mut out = format!("@@ -0,0 +1,{} @@\n", text.lines().count());
        for l in text.lines() {
            out.push('+');
            out.push_str(l);
            out.push('\n');
        }
        return Ok(out);
    }
    let mut args = vec!["diff", "--no-color", "--no-ext-diff"];
    if staged {
        args.push("--cached");
    }
    args.extend(["--", file]);
    git::run(p, &args)
}

pub const RESCUE: &str = "kiln-rescue";
const RESCUES_KEPT: usize = 30;

pub fn rescue(p: &Path, only: Option<&str>) -> Result<Option<std::path::PathBuf>> {
    let files: Vec<String> =
        file_states(p).into_iter().map(|f| f.path).filter(|f| only.is_none_or(|o| o == f) && p.join(f).is_file()).collect();
    if files.is_empty() {
        return Ok(None);
    }
    let root = git::git_dir(p)?.join(RESCUE);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let folder = (0..).map(|n| root.join(format!("{stamp}-{n:03}"))).find(|f| !f.exists()).context("No free rescue folder")?;
    for file in files {
        let to = folder.join(&file);
        let copied = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(p.join(&file), &to).map(|_| ()));
        copied.with_context(|| format!("Nothing was changed: a safety copy of {file} could not be made"))?;
    }
    let mut old: Vec<std::path::PathBuf> = std::fs::read_dir(&root)?.flatten().map(|e| e.path()).collect();
    old.sort();
    for extra in old.iter().take(old.len().saturating_sub(RESCUES_KEPT)) {
        let _ = std::fs::remove_dir_all(extra);
    }
    Ok(Some(folder))
}

fn restore(p: &Path, file: &str) -> Result<()> {
    let committed = git::succeeds(p, &["cat-file", "-e", &format!("HEAD:{file}")]);
    unstage(p, file)?;
    if !committed {
        let full = p.join(file);
        return if full.is_file() { Ok(std::fs::remove_file(full)?) } else { Ok(()) };
    }
    git::run(p, &["checkout", "-f", "HEAD", "--", file]).map(|_| ())
}

pub fn discard(p: &Path, file: &str) -> Result<()> {
    rescue(p, Some(file))?;
    restore(p, file)
}

pub fn discard_all(p: &Path) -> Result<()> {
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

/// Who Kiln commits as: the person chosen in Team, else git's own settings.
pub fn author(p: &Path) -> Result<(String, String)> {
    who_commits(crate::team::identity(), git::identity(Some(p))).map_err(anyhow::Error::msg)
}

/// A git command that records commits, tags and stashes as [`author`].
pub fn as_me(p: &Path) -> Result<Command> {
    let (name, email) = author(p)?;
    let mut c = git::command(p);
    c.env("GIT_AUTHOR_NAME", &name).env("GIT_AUTHOR_EMAIL", &email).env("GIT_COMMITTER_NAME", &name).env("GIT_COMMITTER_EMAIL", &email);
    Ok(c)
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
        .ok_or_else(|| "Choose who you are first: press “Who are you?” at the top of Kiln".to_string())
        .map_err(anyhow::Error::msg)
}

fn short_head(p: &Path) -> Result<String> {
    Ok(git::run(p, &["rev-parse", "--short=7", "HEAD"])?.trim().to_string())
}

/// Commits with the message kept as written (lines starting with # too).
fn commit_with(p: &Path, msg: &str, extra: &[&str]) -> Result<String> {
    crate::project::store::before_git(p, true)?;
    let mut c = as_me(p)?;
    c.args(["commit", "-q", "--cleanup=whitespace"]).args(extra).args(["-m", msg]);
    git::run_command(&mut c)?;
    short_head(p)
}

pub fn commit_staged(p: &Path, msg: &str, amend: bool) -> Result<String> {
    if amend {
        if !git::has_commits(p) {
            bail!("Nothing to amend");
        }
        if msg.trim().is_empty() {
            crate::project::store::before_git(p, true)?;
            let mut c = as_me(p)?;
            git::run_command(c.args(["commit", "-q", "--amend", "--no-edit", "--allow-empty"]))?;
            return short_head(p);
        }
        return commit_with(p, msg, &["--amend", "--allow-empty"]);
    }
    // Exit code 0 means the index matches HEAD (or is empty before the first commit).
    if git::succeeds(p, &["diff", "--cached", "--quiet"]) {
        bail!("Nothing staged");
    }
    commit_with(p, msg, &[])
}

pub fn revert(p: &Path, hash: &str) -> Result<()> {
    crate::project::store::before_git(p, false)?;
    let r = git::run_command(as_me(p)?.args(["revert", "--no-commit", hash]));
    crate::project::store::restore_after_revert(p);
    if !git::conflicts(p).is_empty() {
        bail!("The revert has conflicts: resolve them, then commit");
    }
    r.map(|_| ())
}

pub fn reset_hard(p: &Path, rev: &str) -> Result<()> {
    rescue(p, None)?;
    crate::project::store::before_git(p, false)?;
    git::run(p, &["reset", "-q", "--hard", rev])?;
    git::clear_busy(p)
}

fn parent_count(p: &Path, rev: &str) -> Result<usize> {
    let line = git::run(p, &["rev-list", "--parents", "-n", "1", rev])?;
    Ok(line.split_whitespace().count().saturating_sub(1))
}

pub fn revert_commit(p: &Path, rev: &str) -> Result<String> {
    if !file_states(p).is_empty() {
        bail!("Commit, stash or discard your changes first");
    }
    let id = git::commit_id(p, rev).context("No such commit")?;
    if parent_count(p, &id)? > 1 {
        bail!("That is a merge commit: revert it with git on the command line");
    }
    crate::project::store::before_git(p, false)?;
    let started = git::run_command(as_me(p)?.args(["revert", "--no-commit", &id]));
    crate::project::store::restore_after_revert(p);
    if started.is_err() || !git::conflicts(p).is_empty() {
        git::clear_busy(p)?;
        reset_hard(p, "HEAD")?;
        bail!("Later commits changed the same lines, so this one cannot be reverted by itself. Nothing was changed");
    }
    let subject = git::run(p, &["log", "-1", "--format=%s", &id])?.trim().to_string();
    // Without REVERT_HEAD the commit is plainly ours, as before.
    git::clear_busy(p)?;
    let made = commit_staged(p, &format!("Revert \"{subject}\"\n\nThis reverts commit {id}."), false);
    git::clear_busy(p)?;
    made
}

pub fn cherry_pick(p: &Path, rev: &str) -> Result<String> {
    if !file_states(p).is_empty() {
        bail!("Commit, stash or discard your changes first");
    }
    let id = git::commit_id(p, rev).context("No such commit")?;
    if parent_count(p, &id)? > 1 {
        bail!("That is a merge commit: pick it with git on the command line");
    }
    if git::succeeds(p, &["merge-base", "--is-ancestor", &id, "HEAD"]) {
        bail!("This branch already has that commit");
    }
    crate::project::store::before_git(p, false)?;
    let started = git::run_command(as_me(p)?.args(["cherry-pick", "--no-commit", &id]));
    if started.is_err() || !git::conflicts(p).is_empty() {
        git::clear_busy(p)?;
        reset_hard(p, "HEAD")?;
        bail!("That commit clashes with this branch, so it cannot be copied by itself. Nothing was changed");
    }
    if file_states(p).is_empty() {
        git::clear_busy(p)?;
        bail!("That change is already here. Nothing was changed");
    }
    let message = git::run(p, &["log", "-1", "--format=%B", &id])?.trim_end().to_string();
    // Without CHERRY_PICK_HEAD git would credit the original author; the copy is ours, as before.
    git::clear_busy(p)?;
    let made = commit_staged(p, &format!("{message}\n\n(cherry picked from commit {id})"), false);
    git::clear_busy(p)?;
    made
}

pub fn stash_save(p: &Path, msg: &str) -> Result<()> {
    crate::project::store::before_git(p, false)?;
    let keep_out = crate::project::store::stash_pathspecs(p);
    // Kiln runs git with literal pathspecs; the store exclusion needs pathspec magic.
    git::run_command(
        as_me(p)?.env("GIT_LITERAL_PATHSPECS", "0").args(["stash", "push", "-q", "--include-untracked", "-m", msg, "--"]).args(&keep_out),
    )
    .map(|_| ())
}
pub fn stash_list(p: &Path) -> Vec<String> {
    let raw = git::run(p, &["stash", "list", "--format=%gs"]).unwrap_or_default();
    raw.lines().enumerate().map(|(i, m)| format!("{i}: {m}")).collect()
}
pub fn stash_pop(p: &Path, index: usize) -> Result<()> {
    git::run(p, &["stash", "pop", "-q", &format!("stash@{{{index}}}")]).map(|_| ())
}
pub fn stash_drop(p: &Path, index: usize) -> Result<()> {
    git::run(p, &["stash", "drop", "-q", &format!("stash@{{{index}}}")]).map(|_| ())
}

pub fn tags(p: &Path) -> Vec<String> {
    git::run(p, &["tag", "--list"]).unwrap_or_default().lines().map(String::from).collect()
}
pub fn tag_create(p: &Path, name: &str, msg: &str) -> Result<()> {
    if msg.trim().is_empty() {
        git::run(p, &["tag", "--", name]).map(|_| ())
    } else {
        git::run_command(as_me(p)?.args(["tag", "-a", "-m", msg, "--", name])).map(|_| ())
    }
}
pub fn tag_delete(p: &Path, name: &str) -> Result<()> {
    git::run(p, &["tag", "-d", "--", name]).map(|_| ())
}

/// Local branches, each with true for the one checked out.
pub fn branches(p: &Path) -> Vec<(String, bool)> {
    let raw = git::run(p, &["for-each-ref", "--format=%(HEAD)%(refname:short)", "refs/heads"]).unwrap_or_default();
    raw.lines().filter(|l| l.len() > 1).map(|l| (l[1..].to_string(), l.starts_with('*'))).collect()
}
pub fn branch_delete(p: &Path, name: &str) -> Result<()> {
    if git::branch(p).as_deref() == Some(name) {
        bail!("Switch to another branch first");
    }
    git::run(p, &["branch", "-D", "--", name]).map(|_| ())
}
pub fn branch_rename(p: &Path, old: &str, new: &str) -> Result<()> {
    git::run(p, &["branch", "-m", "--", old, new]).map(|_| ())
}

#[derive(Debug, PartialEq)]
pub enum Merged {
    UpToDate,
    FastForward,
    Merged(String),
    Conflicts(Vec<String>),
}

pub fn merge(p: &Path, branch: &str) -> Result<Merged> {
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

/// Starts a merge of `their` without committing; Kiln's merge driver and [`combine_all`] settle what they can.
/// Returns the files still in conflict and Kiln's notes on the ones it combined.
pub fn start_merge(p: &Path, their: &str, why: &str) -> Result<(Vec<String>, Vec<String>)> {
    crate::project::store::before_git(p, false)?;
    let started = git::output(as_me(p)?.args(["merge", "--no-commit", "--no-ff", "-q", their]))?;
    if !started.status.success() && !git::busy(p) {
        let said = git::friendly(&String::from_utf8_lossy(&started.stderr));
        bail!("The {why} could not start. Nothing was changed ({said})");
    }
    let notes = if git::conflicts(p).is_empty() { vec![] } else { combine_all(p).1 };
    Ok((git::conflicts(p), notes))
}

fn merge_clean(p: &Path, branch: &str) -> Result<Merged> {
    let their = git::commit_id(p, &format!("refs/heads/{branch}")).with_context(|| format!("No branch named {branch}"))?;
    if git::succeeds(p, &["merge-base", "--is-ancestor", &their, "HEAD"]) {
        return Ok(Merged::UpToDate);
    }
    if git::succeeds(p, &["merge-base", "--is-ancestor", "HEAD", &their]) {
        super::net::forward(p, &their)?;
        return Ok(Merged::FastForward);
    }
    let (left, _) = start_merge(p, &their, "merge")?;
    if !left.is_empty() {
        return Ok(Merged::Conflicts(left));
    }
    let id = commit_with(p, &format!("Merge branch '{branch}'"), &[])?;
    git::clear_busy(p)?;
    Ok(Merged::Merged(id))
}
pub fn merge_abort(p: &Path) -> Result<()> {
    rescue(p, None)?;
    git::clear_busy(p)?;
    git::run(p, &["reset", "-q", "--hard", "HEAD"]).map(|_| ())
}
pub fn in_merge(p: &Path) -> bool {
    git::busy(p)
}

fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Keeps a version of a conflicted file in .git/kiln-rescue/<time>-<what>/ as `<label>-<name>`.
fn keep_copy(p: &Path, what: &str, file: &str, label: &str, bytes: &[u8]) -> Result<()> {
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = git::git_dir(p)?.join(RESCUE).join(format!("{}-{what}", stamp()));
    let to = folder.join(Path::new(file).parent().unwrap_or(Path::new(""))).join(format!("{label}-{name}"));
    to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&to, bytes)?;
    Ok(())
}

/// One side of a conflicted file: 1 the common base, 2 mine, 3 theirs.
fn side(p: &Path, stage: u8, file: &str) -> Option<Vec<u8>> {
    git::show(p, &format!(":{stage}:{file}"))
}

pub fn resolve(p: &Path, file: &str, side_name: &str) -> Result<()> {
    rescue(p, Some(file))?;
    let want = if side_name == "theirs" { 3 } else { 2 };
    if let Some(other) = side(p, 5 - want, file) {
        let label = if want == 3 { "mine" } else { "theirs" };
        keep_copy(p, "not-kept", file, label, &other)
            .with_context(|| format!("Nothing was changed: the other version of {file} could not be kept"))?;
    }
    // Both versions exist: merge them the Kiln way with the chosen side winning where you both changed the same
    // spot, so the rest of the other side's work stays (their new item, your other fix).
    if let (Some(chosen), Some(other)) = (side(p, want, file), side(p, 5 - want, file)) {
        if let Ok(merged) = merge_one(file, side(p, 1, file).as_deref(), &chosen, &other) {
            std::fs::write(p.join(file), merged.bytes)?;
            return git::run(p, &["add", "--", file]).map(|_| ());
        }
    }
    let Some(chosen) = side(p, want, file) else {
        if p.join(file).is_file() {
            std::fs::remove_file(p.join(file))?;
        }
        return git::run(p, &["rm", "--cached", "-q", "--ignore-unmatch", "--", file]).map(|_| ());
    };
    std::fs::write(p.join(file), chosen)?;
    git::run(p, &["add", "--", file]).map(|_| ())
}
pub fn auto_combine(p: &Path) -> usize {
    combine_all(p).0
}
pub fn combine_all(p: &Path) -> (usize, Vec<String>) {
    let mut notes = vec![];
    let mut done = 0;
    for f in &git::conflicts(p) {
        match combine_conflict(p, f) {
            Ok(Some(note)) => {
                done += 1;
                if !note.is_empty() {
                    notes.push(format!("{f}: {note}"));
                }
            }
            Ok(None) => {}
            Err(x) => notes.push(format!("{f}: {x:#}")),
        }
    }
    (done, notes)
}
pub fn can_combine(_file: &str) -> bool {
    true
}
/// Kiln's 3-way merge for one file: Godot scenes through Forge's scene merge, everything else through kiln_merge.
pub struct Merge {
    pub bytes: Vec<u8>,
    /// What Kiln did, for the user ("2 new items from both of you kept side by side").
    pub note: String,
    /// Both sides changed the same spot: `bytes` holds yours there, and the user must decide.
    pub clash: bool,
}

pub fn merge_one(file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<Merge> {
    #[cfg(feature = "m-engine")]
    if [".tscn", ".tres", ".escn"].iter().any(|x| file.ends_with(x))
        && let (Ok(b), Ok(m), Ok(t)) = (std::str::from_utf8(base.unwrap_or(b"")), std::str::from_utf8(mine), std::str::from_utf8(theirs))
        && let Ok(merged) = crate::modules::forge::tabs::forge::merge::merge_scene(b, m, t)
    {
        // Every note of the scene merge is a spot where it had to pick a side.
        let clash = !merged.notes.is_empty();
        return Ok(Merge { bytes: merged.text.into_bytes(), note: merged.notes.join("; "), clash });
    }
    let (bytes, report) = super::kiln_merge::merge_file(file, base, mine, theirs)?;
    Ok(Merge { bytes, note: report.summary(), clash: !report.both_changed.is_empty() })
}
pub fn combine_conflict(p: &Path, file: &str) -> Result<Option<String>> {
    let (base, mine, theirs) = (side(p, 1, file), side(p, 2, file), side(p, 3, file));
    let (Some(m), Some(t)) = (&mine, &theirs) else {
        if mine.is_none() && theirs.is_none() {
            bail!("No version to keep");
        }
        return Ok(None);
    };
    let _ = keep_copy(p, "merged", file, "mine", m);
    let _ = keep_copy(p, "merged", file, "theirs", t);
    let merged = merge_one(file, base.as_deref(), m, t);
    match merged {
        Ok(merged) if !merged.clash => {
            crate::util::files::save_file(p.join(file), &merged.bytes)?;
            git::run(p, &["add", "--", file])?;
            Ok(Some(merged.note))
        }
        _ => {
            if let Some(marked) = with_markers(base.as_deref(), m, t) {
                crate::util::files::save_file(p.join(file), &marked)?;
            }
            Ok(None)
        }
    }
}

/// Text a person can fix in an editor: UTF-8, no NUL bytes, not a zip.
pub fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && !bytes.starts_with(b"PK\x03\x04") && std::str::from_utf8(bytes).is_ok()
}

/// git's conflict markers for a clash in a text file (`<<<<<<< yours`, `>>>>>>> theirs`); None when a side is not text.
pub fn with_markers(base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let base = base.unwrap_or(b"");
    if ![base, mine, theirs].iter().all(|b| is_text(b)) {
        return None;
    }
    git::merge_file(base, mine, theirs, ["yours", "common version", "theirs"]).ok().map(|(bytes, _)| bytes)
}

/// Whether a file still has conflict markers (a line starting with <<<<<<<, ======= or >>>>>>>).
pub fn has_markers(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("<<<<<<< ") || l == "=======" || l.starts_with(">>>>>>> "))
}

pub fn conflict_text(p: &Path, file: &str) -> String {
    std::fs::read_to_string(p.join(file)).unwrap_or_default()
}
pub fn mark_resolved(p: &Path, file: &str) -> Result<()> {
    git::run(p, &["add", "--", file]).map(|_| ())
}
pub fn finish_merge(p: &Path, msg: &str) -> Result<String> {
    if !git::conflicts(p).is_empty() {
        bail!("Resolve every conflicted file first");
    }
    let id = commit_with(p, msg, &["--allow-empty"])?;
    git::clear_busy(p)?;
    Ok(id)
}

pub fn rebase(p: &Path, onto: &str) -> Result<String> {
    crate::project::store::before_git(p, false)?;
    let count = git::run(p, &["rev-list", "--count", &format!("refs/heads/{onto}..HEAD")])?.trim().parse::<usize>().unwrap_or(0);
    if git::run_command(as_me(p)?.args(["rebase", "-q", &format!("refs/heads/{onto}")])).is_err() {
        let _ = git::run(p, &["rebase", "--abort"]);
        bail!("The rebase hit a conflict and was cancelled; merge instead");
    }
    Ok(format!("Rebased {count} commit(s) onto {onto}"))
}

pub fn amend_message(p: &Path) -> String {
    git::run(p, &["log", "-1", "--format=%B"]).map(|m| m.trim().to_string()).unwrap_or_default()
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
pub fn add_ignore_and_license(p: &Path, ignore: Option<&str>, license: Option<&str>, owner: &str) -> Result<()> {
    if let Some(i) = ignore {
        let t = GITIGNORES.iter().find(|g| g.0 == i).context("Unknown .gitignore template")?.1;
        let f = p.join(".gitignore");
        let old = std::fs::read_to_string(&f).unwrap_or_default();
        let mut out = old.clone();
        for l in t.lines() {
            if !old.lines().any(|x| x == l) {
                out.push_str(l);
                out.push('\n');
            }
        }
        crate::util::files::save_file(f, out)?;
    }
    if let Some(l) = license {
        let t = LICENSES.iter().find(|g| g.0 == l).context("Unknown licence")?.1;
        let year = 1970 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952;
        std::fs::write(p.join("LICENSE"), t.replace("{year}", &year.to_string()).replace("{name}", owner))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/vcs/merge_tests.rs"]
mod merge_tests;
#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/vcs/tests.rs"]
mod tests;
