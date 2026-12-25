use super::shelf;
use crate::platform::{git, github};
use anyhow::{Context, Result, bail};
use std::{collections::HashMap, path::Path};

fn has_origin(path: &Path) -> Result<()> {
    git::remote_url(path, "origin").map(|_| ()).context("No remote named origin")
}

pub fn fetch(path: &Path) -> Result<()> {
    has_origin(path)?;
    git::run(path, &["fetch", "-q", "origin"]).map(|_| ())
}

fn arrived(path: &Path, from: &str, to: &str) -> String {
    let team = crate::team::load();
    let mut people: Vec<String> = vec![];
    let commits = git::log(path, &["-n", "500", &format!("{from}..{to}")]);
    for c in &commits {
        let who = team
            .who(&c.email)
            .or_else(|| team.who(&c.author))
            .map_or(c.author.clone(), |m| if m.name == team.me { "you".to_string() } else { m.name.clone() });
        if !people.contains(&who) {
            people.push(who);
        }
    }
    let Some(newest) = commits.first() else { return String::new() };
    arrived_text(commits.len(), &people, newest.subject.trim())
}

pub fn arrived_text(count: usize, people: &[String], newest: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    let mut out = format!("{count} commit{s} from {}", people.join(", "));
    if !newest.is_empty() {
        out.push_str(&format!(": \"{newest}\""));
        if count > 1 {
            out.push_str(&format!(" (+{} more)", count - 1));
        }
    }
    out
}

pub fn pull(path: &Path) -> Result<String> {
    let _held = shelf::hold();
    super::vcs::ready(path)?;
    shelf::settle(path)?;
    let done = pull_with(path);
    if super::vcs::in_merge(path) {
        let aside = "Your uncommitted work is set aside. It comes back when you finish or cancel the merge";
        return if shelf::filled(path) { done.context(aside) } else { done };
    }
    let Some(notes) = shelf::put_back(path) else { return done };
    let notes = notes.join(" · ");
    match done {
        Ok(m) if notes.is_empty() => Ok(format!("{m}; {KEPT}")),
        Ok(m) => Ok(format!("{m}; {KEPT}: {notes}")),
        Err(e) if notes.is_empty() => Err(e),
        Err(e) => Err(e.context(notes)),
    }
}
const KEPT: &str = "your work in progress was kept and combined with theirs";

fn pull_with(path: &Path) -> Result<String> {
    fetch(path)?;
    let branch = git::branch(path).context("Detached HEAD")?;
    let theirs = git::line(path, &["rev-parse", "-q", "--verify", "@{upstream}"])
        .or_else(|| git::commit_id(path, &format!("refs/remotes/origin/{branch}")))
        .with_context(|| format!("The branch {branch} is not on the server yet. Press Push to put it there"))?;
    if git::succeeds(path, &["merge-base", "--is-ancestor", &theirs, "HEAD"]) {
        return Ok("Already up to date".into());
    }
    let ahead = !git::succeeds(path, &["merge-base", "--is-ancestor", "HEAD", &theirs]);
    let larger = git::larger(path);
    if larger.is_none() {
        shelf::fill(path)?;
    } else if let Some(why) = super::vcs::no_pull(larger.as_deref(), ahead as usize, 1) {
        bail!(why);
    }
    let head = git::commit_id(path, "HEAD").context("Make a first commit first")?;
    if ahead {
        let (left, combined) = super::vcs::start_merge(path, &theirs, "pull")?;
        if !left.is_empty() {
            bail!(
                "You and a teammate both changed {}. Open Git Tracker to pick whose version wins there, or fix it by hand",
                left.join(", ")
            );
        }
        let news = arrived(path, &head, &theirs);
        super::vcs::commit_merge(path, "Merge remote changes")?;
        let extra = if combined.is_empty() { String::new() } else { format!(". Combined by Kiln: {}", combined.join(" · ")) };
        return Ok(format!("Pulled and merged {news}{extra}"));
    }
    let news = arrived(path, &head, &theirs);
    // From the top, so that the store of every project in it is ready for new files.
    forward(larger.as_deref().unwrap_or(path), &theirs, "pull")?;
    let whole = super::vcs::whole(larger.as_deref());
    Ok(if news.is_empty() { format!("Pulled new commits{whole}") } else { format!("Pulled {news}{whole}") })
}

/// Moves the current branch forward to `to`; git refuses, changing nothing, when uncommitted changes touch the same files.
pub fn forward(path: &Path, to: &str, why: &str) -> Result<()> {
    super::ignored::spare(path, "HEAD", to, why)?;
    crate::project::store::before_git(path, false)?;
    git::run(path, &["merge", "--ff-only", "-q", to])
        .map(|_| ())
        .context("Your uncommitted changes touch the same files. Commit them first, then try again. Nothing was changed")
}

pub fn push(path: &Path) -> Result<String> {
    git::remote_url(path, "origin").context("No remote yet: use Publish to GitHub")?;
    let b = git::branch(path).context("Detached HEAD")?;
    let spec = format!("refs/heads/{b}:refs/heads/{b}");
    let o = git::output(git::command(path).args(["push", "--porcelain", "-u", "origin", &spec]))?;
    if o.status.success() {
        return Ok(format!("Pushed {b}"));
    }
    // --porcelain lists each refused branch as `!\t<from>:<to>\t[rejected] (reason)`.
    let said = String::from_utf8_lossy(&o.stdout);
    let refused = said.lines().find(|l| l.starts_with('!')).map(|l| l.rsplit('\t').next().unwrap_or("").to_string());
    match refused {
        // The server's newest commit was on this branch once, so it was replaced here and nobody else pushed.
        Some(why) if why.contains("non-fast-forward") && was_here(path, &b) => bail!(
            "This branch no longer has commits you pushed before, as they were changed here. Pull to combine both, or push with --force-with-lease in a terminal"
        ),
        Some(why) if why.contains("[rejected]") => bail!("Your team pushed first. Pull their work, then push again"),
        Some(why) => bail!("The server refused the push, so your commits are not shared yet: {why}"),
        None => bail!("{}", git::friendly(&String::from_utf8_lossy(&o.stderr))),
    }
}

/// Whether the commit the server has for `branch` was the tip of the branch here at some time.
fn was_here(path: &Path, branch: &str) -> bool {
    let Some(theirs) = git::commit_id(path, &format!("refs/remotes/origin/{branch}")) else { return false };
    git::run(path, &["log", "-g", "--format=%H", &format!("refs/heads/{branch}"), "--"]).is_ok_and(|all| all.lines().any(|l| l == theirs))
}

pub fn create_repo(token: &str, path: &Path, private: bool) -> Result<String> {
    super::vcs::own_only(path)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let v = github::api(token, "POST", "https://api.github.com/user/repos", Some(serde_json::json!({ "name": name, "private": private })))
        .map_err(anyhow::Error::msg)?;
    let url = v["clone_url"].as_str().context("GitHub did not return a URL")?.to_string();
    git::run(path, &["remote", "add", "origin", &url])?;
    push(path)?;
    Ok(url)
}

pub fn checkout(path: &Path, name: &str) -> Result<()> {
    super::vcs::own_only(path)?;
    // A branch that is only on the server is made here by the switch.
    let id = ["heads", "remotes/origin"].iter().find_map(|place| git::commit_id(path, &format!("refs/{place}/{name}")));
    if let Some(id) = id.filter(|_| git::has_commits(path)) {
        super::ignored::spare(path, "HEAD", &id, "switch")?;
    }
    crate::project::store::before_git(path, false)?;
    git::run(path, &["switch", "-q", name]).map(|_| ()).context("Commit or discard your changes first")
}
pub fn new_branch(path: &Path, name: &str) -> Result<()> {
    if !git::has_commits(path) {
        bail!("Make a first commit before branching");
    }
    super::vcs::own_only(path)?;
    git::run(path, &["switch", "-q", "-c", name]).map(|_| ())
}

pub fn changelog(path: &Path) -> (String, Vec<String>) {
    // Annotated tags point at a tag object: %(*objectname) is the commit behind it.
    let raw = git::run(path, &["for-each-ref", "--format=%(objectname) %(*objectname) %(refname:short)", "refs/tags"]).unwrap_or_default();
    let mut tags: HashMap<String, String> = HashMap::new();
    for l in raw.lines() {
        let mut f = l.splitn(3, ' ');
        let (Some(direct), Some(peeled), Some(name)) = (f.next(), f.next(), f.next()) else { continue };
        tags.insert(if peeled.is_empty() { direct } else { peeled }.to_string(), name.to_string());
    }
    let mut lines = vec![];
    let mut last = String::new();
    for (i, c) in git::log(path, &["-n", "200", "HEAD"]).into_iter().enumerate() {
        if i > 0
            && let Some(t) = tags.get(&c.id)
        {
            last = t.clone();
            break;
        }
        lines.push(format!("- {}", c.subject));
        if lines.len() >= 60 {
            break;
        }
    }
    (last, lines)
}
pub fn version(path: &Path) -> String {
    git::line(path, &["describe", "--tags"]).unwrap_or_else(|| "dev".into())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/net/tests.rs"]
mod tests;
