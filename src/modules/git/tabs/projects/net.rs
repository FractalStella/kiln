use super::shelf;
use crate::platform::git;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write as _},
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
    /// The depot id each export preset uploads to, by the `slug` of its name.
    pub steam_depots: HashMap<String, String>,
    /// The one depot id there was for the whole game until December 2026. Read only.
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
fn file() -> Option<PathBuf> {
    dir().map(|d| d.join("config.json"))
}
fn stored() -> Cfg {
    file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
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
    let was = (crate::secret::open(&before.token), crate::secret::open(&before.itch_key));
    sealed.token = crate::secret::seal("github", &c.token, &before.token);
    sealed.itch_key = crate::secret::seal("itch", &c.itch_key, &before.itch_key);
    // Said once for each new key, not at every save.
    for (whose, stored, key, was) in [("GitHub", &sealed.token, &c.token, was.0), ("itch.io", &sealed.itch_key, &c.itch_key, was.1)] {
        if !crate::secret::only_this_session(stored) || *key == was {
            continue;
        }
        let why = if cfg!(windows) {
            format!("Windows did not save your {whose} key, so Kiln forgets it when it closes. Set it again to try once more.")
        } else {
            format!(
                "No password store is running, so Kiln forgets your {whose} key when it closes. To have it saved, start GNOME Keyring or KWallet."
            )
        };
        crate::modules::notify(crate::modules::Level::Warn, why);
    }
    let Some(f) = file() else { return };
    if let Err(e) = write_cfg(&f, &sealed) {
        crate::modules::notify(crate::modules::Level::Error, format!("Git Tracker's settings could not be saved: {e:#}"));
    }
}

/// Swaps the settings in. The file is only for this user, and one that cannot be read is kept beside it.
fn write_cfg(f: &Path, c: &Cfg) -> Result<()> {
    let folder = f.parent().context("There is no folder for them")?;
    std::fs::create_dir_all(folder)?;
    if std::fs::read(f).is_ok_and(|old| serde_json::from_slice::<Cfg>(&old).is_err()) {
        std::fs::rename(f, f.with_file_name("config-unreadable.json"))?;
    }
    // tempfile makes it readable for its owner alone from the start, which `files::save_file` does not.
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    temp.write_all(&serde_json::to_vec_pretty(c)?)?;
    temp.as_file().sync_all()?;
    temp.persist(f).map_err(|e| e.error)?;
    Ok(())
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
        return Some(without_login(r));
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

/// An address without the user name and password it may hold, to show.
pub fn without_login(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_string() };
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    format!("{scheme}://{}{path}", host.rsplit_once('@').map_or(host, |x| x.1))
}

/// `git clone`, showing git's progress lines in `log`. Logins come from git itself (SSH keys, credential helpers).
pub fn clone_logged(url: &str, dest: &Path, log: &(dyn Fn(String) + Sync)) -> Result<()> {
    let url = &tidy_url(url);
    if !clone_ok(url) {
        bail!("Use an https:// or ssh (git@host:user/repo) URL");
    }
    let shown = without_login(url);
    let clean = |text: String| text.replace(url.as_str(), &shown);
    log(format!("$ git clone {shown} \"{}\"", dest.display()));
    let mut c = git::bare();
    c.args(["clone", "--progress", "--", url]).arg(dest);
    git::run_logged(c, &|l| log(clean(l))).map_err(|e| anyhow::anyhow!(clean(format!("{e:#}"))))?;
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

/// What `api` says when the sign-in is no good any more. Only this asks to sign in again: a login that git itself needs
/// is not Kiln's.
pub const TOKEN_REFUSED: &str = "GitHub rejected the token";
/// How long GitHub may take to answer.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

fn asked<B>(request: ureq::RequestBuilder<B>, token: &str) -> ureq::RequestBuilder<B> {
    request
        .header("Authorization", &format!("Bearer {token}"))
        .header("User-Agent", "kiln")
        .header("Accept", "application/vnd.github+json")
        .config()
        // The body of an error says what is wrong.
        .http_status_as_error(false)
        .timeout_global(Some(PATIENCE))
        .build()
}

pub fn api(token: &str, method: &str, url: &str, body: Option<Value>) -> anyhow::Result<Value> {
    let mut answer = match (method, body) {
        ("PATCH", Some(b)) => asked(ureq::patch(url), token).send_json(b),
        ("POST", Some(b)) => asked(ureq::post(url), token).send_json(b),
        _ => asked(ureq::get(url), token).call(),
    }?;
    let status = answer.status().as_u16();
    if status == 401 {
        bail!(TOKEN_REFUSED);
    }
    let said = answer.body_mut().read_json::<Value>();
    if status >= 400 {
        bail!("{}", refusal(status, &said.unwrap_or_default()));
    }
    Ok(said?)
}

/// GitHub's own words for what it refused.
pub fn refusal(status: u16, said: &Value) -> String {
    let texts = [&said["message"], &said["errors"][0]["message"]].into_iter().filter_map(Value::as_str).filter(|t| !t.is_empty());
    let texts: Vec<&str> = texts.collect();
    if texts.is_empty() { format!("GitHub error {status}") } else { format!("GitHub said: {}", texts.join(". ")) }
}

/// Every entry of a GitHub list, read page by page.
pub fn api_list(token: &str, url: &str) -> Result<Vec<Value>> {
    const PAGE: usize = 100;
    const MOST_PAGES: usize = 200;
    let join = if url.contains('?') { '&' } else { '?' };
    let mut out = vec![];
    for page in 1..=MOST_PAGES {
        let v = api(token, "GET", &format!("{url}{join}per_page={PAGE}&page={page}"), None)?;
        let Value::Array(entries) = v else { break };
        let last = entries.len() < PAGE;
        out.extend(entries);
        if last {
            break;
        }
    }
    Ok(out)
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
    let url = "https://api.github.com/user/repos?sort=updated&affiliation=owner,collaborator,organization_member";
    Ok(api_list(token, url)?.iter().map(repo_from).collect())
}

pub fn create_repo(token: &str, path: &Path, private: bool) -> Result<String> {
    super::vcs::own_only(path)?;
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
/// "owner/repository" of a GitHub address in any form: https, ssh or git@.
pub fn github_slug(remote: &str) -> Option<String> {
    let rest = remote.trim();
    let rest = rest.split_once("://").map_or(rest, |x| x.1);
    let rest = rest.split_once('@').map_or(rest, |x| x.1);
    let (host, path) = rest.split_once([':', '/'])?;
    let slug = path.trim_matches('/').trim_end_matches(".git");
    (host.eq_ignore_ascii_case("github.com") && slug.matches('/').count() == 1).then(|| slug.to_string())
}
pub fn issues(token: &str, slug: &str) -> anyhow::Result<Vec<Issue>> {
    Ok(api_list(token, &format!("https://api.github.com/repos/{slug}/issues?state=open"))?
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

pub fn run(cmd: &mut Command, log: &(dyn Fn(String) + Sync)) -> anyhow::Result<()> {
    let mut ch = cmd
        // A program that asks for a password stops, instead of waiting for a terminal nobody sees.
        .stdin(Stdio::null())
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
