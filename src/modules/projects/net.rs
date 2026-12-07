use git2::{Cred, FetchOptions, PushOptions, RemoteCallbacks, Repository, build::RepoBuilder};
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

fn e(x: git2::Error) -> String {
    friendly(x.message())
}

pub fn friendly(message: &str) -> String {
    let m = message.to_lowercase();
    let offline = [
        "failed to resolve",
        "could not resolve",
        "failed to connect",
        "network is unreachable",
        "timed out",
        "connection refused",
        "no route to host",
    ];
    if offline.iter().any(|w| m.contains(w)) {
        return format!("Could not reach the server. Check the internet connection, then try again ({message})");
    }
    message.to_string()
}
pub fn ssh_key_files() -> Vec<PathBuf> {
    let h = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default().join(".ssh");
    ["id_ed25519", "id_ecdsa", "id_rsa"].iter().map(|n| h.join(n)).filter(|p| p.is_file()).collect()
}
static SSH_PASSPHRASE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn set_ssh_passphrase(text: &str) {
    if let Ok(mut kept) = SSH_PASSPHRASE.lock() {
        *kept = text.to_string();
    }
}

pub fn callbacks(token: String) -> RemoteCallbacks<'static> {
    cb(token)
}

fn cb(token: String) -> RemoteCallbacks<'static> {
    let mut c = RemoteCallbacks::new();
    let mut tries = 0usize;
    c.credentials(move |url, user, allowed| {
        tries += 1;
        if tries > 6 {
            return Err(git2::Error::from_str("Authentication failed (no working ssh key or token)"));
        }
        if allowed.contains(git2::CredentialType::SSH_KEY) {
            let u = user.unwrap_or("git");
            if tries == 1 {
                if let Ok(c) = Cred::ssh_key_from_agent(u) {
                    return Ok(c);
                }
            }
            let keys = ssh_key_files();
            if let Some(k) = keys.get(tries.saturating_sub(2)) {
                let phrase = SSH_PASSPHRASE.lock().map(|p| p.clone()).unwrap_or_default();
                return Cred::ssh_key(u, None, k, Some(phrase.as_str()).filter(|p| !p.is_empty()));
            }
            return Err(git2::Error::from_str("No ssh key found in ~/.ssh and no ssh-agent running"));
        }
        if token.is_empty() {
            if tries == 1
                && let Some(url) = Some(url)
                && let Ok(config) = git2::Config::open_default()
                && let Ok(found) = Cred::credential_helper(&config, url, user)
            {
                return Ok(found);
            }
            return Err(git2::Error::from_str("Authentication required: sign in to GitHub"));
        }
        Cred::userpass_plaintext("x-access-token", &token)
    });
    c
}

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

pub fn clone(url: &str, dest: &Path, token: &str) -> Result<(), String> {
    clone_logged(url, dest, token, &|_| {})
}
pub fn clone_logged(url: &str, dest: &Path, token: &str, log: &(dyn Fn(String) + Sync)) -> Result<(), String> {
    let url = &tidy_url(url);
    if !clone_ok(url) {
        return Err("Use an https:// or ssh (git@host:user/repo) URL".into());
    }
    log(format!("$ git clone {url} \"{}\"", dest.display()));
    log("Connecting…".into());
    let mut calls = cb(token.to_string());
    let (mut shown, mut said) = (0usize, 0usize);
    calls.sideband_progress(|bytes| {
        for line in String::from_utf8_lossy(bytes).split(['\r', '\n']).filter(|l| !l.trim().is_empty()) {
            if line.contains("done") || !line.contains('%') {
                log(format!("remote: {}", line.trim()));
            }
        }
        true
    });
    calls.transfer_progress(|p| {
        let total = p.total_objects().max(1);
        let got = p.received_objects() * 100 / total;
        if got >= shown + 5 || (got == 100 && shown < 100) {
            shown = got;
            log(format!(
                "Receiving objects: {got}% ({}/{}), {:.1} MB",
                p.received_objects(),
                p.total_objects(),
                p.received_bytes() as f64 / 1_048_576.0
            ));
        }
        let deltas = p.total_deltas();
        if deltas > 0 {
            let done = p.indexed_deltas() * 100 / deltas;
            if done >= said + 20 || (done == 100 && said < 100) {
                said = done;
                log(format!("Resolving deltas: {done}%"));
            }
        }
        true
    });
    let mut f = FetchOptions::new();
    f.remote_callbacks(calls);
    let mut files = git2::build::CheckoutBuilder::new();
    let mut step = 0usize;
    files.progress(move |_, done, total| {
        let at = done * 100 / total.max(1);
        if at >= step + 25 || (at == 100 && step < 100) {
            step = at;
            log(format!("Checking out files: {at}% ({done}/{total})"));
        }
    });
    RepoBuilder::new().fetch_options(f).with_checkout(files).clone(url, dest).map_err(e)?;
    log("Done.".into());
    Ok(())
}

pub fn fetch(path: &Path, token: &str) -> Result<(), String> {
    let repo = Repository::open(path).map_err(e)?;
    let mut remote = repo.find_remote("origin").map_err(|_| "No remote named origin")?;
    let mut options = FetchOptions::new();
    options.remote_callbacks(cb(token.to_string()));
    remote.fetch(&[] as &[&str], Some(&mut options), None).map_err(e)
}

fn arrived(repo: &Repository, from: git2::Oid, to: git2::Oid) -> String {
    let Ok(mut walk) = repo.revwalk() else { return String::new() };
    if walk.push(to).is_err() || walk.hide(from).is_err() {
        return String::new();
    }
    let team = crate::team::load();
    let mut people: Vec<String> = vec![];
    let mut count = 0;
    let mut newest: String = String::new();
    for id in walk.flatten().take(500) {
        count += 1;
        let Ok(c) = repo.find_commit(id) else { continue };
        if newest.is_empty() {
            newest = c.summary().unwrap_or("").trim().to_string();
        }
        let (name, email) = (c.author().name().unwrap_or("").to_string(), c.author().email().unwrap_or("").to_string());
        let who = team
            .who(&email)
            .or_else(|| team.who(&name))
            .map_or(name, |m| if m.name == team.me { "you".to_string() } else { m.name.clone() });
        if !people.contains(&who) {
            people.push(who);
        }
    }
    if count == 0 {
        return String::new();
    }
    arrived_text(count, &people, &newest)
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

pub fn shelve(path: &Path) -> Result<Vec<Shelved>, String> {
    let repo = Repository::open(path).map_err(e)?;
    let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
    let tree = head.tree().map_err(e)?;
    super::vcs::rescue(path, None)?;
    let mut out = vec![];
    for f in super::vcs::file_states(path) {
        if f.conflicted || (f.staged.is_none() && f.unstaged == Some('A')) {
            continue;
        }
        let base = tree.get_path(Path::new(&f.path)).ok().and_then(|x| repo.find_blob(x.id()).ok()).map(|b| b.content().to_vec());
        let mine = std::fs::read(path.join(&f.path)).ok();
        out.push(Shelved { file: f.path, base, mine });
    }
    for s in &out {
        let to = path.join(&s.file);
        match &s.base {
            Some(b) => {
                let _ = to.parent().map(std::fs::create_dir_all);
                std::fs::write(&to, b).map_err(|x| format!("Could not set {} aside ({x}). Nothing was changed", s.file))?;
            }
            None => {
                let _ = std::fs::remove_file(&to);
            }
        }
    }
    let paths: Vec<&str> = out.iter().map(|s| s.file.as_str()).collect();
    if !paths.is_empty() {
        repo.reset_default(Some(head.as_object()), paths.iter()).map_err(e)?;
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
    let theirs_of = |file: &str| -> Option<Vec<u8>> {
        let repo = Repository::open(path).ok()?;
        let tree = repo.head().ok()?.peel_to_tree().ok()?;
        let entry = tree.get_path(Path::new(file)).ok()?;
        Some(repo.find_blob(entry.id()).ok()?.content().to_vec())
    };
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

pub fn pull(path: &Path, token: &str) -> Result<String, String> {
    let mut shelf: Option<Vec<Shelved>> = None;
    let r = pull_with(path, token, &mut || {
        if super::vcs::has_tracked_changes(path) {
            shelf = Some(shelve(path)?);
        }
        Ok(())
    });
    let Some(s) = shelf else { return r };
    if super::vcs::in_merge(path) {
        return r.map_err(|x| format!("{x}. Your work in progress is saved in .git/kiln-rescue"));
    }
    let notes = put_back(path, &s, r.is_ok());
    r.map(|m| {
        let kept = "your work in progress was kept and combined with theirs";
        if notes.is_empty() { format!("{m}; {kept}") } else { format!("{m}; {kept}: {}", notes.join(" · ")) }
    })
}

fn pull_with(path: &Path, token: &str, before: &mut dyn FnMut() -> Result<(), String>) -> Result<String, String> {
    let repo = Repository::open(path).map_err(e)?;
    let mut r = repo.find_remote("origin").map_err(|_| "No remote named origin")?;
    let mut f = FetchOptions::new();
    f.remote_callbacks(cb(token.to_string()));
    r.fetch(&[] as &[&str], Some(&mut f), None).map_err(e)?;
    let fh = {
        let head = repo.head().map_err(e)?;
        let branch = head.shorthand().ok_or("Detached HEAD")?.to_string();
        let tracked = repo
            .find_branch(&branch, git2::BranchType::Local)
            .ok()
            .and_then(|b| b.upstream().ok())
            .map(|u| u.into_reference())
            .or_else(|| repo.find_reference(&format!("refs/remotes/origin/{branch}")).ok())
            .ok_or_else(|| format!("The branch {branch} is not on the server yet. Press Push to put it there"))?;
        repo.reference_to_annotated_commit(&tracked).map_err(e)?
    };
    let (an, _) = repo.merge_analysis(&[&fh]).map_err(e)?;
    if an.is_up_to_date() {
        return Ok("Already up to date".into());
    }
    before()?;
    if !an.is_fast_forward() {
        if let Err(x) = repo.merge(&[&fh], None, Some(git2::build::CheckoutBuilder::new().safe())) {
            let _ = repo.cleanup_state();
            return Err(format!("The pull could not be merged. Nothing was changed ({})", x.message()));
        }
        let mut idx = repo.index().map_err(e)?;
        let mut combined = vec![];
        if idx.has_conflicts() {
            combined = super::vcs::combine_all(path).1;
            idx.read(true).map_err(e)?;
        }
        if idx.has_conflicts() {
            let c: Vec<String> = idx
                .conflicts()
                .map_err(e)?
                .flatten()
                .filter_map(|c| c.our.or(c.their).and_then(|x| String::from_utf8(x.path).ok()))
                .collect();
            return Err(format!("You and a teammate both changed {}. Open Git Tracker and pick which version to keep", c.join(", ")));
        }
        let tree = repo.find_tree(idx.write_tree().map_err(e)?).map_err(e)?;
        let sig = super::vcs::author(&repo)?;
        let head = repo.head().map_err(e)?.peel_to_commit().map_err(e)?;
        let theirs = repo.find_commit(fh.id()).map_err(e)?;
        let news = arrived(&repo, head.id(), theirs.id());
        repo.commit(Some("HEAD"), &sig, &sig, "Merge remote changes", &tree, &[&head, &theirs]).map_err(e)?;
        repo.cleanup_state().map_err(e)?;
        let extra = if combined.is_empty() { String::new() } else { format!(". Combined by Kiln: {}", combined.join(" · ")) };
        return Ok(format!("Pulled and merged {news}{extra}"));
    }
    let head = repo.head().map_err(e)?;
    let name = head.name().ok_or("Detached HEAD")?.to_string();
    let news = head.target().map(|from| arrived(&repo, from, fh.id())).unwrap_or_default();
    forward(&repo, &name, fh.id(), "pull")?;
    Ok(if news.is_empty() { "Pulled new commits".into() } else { format!("Pulled {news}") })
}

// Check out the target tree first, move the branch after: the other order leaves old files that look like the user's own changes.
pub fn forward(repo: &Repository, branch: &str, to: git2::Oid, why: &str) -> Result<(), String> {
    let target = repo.find_object(to, None).map_err(e)?;
    repo.checkout_tree(&target, Some(git2::build::CheckoutBuilder::new().safe())).map_err(|x| {
        format!("Your uncommitted changes touch the same files. Commit them first, then try again. Nothing was changed ({})", x.message())
    })?;
    repo.find_reference(branch).map_err(e)?.set_target(to, why).map_err(e)?;
    Ok(())
}

pub fn push(path: &Path, token: &str) -> Result<String, String> {
    let repo = Repository::open(path).map_err(e)?;
    let mut r = repo.find_remote("origin").map_err(|_| "No remote yet: use Publish to GitHub")?;
    let head = repo.head().map_err(e)?;
    let b = head.shorthand().ok_or("Detached HEAD")?.to_string();
    let refused = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let heard = refused.clone();
    let mut calls = cb(token.to_string());
    calls.push_update_reference(move |_, why| {
        if let (Some(why), Ok(mut slot)) = (why, heard.lock()) {
            *slot = Some(why.to_string());
        }
        Ok(())
    });
    let mut o = PushOptions::new();
    o.remote_callbacks(calls);
    r.push(&[format!("refs/heads/{b}:refs/heads/{b}")], Some(&mut o)).map_err(|x| {
        if x.code() == git2::ErrorCode::NotFastForward || x.message().contains("not present locally") {
            "Your team pushed first. Pull their work, then push again".to_string()
        } else {
            e(x)
        }
    })?;
    if let Some(why) = refused.lock().ok().and_then(|s| s.clone()) {
        return Err(format!("The server refused the push, so your commits are not shared yet: {why}"));
    }
    if let Ok(mut br) = repo.find_branch(&b, git2::BranchType::Local) {
        let _ = br.set_upstream(Some(&format!("origin/{b}")));
    }
    Ok(format!("Pushed {b}"))
}

pub fn api(token: &str, method: &str, url: &str, body: Option<Value>) -> Result<Value, String> {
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
    })?;
    resp.body_mut().read_json::<Value>().map_err(|x| x.to_string())
}

pub fn login(token: &str) -> Result<String, String> {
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

pub fn repos(token: &str) -> Result<Vec<Repo>, String> {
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

pub fn create_repo(token: &str, path: &Path, private: bool) -> Result<String, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let v = api(token, "POST", "https://api.github.com/user/repos", Some(serde_json::json!({ "name": name, "private": private })))?;
    let url = v["clone_url"].as_str().ok_or("GitHub did not return a URL")?.to_string();
    Repository::open(path).map_err(e)?.remote("origin", &url).map_err(e)?;
    push(path, token)?;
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
pub fn issues(token: &str, slug: &str) -> Result<Vec<Issue>, String> {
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

pub fn branches(path: &Path) -> Vec<(String, bool)> {
    let Ok(repo) = Repository::open(path) else { return vec![] };
    let cur = repo.head().ok().and_then(|h| h.shorthand().map(String::from)).unwrap_or_default();
    repo.branches(Some(git2::BranchType::Local))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|(b, _)| b.name().ok().flatten().map(|n| (n.to_string(), n == cur)))
        .collect()
}
pub fn checkout(path: &Path, name: &str) -> Result<(), String> {
    let repo = Repository::open(path).map_err(e)?;
    let (obj, r) = repo.revparse_ext(&format!("refs/heads/{name}")).map_err(e)?;
    repo.checkout_tree(&obj, Some(git2::build::CheckoutBuilder::new().safe()))
        .map_err(|_| "Commit or discard your changes first".to_string())?;
    repo.set_head(r.and_then(|r| r.name().map(String::from)).as_deref().unwrap_or(&format!("refs/heads/{name}"))).map_err(e)
}
pub fn new_branch(path: &Path, name: &str) -> Result<(), String> {
    let repo = Repository::open(path).map_err(e)?;
    let c = repo.head().and_then(|h| h.peel_to_commit()).map_err(|_| "Make a first commit before branching")?;
    repo.branch(name, &c, false).map_err(e)?;
    drop(c);
    checkout(path, name)
}

pub fn changelog(path: &Path) -> (String, Vec<String>) {
    let Ok(repo) = Repository::open(path) else { return (String::new(), vec![]) };
    let mut tags: HashMap<git2::Oid, String> = HashMap::new();
    for r in repo.references_glob("refs/tags/*").into_iter().flatten().flatten() {
        if let (Some(n), Ok(c)) = (r.shorthand(), r.peel_to_commit()) {
            tags.insert(c.id(), n.to_string());
        }
    }
    let Ok(mut w) = repo.revwalk() else { return (String::new(), vec![]) };
    if w.push_head().is_err() {
        return (String::new(), vec![]);
    }
    let mut lines = vec![];
    let mut last = String::new();
    for (i, oid) in w.flatten().enumerate() {
        if let Some(t) = tags.get(&oid) {
            if i > 0 {
                last = t.clone();
                break;
            }
        }
        let Ok(c) = repo.find_commit(oid) else { continue };
        lines.push(format!("- {}", c.summary().unwrap_or("")));
        if lines.len() >= 60 {
            break;
        }
    }
    (last, lines)
}
pub fn version(path: &Path) -> String {
    Repository::open(path)
        .ok()
        .and_then(|r| r.describe(git2::DescribeOptions::new().describe_tags()).ok().and_then(|d| d.format(None).ok()))
        .unwrap_or_else(|| "dev".into())
}

pub fn run(cmd: &mut Command, log: &(dyn Fn(String) + Sync)) -> Result<(), String> {
    let mut ch = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|x| format!("Could not start {}: {x}", cmd.get_program().to_string_lossy()))?;
    let (so, se) = (ch.stdout.take().ok_or("no output")?, ch.stderr.take().ok_or("no output")?);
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
    let st = ch.wait().map_err(|x| x.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("Stopped with {st}")) }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/net/tests.rs"]
mod tests;
