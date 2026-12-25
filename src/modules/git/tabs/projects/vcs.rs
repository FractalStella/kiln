use super::shelf;
use crate::platform::git;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileState {
    pub path: String,
    /// The old name of a renamed file. Both names go in a commit, or stay out of it, together.
    pub from: Option<String>,
    pub staged: Option<char>,
    pub unstaged: Option<char>,
    pub conflicted: bool,
}

impl FileState {
    /// Whether git already knows the file: a new one is never touched by a merge.
    pub fn tracked(&self) -> bool {
        !self.conflicted && !(self.staged.is_none() && self.unstaged == Some('A'))
    }
}

/// The branch and the changed files, from one `git status`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    pub branch: Option<String>,
    pub head: Option<String>,
    pub files: Vec<FileState>,
}

/// How the project stands, to show: a renamed file is one entry.
pub fn standing(p: &Path) -> Result<Standing> {
    read_status(p, "--find-renames")
}

/// Every changed path. The old name of a renamed file is a deleted file here, and the new one an added file.
pub fn changes(p: &Path) -> Result<Vec<FileState>> {
    Ok(read_status(p, "--no-renames")?.files)
}

/// The old name of each renamed file by its new one, from the same output `git::parse_status` reads, which drops it.
fn old_names(raw: &str) -> std::collections::HashMap<&str, &str> {
    let mut fields = raw.split('\0');
    let mut out = std::collections::HashMap::new();
    while let Some(entry) = fields.next() {
        // `2 <two letters> <seven fields> <path>`, then the old path.
        if entry.starts_with("2 ")
            && let (Some(path), Some(old)) = (entry.splitn(10, ' ').nth(9), fields.next())
        {
            out.insert(path, old);
        }
    }
    out
}

fn read_status(p: &Path, renames: &str) -> Result<Standing> {
    #[cfg(feature = "m-engine")]
    crate::modules::forge::tabs::forge::newgame::tidy_git_once(p);
    let prefix = git::prefix(p)?;
    if prefix.is_empty() {
        super::kiln_merge::install_driver_once(p);
    }
    let mut args = vec!["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", renames];
    args.extend(git::only(&prefix));
    let raw = git::run(p, &args)?;
    let (status, old) = (git::parse_status(&raw), old_names(&raw));
    let store = format!("{}/", crate::project::store::DIR);
    let files = status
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
            let from = old.get(c.path.as_str()).map(|name| git::inside(&prefix, name));
            let path = git::inside(&prefix, &c.path);
            FileState { path, from, staged: shown(c.staged), unstaged: shown(c.unstaged), conflicted: c.conflicted }
        })
        .collect();
    Ok(Standing { branch: status.branch, head: status.head, files })
}

#[cfg(test)]
pub fn file_states(p: &Path) -> Vec<FileState> {
    changes(p).unwrap()
}

/// Why something that changes a whole repository is not done from a project that is one folder of it.
pub fn too_wide(top: &Path) -> String {
    format!("This works on the whole repository in {}, and this project is only one folder of it. {ELSEWHERE}", top.display())
}
const ELSEWHERE: &str = "Open that folder as a project (Open a folder, on Home) or use a terminal";

/// What the list of conflicts says when none are left in the project's folder of a larger repository.
pub fn merge_too_wide(top: &Path) -> String {
    format!(
        "No conflicts are left in this project. To finish or cancel the merge, open {} as a project (Open a folder, on Home) or use a terminal",
        top.display()
    )
}

/// Why a pull is off: in a larger repository it can move the branch forward, but not merge.
pub fn no_pull(larger: Option<&Path>, ahead: usize, behind: usize) -> Option<String> {
    let top = larger.filter(|_| ahead > 0 && behind > 0)?;
    Some(format!(
        "You and your team both have new commits, so this pull is a merge of the whole repository in {}. {ELSEWHERE}",
        top.display()
    ))
}

/// What push and pull add to their words in a larger repository: they work on the branch, so on every folder of it.
pub fn whole(larger: Option<&Path>) -> String {
    larger.map(|top| format!(", for all of {}", top.display())).unwrap_or_default()
}

/// Refuses what cannot be limited to the project's folder in a larger repository.
pub fn own_only(p: &Path) -> Result<()> {
    if let Some(top) = git::larger(p) {
        bail!(too_wide(&top));
    }
    Ok(())
}

/// Refuses while there is uncommitted work, for what would mix with it.
pub fn nothing_open(p: &Path) -> Result<()> {
    if !changes(p)?.is_empty() {
        bail!("Commit, stash or discard your changes first");
    }
    Ok(())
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
#[cfg(test)]
pub fn stage_all(p: &Path) -> Result<()> {
    git::run(p, &["add", "-A"]).map(|_| ())
}

/// Puts exactly the files of `ticked` in the next commit. Files that changed since the list was shown stay out, but
/// what a merge brought (`merging`) is part of it in any case.
pub fn stage_only(p: &Path, ticked: &std::collections::BTreeSet<&str>, merging: bool) -> Result<()> {
    let mut add = vec![];
    for f in changes(p)? {
        if !ticked.contains(f.path.as_str()) {
            if f.staged.is_some() && !merging {
                unstage(p, &f.path)?;
            }
        } else if f.unstaged.is_some() {
            add.extend(f.path.bytes().chain([0]));
        }
    }
    if !add.is_empty() {
        git::run_with_input(p, &["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"], &add)?;
    }
    Ok(())
}

/// What a commit of the whole file would change in it. `from` is the old name of a renamed one.
pub fn diff(p: &Path, file: &str, from: Option<&str>) -> Result<String> {
    let args = ["ls-files", "--error-unmatch", "--", file];
    let new = p.join(file).is_file() && !git::succeeds(p, &args);
    if new {
        // git diff leaves new files out: show the whole file as added lines.
        let bytes = std::fs::read(p.join(file))?;
        let text = String::from_utf8_lossy(&bytes);
        if text.is_empty() {
            return Ok(String::new());
        }
        let mut out = format!("@@ -0,0 +1,{} @@\n", text.lines().count());
        for l in text.lines() {
            out.push('+');
            out.push_str(l);
            out.push('\n');
        }
        return Ok(out);
    }
    let against = if git::has_commits(p) { "HEAD" } else { "--cached" };
    let renames = if from.is_some() { "--find-renames" } else { "--no-renames" };
    let args = ["diff", "--no-color", "--no-ext-diff", renames, against, "--", file];
    git::run(p, &args.into_iter().chain(from).collect::<Vec<_>>())
}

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

fn restore(p: &Path, file: &str) -> Result<()> {
    let committed = git::succeeds(p, &["cat-file", "-e", &format!("HEAD:./{file}")]);
    unstage(p, file)?;
    if !committed {
        let full = p.join(file);
        return if full.is_file() { Ok(std::fs::remove_file(full)?) } else { Ok(()) };
    }
    git::run(p, &["checkout", "-f", "HEAD", "--", file]).map(|_| ())
}

/// Puts a file back to the last commit. A renamed one gets its old name back.
pub fn discard(p: &Path, file: &str) -> Result<()> {
    rescue(p, Some(file))?;
    let from = standing(p)?.files.into_iter().find(|f| f.path == file).and_then(|f| f.from);
    // The new name goes first: where names that differ only in case are one file, the old one comes back after it.
    restore(p, file)?;
    match from {
        // A new file that took the old name is another entry, which nobody asked to discard.
        Some(from) if p.join(&from).exists() => unstage(p, &from),
        Some(from) => restore(p, &from),
        None => Ok(()),
    }
}

pub fn discard_all(p: &Path) -> Result<()> {
    if in_merge(p) {
        return merge_abort(p);
    }
    rescue(p, None)?;
    for f in changes(p)? {
        restore(p, &f.path)?;
    }
    Ok(())
}

#[cfg(test)]
pub fn has_tracked_changes(p: &Path) -> bool {
    file_states(p).iter().any(FileState::tracked)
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
        .ok_or_else(|| "Choose who you are first: press “Who are you?” in Changes".to_string())
        .map_err(anyhow::Error::msg)
}

fn short_head(p: &Path) -> Result<String> {
    Ok(git::run(p, &["rev-parse", "--short=7", "HEAD"])?.trim().to_string())
}

/// Runs a prepared `git commit`. In a larger repository it takes only what is staged in the project's folder: what is
/// staged elsewhere stays staged.
fn run_commit(p: &Path, c: &mut Command) -> Result<String> {
    let index = own_index(p)?;
    if let Some(index) = &index {
        c.env("GIT_INDEX_FILE", index);
    }
    git::run_command(c)?;
    short_head(p)
}

/// A copy of the index in which only the project's folder of a larger repository has staged changes. None when that is
/// so already. (`git commit --only` takes the files from the disk: one that is staged to leave the repository and stays
/// in the folder would be committed as it is there.)
fn own_index(p: &Path) -> Result<Option<tempfile::TempPath>> {
    let prefix = git::prefix(p)?;
    if prefix.is_empty() {
        return Ok(None);
    }
    if git::busy(p) {
        // The commit that ends a merge holds what it brought to every folder.
        bail!(too_wide(&git::toplevel(p).unwrap_or_default()));
    }
    let staged = ["diff", "--cached", "--raw", "--no-abbrev", "--no-renames", "--no-relative", "--ignore-submodules=none", "-z"];
    let staged = git::run_bytes(p, &staged)?;
    let mut before = vec![];
    let mut parts = staged.split(|b| *b == 0);
    // Each is `:old-mode new-mode old-id new-id status`, then the path from the top of the repository.
    while let (Some(what), Some(path)) = (parts.next(), parts.next()) {
        let what = String::from_utf8_lossy(what);
        let mut what = what.trim_start_matches(':').split(' ');
        let (Some(mode), Some(id), Some(status)) = (what.next(), what.nth(1), what.nth(1)) else { bail!("git gave an unknown list") };
        // git refuses the commit itself while a file is unsettled (U).
        if status != "U" && !path.starts_with(prefix.as_bytes()) {
            before.extend(format!("{mode} {id}\t").bytes().chain(path.iter().copied()).chain([0]));
        }
    }
    if before.is_empty() {
        return Ok(None);
    }
    let dir = git::git_dir(p)?;
    let index = tempfile::Builder::new().prefix("kiln-index-").tempfile_in(&dir)?.into_temp_path();
    std::fs::copy(dir.join("index"), &index)?;
    git::run_command_with_input(git::command(p).env("GIT_INDEX_FILE", &index).args(["update-index", "-z", "--index-info"]), &before)?;
    Ok(Some(index))
}

/// Refuses to change the last commit when other folders of a larger repository are in it too.
pub fn last_is_ours(p: &Path) -> Result<()> {
    let prefix = git::prefix(p)?;
    if prefix.is_empty() {
        return Ok(());
    }
    let files = git::run(p, &["diff-tree", "-r", "--root", "--no-commit-id", "--name-only", "--no-renames", "-z", "HEAD"])?;
    if parent_count(p, "HEAD")? > 1 {
        bail!("The last commit is a merge, so it cannot be changed here. Make a new commit instead");
    }
    if !files.split('\0').filter(|f| !f.is_empty()).all(|f| f.starts_with(&prefix)) {
        bail!("The last commit also changes files outside this project, so it cannot be changed here. Make a new commit instead");
    }
    Ok(())
}

/// Commits with the message kept as written (lines starting with # too).
fn commit_with(p: &Path, msg: &str, extra: &[&str]) -> Result<String> {
    crate::project::store::before_git(p, true)?;
    let mut c = as_me(p)?;
    c.args(["commit", "-q", "--cleanup=whitespace"]).args(extra).args(["-m", msg]);
    run_commit(p, &mut c)
}

pub fn commit_staged(p: &Path, msg: &str, amend: bool) -> Result<String> {
    if amend {
        if !git::has_commits(p) {
            bail!("Nothing to amend");
        }
        last_is_ours(p)?;
        if msg.trim().is_empty() {
            crate::project::store::before_git(p, true)?;
            let mut c = as_me(p)?;
            return run_commit(p, c.args(["commit", "-q", "--amend", "--no-edit", "--allow-empty"]));
        }
        return commit_with(p, msg, &["--amend", "--allow-empty"]);
    }
    // Exit code 0 means the index matches HEAD (or is empty before the first commit).
    let prefix = git::prefix(p)?;
    let mut args = vec!["diff", "--cached", "--quiet"];
    args.extend(git::only(&prefix));
    if git::succeeds(p, &args) {
        bail!("Nothing staged");
    }
    commit_with(p, msg, &[])
}

pub fn reset_hard(p: &Path, rev: &str) -> Result<()> {
    own_only(p)?;
    let _held = shelf::hold();
    rescue(p, None)?;
    crate::project::store::before_git(p, false)?;
    git::run(p, &["reset", "-q", "--hard", rev])?;
    git::clear_busy(p)?;
    shelf::give_back(p);
    Ok(())
}

fn parent_count(p: &Path, rev: &str) -> Result<usize> {
    let line = git::run(p, &["rev-list", "--parents", "-n", "1", rev])?;
    Ok(line.split_whitespace().count().saturating_sub(1))
}

pub fn revert_commit(p: &Path, rev: &str) -> Result<String> {
    own_only(p)?;
    nothing_open(p)?;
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
    own_only(p)?;
    nothing_open(p)?;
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
    if changes(p)?.is_empty() {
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
    own_only(p)?;
    crate::project::store::before_git(p, false)?;
    let keep_out = crate::project::store::stash_pathspecs(p);
    // Kiln runs git with literal pathspecs; the store exclusion needs pathspec magic.
    git::run_command(
        as_me(p)?.env("GIT_LITERAL_PATHSPECS", "0").args(["stash", "push", "-q", "--include-untracked", "-m", msg, "--"]).args(&keep_out),
    )
    .map(|_| ())
}
/// Changes stored for later. `id` is the commit git keeps them in: their place moves with every stash.
#[derive(Clone, Debug, PartialEq)]
pub struct Stash {
    pub id: String,
    pub name: String,
}
pub fn stash_list(p: &Path) -> Vec<Stash> {
    let raw = git::run(p, &["stash", "list", "--format=%H%x1f%gs"]).unwrap_or_default();
    raw.lines().filter_map(|l| l.split_once('\x1f')).map(|(id, name)| Stash { id: id.into(), name: name.into() }).collect()
}
fn stash_ref(p: &Path, id: &str) -> Result<String> {
    let place = stash_list(p).iter().position(|s| s.id == id).context("These changes are not stored any more")?;
    Ok(format!("stash@{{{place}}}"))
}
/// Puts stored changes back in the files. Where they clash with newer work the user decides, and they stay stored.
pub fn stash_pop(p: &Path, id: &str) -> Result<()> {
    own_only(p)?;
    let _held = shelf::hold();
    // Only then is every conflict after it one of the stored changes, and not a file that is being fixed by hand.
    ready(p)?;
    let Err(why) = git::run(p, &["stash", "pop", "-q", &stash_ref(p, id)?]) else { return Ok(()) };
    if git::conflicts(p).is_empty() {
        return Err(why);
    }
    combine_all(p);
    let left = git::conflicts(p);
    if left.is_empty() {
        if !new_files_back(p, id)? {
            bail!(
                "New files among the stored changes are here already with other contents, so they were left alone. The changes stay stored too"
            );
        }
        return stash_drop(p, id);
    }
    bail!("The stored changes and newer ones both touch {}. Choose what to keep in Changes. They stay stored too", left.join(", "))
}
/// Whether the files that were new when the changes were stored are in the project as they were. git keeps them in a
/// third parent of the stash, and leaves out every one that already exists.
fn new_files_back(p: &Path, id: &str) -> Result<bool> {
    let new = format!("{id}^3");
    if !git::succeeds(p, &["rev-parse", "-q", "--verify", &new]) {
        return Ok(true);
    }
    for file in git::run(p, &["ls-tree", "-r", "-z", "--name-only", &new])?.split('\0').filter(|f| !f.is_empty()) {
        if std::fs::read(p.join(file)).ok() != stored(p, &format!("{new}:./{file}"))? {
            return Ok(false);
        }
    }
    Ok(true)
}
pub fn stash_drop(p: &Path, id: &str) -> Result<()> {
    git::run(p, &["stash", "drop", "-q", &stash_ref(p, id)?]).map(|_| ())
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
    own_only(p)?;
    let _held = shelf::hold();
    ready(p)?;
    shelf::settle(p)?;
    shelf::fill(p)?;
    let r = merge_clean(p, branch);
    if !in_merge(p) {
        shelf::give_back(p);
    }
    r
}

/// How many file names a message lists before it only counts the rest.
const NAMED: usize = 5;

/// Refuses what brings in the changes of `range` (two revisions, as `git diff` takes them) while it would replace a file
/// that git ignores here. git itself writes over those without a word, and its `--no-overwrite-ignore` does nothing in a
/// merge of two sides.
pub fn spare_ignored(p: &Path, range: &str, what: &str) -> Result<()> {
    let root = git::toplevel(p).context("Not a git project")?;
    let incoming = git::run(&root, &["diff", "--name-only", "--no-ext-diff", "--no-renames", "--diff-filter=d", "-z", range, "--"])?;
    if incoming.is_empty() {
        return Ok(());
    }
    let ignored = git::run(&root, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard"])?;
    let hit = replaced(&incoming, &ignored);
    if hit.is_empty() {
        return Ok(());
    }
    let more = if hit.len() > NAMED { format!(" and {} more", hit.len() - NAMED) } else { String::new() };
    let names = hit[..hit.len().min(NAMED)].join(", ");
    bail!("The {what} would replace files that git ignores here: {names}{more}. Nothing was changed. Move or delete them, then try again")
}

/// The files of `there` that writing `incoming` would replace, also where one side has a folder with the other's name.
/// Both are lists from git, split by NUL.
fn replaced<'a>(incoming: &str, there: &'a str) -> Vec<&'a str> {
    fn folders(path: &str) -> impl Iterator<Item = &str> {
        path.match_indices('/').map(move |(at, _)| &path[..at])
    }
    let files: std::collections::HashSet<&str> = incoming.split('\0').filter(|f| !f.is_empty()).collect();
    let parents: std::collections::HashSet<&str> = files.iter().flat_map(|f| folders(f)).collect();
    // Another repository inside this one is listed as a folder, `name/`.
    let hit = |f: &str| {
        let name = f.trim_end_matches('/');
        files.contains(name) || name == f && parents.contains(name) || folders(name).any(|d| files.contains(d))
    };
    there.split('\0').filter(|f| !f.is_empty() && hit(f)).collect()
}

/// Starts a merge of `their` without committing; Kiln's merge driver and [`combine_all`] settle what they can.
/// Returns the files still in conflict and Kiln's notes on the ones it combined.
pub fn start_merge(p: &Path, their: &str, why: &str) -> Result<(Vec<String>, Vec<String>)> {
    // Without a common commit git refuses the merge, and says so.
    if git::succeeds(p, &["merge-base", "HEAD", their]) {
        spare_ignored(p, &format!("HEAD...{their}"), why)?;
    }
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
        super::net::forward(p, &their, "merge")?;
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
    if !in_merge(p) {
        bail!("No merge is waiting any more");
    }
    own_only(p)?;
    let _held = shelf::hold();
    rescue(p, None)?;
    git::run(p, &["reset", "-q", "--hard", "HEAD"])?;
    git::clear_busy(p)?;
    shelf::give_back(p);
    Ok(())
}

/// A rebase or bisect that was started on the command line. Only git there can end it.
pub fn elsewhere(p: &Path) -> Option<&'static str> {
    let g = git::git_dir(p).ok()?;
    [("rebase-merge", "rebase"), ("rebase-apply", "rebase"), ("BISECT_LOG", "bisect")]
        .into_iter()
        .find(|(file, _)| g.join(file).exists())
        .map(|(_, name)| name)
}

pub fn in_merge(p: &Path) -> bool {
    elsewhere(p).is_none() && git::busy(p)
}

/// Refuses to start a merge, pull or rebase while something is unfinished.
pub fn ready(p: &Path) -> Result<()> {
    if let Some(name) = elsewhere(p) {
        bail!("A git {name} is not finished. End it in a terminal first");
    }
    if git::busy(p) || !git::conflicts(p).is_empty() {
        bail!("Settle the files that both sides changed first, in Changes of Git Tracker");
    }
    Ok(())
}

pub(super) fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Keeps a version of a conflicted file in .git/kiln-rescue/<time>-<what>/ as `<label>-<name>`.
pub(super) fn keep_copy(p: &Path, what: &str, file: &str, label: &str, bytes: &[u8]) -> Result<()> {
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = git::git_dir(p)?.join(RESCUE).join(format!("{}-{what}", stamp()));
    let to = folder.join(Path::new(file).parent().unwrap_or(Path::new(""))).join(format!("{label}-{name}"));
    to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&to, bytes)?;
    Ok(())
}

/// A version git keeps (`HEAD:./path`, `:2:./path`), with the line endings and the large files it has on disk; None when it
/// is not there.
pub(super) fn stored(p: &Path, spec: &str) -> Result<Option<Vec<u8>>> {
    if !git::succeeds(p, &["cat-file", "-e", spec]) {
        return Ok(None);
    }
    git::run_bytes(p, &["cat-file", "--filters", spec]).map(Some)
}

/// One side of a conflicted file: 1 the common base, 2 mine, 3 theirs.
fn side(p: &Path, stage: u8, file: &str) -> Result<Option<Vec<u8>>> {
    stored(p, &format!(":{stage}:./{file}"))
}

/// Whether a path is a link. Its text in git is where it points to, which must never be written into that file.
pub(super) fn is_link(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|m| m.is_symlink())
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

pub fn resolve(p: &Path, file: &str, side_name: &str) -> Result<()> {
    // Without a conflict git has no versions of it, which would read as deleted on both sides.
    if !git::conflicts(p).iter().any(|f| f == file) {
        bail!("{file} is not a conflict any more. Nothing was changed");
    }
    rescue(p, Some(file))?;
    let want = if side_name == "theirs" { 3 } else { 2 };
    let (chosen, other) = (side(p, want, file)?, side(p, 5 - want, file)?);
    if let Some(other) = &other {
        let [ours, theirs] = versions(in_merge(p));
        let label = if want == 3 { ours } else { theirs };
        keep_copy(p, "not-kept", file, label.copy, other)
            .with_context(|| format!("Nothing was changed: the other version of {file} could not be kept"))?;
    }
    if chosen.is_some() && is_link(&p.join(file)) {
        git::run(p, &["checkout", if want == 3 { "--theirs" } else { "--ours" }, "--", file])?;
        return git::run(p, &["add", "--", file]).map(|_| ());
    }
    // Both versions exist: merge them the Kiln way with the chosen side winning where you both changed the same
    // spot, so the rest of the other side's work stays (their new item, your other fix).
    if let (Some(chosen), Some(other)) = (&chosen, &other)
        && let Ok(merged) = merge_one(file, side(p, 1, file)?.as_deref(), chosen, other)
    {
        std::fs::write(p.join(file), merged.bytes)?;
        return git::run(p, &["add", "--", file]).map(|_| ());
    }
    let Some(chosen) = chosen else {
        if p.join(file).is_file() || is_link(&p.join(file)) {
            std::fs::remove_file(p.join(file))?;
        }
        return git::run(p, &["rm", "--cached", "-q", "--ignore-unmatch", "--", file]).map(|_| ());
    };
    std::fs::write(p.join(file), chosen)?;
    git::run(p, &["add", "--", file]).map(|_| ())
}
/// Combines what a merge outside Kiln left. Only files that nobody wrote since it stopped: one that is being fixed by
/// hand is never written over.
pub fn combine_untouched(p: &Path) -> usize {
    let time = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    let stopped = git::git_dir(p).ok().and_then(|d| time(&d.join("MERGE_HEAD")));
    let mut files = git::conflicts(p);
    files.retain(|f| matches!((time(&p.join(f)), stopped), (Some(file), Some(stopped)) if file <= stopped));
    combine(p, &files).0
}
/// Combines every clashing file, right after git stopped at them.
pub fn combine_all(p: &Path) -> (usize, Vec<String>) {
    combine(p, &git::conflicts(p))
}
fn combine(p: &Path, files: &[String]) -> (usize, Vec<String>) {
    let mut notes = vec![];
    let mut done = 0;
    for f in files {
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
    let (base, mine, theirs) = (side(p, 1, file)?, side(p, 2, file)?, side(p, 3, file)?);
    let (Some(m), Some(t)) = (&mine, &theirs) else {
        if mine.is_none() && theirs.is_none() {
            bail!("No version to keep");
        }
        return Ok(None);
    };
    if is_link(&p.join(file)) {
        return Ok(None);
    }
    let names = versions(in_merge(p));
    let (bytes, note) = match merge_one(file, base.as_deref(), m, t) {
        Ok(merged) if !merged.clash => (merged.bytes, Some(merged.note)),
        _ => match with_markers(base.as_deref(), m, t, &names) {
            Some(marked) => (marked, None),
            None => return Ok(None),
        },
    };
    keep_copy(p, "merged", file, names[0].copy, m)?;
    keep_copy(p, "merged", file, names[1].copy, t)?;
    crate::util::files::save_file(p.join(file), &bytes)?;
    if note.is_some() {
        git::run(p, &["add", "--", file])?;
    }
    Ok(note)
}

/// Text a person can fix in an editor: UTF-8, no NUL bytes, not a zip.
pub fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && !bytes.starts_with(b"PK\x03\x04") && std::str::from_utf8(bytes).is_ok()
}

/// git's conflict markers for a clash in a text file, with the two `names`; None when a side is not text.
pub fn with_markers(base: Option<&[u8]>, mine: &[u8], theirs: &[u8], names: &[Version; 2]) -> Option<Vec<u8>> {
    let base = base.unwrap_or(b"");
    if ![base, mine, theirs].iter().all(|b| is_text(b)) {
        return None;
    }
    let clash = git::OnClash::Mark([names[0].mark, "common version", names[1].mark]);
    git::merge_file(base, mine, theirs, clash).ok().map(|(bytes, _)| bytes)
}

/// Whether a file still has conflict markers (a line starting with <<<<<<< or >>>>>>>). A line of only ======= is
/// also how Markdown underlines a title, so it does not count by itself.
pub fn has_markers(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> "))
}

pub fn conflict_text(p: &Path, file: &str) -> String {
    std::fs::read_to_string(p.join(file)).unwrap_or_default()
}
pub fn mark_resolved(p: &Path, file: &str) -> Result<()> {
    git::run(p, &["add", "--", file]).map(|_| ())
}
/// Refuses while a file is conflicted. Checked before files are staged: git takes a staged file for a settled one.
pub fn all_settled(p: &Path) -> Result<()> {
    if !git::conflicts(p).is_empty() {
        bail!("Resolve every conflicted file first");
    }
    Ok(())
}
/// Commits a merge, without the work that was set aside for it.
pub(super) fn commit_merge(p: &Path, msg: &str) -> Result<String> {
    all_settled(p)?;
    let id = commit_with(p, msg, &["--allow-empty"])?;
    git::clear_busy(p)?;
    Ok(id)
}
/// Commits a merge that had stopped, then puts the work back that was set aside for it.
pub fn finish_merge(p: &Path, msg: &str) -> Result<String> {
    own_only(p)?;
    let _held = shelf::hold();
    let id = commit_merge(p, msg)?;
    shelf::give_back(p);
    Ok(id)
}

pub fn rebase(p: &Path, onto: &str) -> Result<String> {
    own_only(p)?;
    ready(p)?;
    spare_ignored(p, &format!("HEAD..refs/heads/{onto}"), "rebase")?;
    crate::project::store::before_git(p, false)?;
    let count = git::run(p, &["rev-list", "--count", &format!("refs/heads/{onto}..HEAD")])?.trim().parse::<usize>().unwrap_or(0);
    if let Err(why) = git::run_command(as_me(p)?.args(["rebase", "-q", &format!("refs/heads/{onto}")])) {
        // Without a rebase under way it never started, and there is nothing to cancel.
        if elsewhere(p).is_none() {
            return Err(why);
        }
        git::run(p, &["rebase", "--abort"])?;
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
        let old = match std::fs::read_to_string(&f) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            read => read.context("Nothing was changed: .gitignore could not be read")?,
        };
        let mut out = old.clone();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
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
        crate::util::files::save_file(p.join("LICENSE"), t.replace("{year}", &year.to_string()).replace("{name}", owner))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/vcs/larger_tests.rs"]
mod larger_tests;
#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/vcs/merge_tests.rs"]
mod merge_tests;
#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/vcs/tests.rs"]
mod tests;
