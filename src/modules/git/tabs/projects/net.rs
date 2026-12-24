use crate::platform::git;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct ProjCfg {
    pub editor: String,
    pub itch: String,
    pub steam_app: String,
    pub steam_depot: String,
    pub tasks: Vec<Task>,
    pub milestones: Vec<Task>,
    pub last_build: HashMap<String, String>,
    /// The places to put the game online that were added in the Release panel.
    pub places: Vec<String>,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Cfg {
    pub oauth_client: String,
    pub steamcmd: String,
    pub token: String,
    pub login: String,
    pub itch_key: String,
    pub projects: HashMap<String, ProjCfg>,
    pub elsewhere: HashMap<String, PathBuf>,
    /// Projects taken off the list. Their files stay.
    pub hidden: std::collections::BTreeSet<String>,
}

pub fn dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok())
        .map(|d| d.join("projects"))
}
fn stored() -> Cfg {
    dir().and_then(|d| std::fs::read_to_string(d.join("config.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
pub fn load() -> Cfg {
    let mut c = stored();
    c.token = crate::secret::open(&c.token);
    c.itch_key = crate::secret::open(&c.itch_key);
    c
}
pub fn save(c: &Cfg) {
    let before = stored();
    let mut sealed = c.clone();
    sealed.token = crate::secret::seal("github", &c.token, &before.token);
    sealed.itch_key = crate::secret::seal("itch", &c.itch_key, &before.itch_key);
    let c = &sealed;
    if let Some(d) = dir() {
        let _ = std::fs::create_dir_all(&d);
        if let Ok(t) = serde_json::to_string_pretty(c) {
            let f = d.join("config.json");
            let _ = std::fs::write(&f, t);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
            }
        }
    }
}

/// What both clone forms show in the address field, and say about one `clone_ok` refuses.
pub const CLONE_HINT: &str = "https://github.com/someone/their-game";
pub const CLONE_RULE: &str = "Use an address that starts with https://, ssh:// or git@";

pub fn clone_ok(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("ssh://") || url.starts_with("git@")) && !url.contains(char::is_whitespace)
}
pub fn tidy_url(url: &str) -> String {
    let url = url.trim();
    for host in ["https://github.com/", "https://www.github.com/", "http://github.com/", "github.com/"] {
        if let Some(rest) = url.strip_prefix(host) {
            let mut parts = rest.split(['?', '#']).next().unwrap_or("").split('/').filter(|p| !p.is_empty());
            if let (Some(owner), Some(name)) = (parts.next(), parts.next()) {
                return format!("https://github.com/{owner}/{}.git", name.trim_end_matches(".git"));
            }
        }
    }
    url.to_string()
}
pub fn web_url(remote: &str) -> Option<String> {
    let r = remote.trim().trim_end_matches('/').trim_end_matches(".git");
    if r.starts_with("https://") || r.starts_with("http://") {
        let (scheme, rest) = r.split_once("://")?;
        let rest = rest.rsplit_once('@').map_or(rest, |x| x.1);
        return Some(format!("{scheme}://{rest}"));
    }
    let r = r.strip_prefix("ssh://").unwrap_or(r).strip_prefix("git@")?;
    let (host, path) = r.split_once([':', '/'])?;
    Some(format!("https://{host}/{path}"))
}
pub fn repo_name(url: &str) -> String {
    let url = tidy_url(url);
    url.split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("")
        .trim_end_matches(".git")
        .to_string()
}

/// `git clone`, showing git's progress lines in `log`. Logins come from git itself (SSH keys, credential helpers).
pub fn clone(url: &str, dest: &Path) -> Result<()> {
    clone_logged(url, dest, &|_| {})
}
pub fn clone_logged(url: &str, dest: &Path, log: &(dyn Fn(String) + Sync)) -> Result<()> {
    let url = &tidy_url(url);
    if !clone_ok(url) {
        bail!("Use an https:// or ssh (git@host:user/repo) URL");
    }
    log(format!("$ git clone {url} \"{}\"", dest.display()));
    let mut c = git::bare();
    c.args(["clone", "--progress", "--", url]).arg(dest);
    git::run_logged(c, log)?;
    log("Done.".into());
    Ok(())
}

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

pub struct Shelved {
    file: String,
    base: Option<Vec<u8>>,
    mine: Option<Vec<u8>>,
}

pub fn shelve(path: &Path) -> Result<Vec<Shelved>> {
    if !git::has_commits(path) {
        bail!("Make a first commit first");
    }
    crate::project::store::before_git(path, false)?;
    super::vcs::rescue(path, None)?;
    let mut out = vec![];
    for f in super::vcs::file_states(path) {
        if f.conflicted || (f.staged.is_none() && f.unstaged == Some('A')) {
            continue;
        }
        let base = git::show(path, &format!("HEAD:{}", f.path));
        let mine = std::fs::read(path.join(&f.path)).ok();
        out.push(Shelved { file: f.path, base, mine });
    }
    for s in &out {
        let to = path.join(&s.file);
        match &s.base {
            Some(b) => {
                let _ = to.parent().map(std::fs::create_dir_all);
                std::fs::write(&to, b).with_context(|| format!("Could not set {} aside. Nothing was changed", s.file))?;
            }
            None => {
                let _ = std::fs::remove_file(&to);
            }
        }
    }
    if !out.is_empty() {
        let list: Vec<u8> = out.iter().flat_map(|s| s.file.bytes().chain([0])).collect();
        git::run_with_input(path, &["reset", "-q", "HEAD", "--pathspec-from-file=-", "--pathspec-file-nul"], &list)?;
    }
    Ok(out)
}

fn keep_theirs(path: &Path, file: &str, bytes: &[u8]) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let to = path
        .join(".git")
        .join(super::vcs::RESCUE)
        .join(format!("{stamp}-merged"))
        .join(Path::new(file).parent().unwrap_or(Path::new("")))
        .join(format!("theirs-{name}"));
    let _ = to.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(to, bytes);
}

pub fn put_back(path: &Path, shelf: &[Shelved], merged: bool) -> Vec<String> {
    let theirs_of = |file: &str| git::show(path, &format!("HEAD:{file}"));

    let mut notes = vec![];
    for s in shelf {
        let to = path.join(&s.file);
        let theirs = if merged { theirs_of(&s.file) } else { s.base.clone() };
        let keep: Option<Vec<u8>> = match (&s.mine, &theirs) {
            (Some(m), Some(t)) if s.base.as_ref() == Some(t) => Some(m.clone()),
            (Some(m), Some(t)) => match super::kiln_merge::merge_file(&s.file, s.base.as_deref(), m, t) {
                Ok((bytes, r)) => {
                    let note = r.summary();
                    if !r.both_changed.is_empty() {
                        keep_theirs(path, &s.file, t);
                    }
                    if !note.is_empty() {
                        notes.push(format!("{}: {note}", s.file));
                    }
                    Some(bytes)
                }
                Err(_) => {
                    notes.push(format!("{}: kept your version", s.file));
                    Some(m.clone())
                }
            },
            (Some(m), None) => {
                if s.base.is_some() {
                    notes.push(format!("{}: they deleted it, you changed it: kept yours", s.file));
                }
                Some(m.clone())
            }
            (None, Some(t)) if s.base.as_ref() != Some(t) => {
                notes.push(format!("{}: you deleted it, they changed it: kept theirs", s.file));
                Some(t.clone())
            }
            (None, _) => None,
        };
        match keep {
            Some(b) => {
                if std::fs::read(&to).ok().as_ref() != Some(&b) {
                    let _ = to.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(&to, b);
                }
            }
            None => {
                let _ = std::fs::remove_file(&to);
            }
        }
    }
    notes
}

pub fn pull(path: &Path) -> Result<String> {
    let mut shelf: Option<Vec<Shelved>> = None;
    let r = pull_with(path, &mut || {
        if super::vcs::has_tracked_changes(path) {
            shelf = Some(shelve(path)?);
        }
        Ok(())
    });
    let Some(s) = shelf else { return r };
    if super::vcs::in_merge(path) {
        return r.context("Your work in progress is saved in .git/kiln-rescue");
    }
    let notes = put_back(path, &s, r.is_ok());
    r.map(|m| {
        let kept = "your work in progress was kept and combined with theirs";
        if notes.is_empty() { format!("{m}; {kept}") } else { format!("{m}; {kept}: {}", notes.join(" · ")) }
    })
}

fn pull_with(path: &Path, before: &mut dyn FnMut() -> Result<()>) -> Result<String> {
    fetch(path)?;
    let branch = git::branch(path).context("Detached HEAD")?;
    let theirs = git::line(path, &["rev-parse", "-q", "--verify", "@{upstream}"])
        .or_else(|| git::commit_id(path, &format!("refs/remotes/origin/{branch}")))
        .with_context(|| format!("The branch {branch} is not on the server yet. Press Push to put it there"))?;
    if git::succeeds(path, &["merge-base", "--is-ancestor", &theirs, "HEAD"]) {
        return Ok("Already up to date".into());
    }
    before()?;
    let head = git::commit_id(path, "HEAD").context("Make a first commit first")?;
    if !git::succeeds(path, &["merge-base", "--is-ancestor", "HEAD", &theirs]) {
        let (left, combined) = super::vcs::start_merge(path, &theirs, "pull")?;
        if !left.is_empty() {
            bail!(
                "You and a teammate both changed {}. Open Git Tracker to pick whose version wins there, or fix it by hand",
                left.join(", ")
            );
        }
        let news = arrived(path, &head, &theirs);
        super::vcs::finish_merge(path, "Merge remote changes")?;
        let extra = if combined.is_empty() { String::new() } else { format!(". Combined by Kiln: {}", combined.join(" · ")) };
        return Ok(format!("Pulled and merged {news}{extra}"));
    }
    let news = arrived(path, &head, &theirs);
    forward(path, &theirs)?;
    Ok(if news.is_empty() { "Pulled new commits".into() } else { format!("Pulled {news}") })
}

/// Moves the current branch forward to `to`; git refuses, changing nothing, when uncommitted changes touch the same files.
pub fn forward(path: &Path, to: &str) -> Result<()> {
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
        Some(why) if why.contains("[rejected]") => bail!("Your team pushed first. Pull their work, then push again"),
        Some(why) => bail!("The server refused the push, so your commits are not shared yet: {why}"),
        None => bail!("{}", git::friendly(&String::from_utf8_lossy(&o.stderr))),
    }
}

pub fn api(token: &str, method: &str, url: &str, body: Option<Value>) -> anyhow::Result<Value> {
    let auth = format!("Bearer {token}");
    let mut resp = match (method, body) {
        ("PATCH", Some(b)) => ureq::patch(url)
            .header("Authorization", &auth)
            .header("User-Agent", "kiln")
            .header("Accept", "application/vnd.github+json")
            .send_json(b),
        ("POST", Some(b)) => ureq::post(url)
            .header("Authorization", &auth)
            .header("User-Agent", "kiln")
            .header("Accept", "application/vnd.github+json")
            .send_json(b),
        _ => ureq::get(url)
            .header("Authorization", &auth)
            .header("User-Agent", "kiln")
            .header("Accept", "application/vnd.github+json")
            .call(),
    }
    .map_err(|x| match x {
        ureq::Error::StatusCode(401) => "GitHub rejected the token".to_string(),
        ureq::Error::StatusCode(c) => format!("GitHub error {c}"),
        o => o.to_string(),
    })
    .map_err(anyhow::Error::msg)?;
    resp.body_mut().read_json::<Value>().map_err(anyhow::Error::from)
}

pub fn login(token: &str) -> anyhow::Result<String> {
    api(token, "GET", "https://api.github.com/user", None).map(|v| v["login"].as_str().unwrap_or("").to_string())
}

#[derive(Clone, Debug, Default)]
pub struct Repo {
    pub full: String,
    pub desc: String,
    pub private: bool,
    pub url: String,
    pub html: String,
    pub updated: String,
    pub language: String,
    pub archived: bool,
    pub fork: bool,
}

pub fn repo_from(r: &Value) -> Repo {
    Repo {
        full: r["full_name"].as_str().unwrap_or("").into(),
        desc: r["description"].as_str().unwrap_or("").into(),
        private: r["private"].as_bool().unwrap_or(false),
        url: r["clone_url"].as_str().unwrap_or("").into(),
        html: r["html_url"].as_str().unwrap_or("").into(),
        updated: r["updated_at"].as_str().unwrap_or("").chars().take(10).collect(),
        language: r["language"].as_str().unwrap_or("").into(),
        archived: r["archived"].as_bool().unwrap_or(false),
        fork: r["fork"].as_bool().unwrap_or(false),
    }
}

pub fn repos(token: &str) -> anyhow::Result<Vec<Repo>> {
    let mut out = vec![];
    for page in 1..=200 {
        let v = api(
            token,
            "GET",
            &format!(
                "https://api.github.com/user/repos?per_page=100&page={page}&sort=updated&affiliation=owner,collaborator,organization_member"
            ),
            None,
        )?;
        let a = v.as_array().cloned().unwrap_or_default();
        let n = a.len();
        out.extend(a.iter().map(repo_from));
        if n < 100 {
            break;
        }
    }
    Ok(out)
}

pub fn create_repo(token: &str, path: &Path, private: bool) -> Result<String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let v = api(token, "POST", "https://api.github.com/user/repos", Some(serde_json::json!({ "name": name, "private": private })))
        .map_err(anyhow::Error::msg)?;
    let url = v["clone_url"].as_str().context("GitHub did not return a URL")?.to_string();
    git::run(path, &["remote", "add", "origin", &url])?;
    push(path)?;
    Ok(url)
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub pr: bool,
    pub user: String,
    pub url: String,
}
pub fn github_slug(remote: &str) -> Option<String> {
    let r = remote.strip_prefix("https://github.com/")?.trim_end_matches('/').trim_end_matches(".git");
    (r.matches('/').count() == 1).then(|| r.to_string())
}
pub fn issues(token: &str, slug: &str) -> anyhow::Result<Vec<Issue>> {
    let v = api(token, "GET", &format!("https://api.github.com/repos/{slug}/issues?state=open&per_page=50"), None)?;
    Ok(v.as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|i| Issue {
            number: i["number"].as_u64().unwrap_or(0),
            title: i["title"].as_str().unwrap_or("").into(),
            pr: i.get("pull_request").is_some(),
            user: i["user"]["login"].as_str().unwrap_or("").into(),
            url: i["html_url"].as_str().unwrap_or("").into(),
        })
        .collect())
}

pub fn checkout(path: &Path, name: &str) -> Result<()> {
    crate::project::store::before_git(path, false)?;
    git::run(path, &["switch", "-q", name]).map(|_| ()).context("Commit or discard your changes first")
}
pub fn new_branch(path: &Path, name: &str) -> Result<()> {
    if !git::has_commits(path) {
        bail!("Make a first commit before branching");
    }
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

pub fn run(cmd: &mut Command, log: &(dyn Fn(String) + Sync)) -> anyhow::Result<()> {
    let mut ch = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|x| anyhow::anyhow!("Could not start {}: {x}", cmd.get_program().to_string_lossy()))?;
    let (so, se) = (ch.stdout.take().context("no output")?, ch.stderr.take().context("no output")?);
    std::thread::scope(|s| {
        s.spawn(|| {
            for l in BufReader::new(se).lines().map_while(Result::ok) {
                log(l)
            }
        });
        for l in BufReader::new(so).lines().map_while(Result::ok) {
            log(l)
        }
    });
    let st = ch.wait()?;
    if st.success() { Ok(()) } else { Err(anyhow::anyhow!("Stopped with {st}")) }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/net/tests.rs"]
mod tests;
