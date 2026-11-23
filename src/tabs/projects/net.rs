use git2::{build::RepoBuilder, Cred, FetchOptions, PushOptions, RemoteCallbacks, Repository};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Command, Stdio}};

#[derive(Serialize, Deserialize, Default, Clone, Debug)] #[serde(default)]
pub struct Task { pub text: String, pub done: bool }
#[derive(Serialize, Deserialize, Default, Clone, Debug)] #[serde(default)]
pub struct ProjCfg { pub itch: String, pub steam_app: String, pub steam_depot: String, pub tasks: Vec<Task>, pub milestones: Vec<Task>, pub last_build: HashMap<String, String> }
#[derive(Serialize, Deserialize, Default, Clone, Debug)] #[serde(default)]
pub struct Cfg { pub token: String, pub login: String, pub itch_key: String, pub projects: HashMap<String, ProjCfg> }

pub fn dir() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok()).map(|d| d.join("projects")) }
pub fn load() -> Cfg { dir().and_then(|d| std::fs::read_to_string(d.join("config.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
pub fn save(c: &Cfg) { if let Some(d) = dir() { let _ = std::fs::create_dir_all(&d); if let Ok(t) = serde_json::to_string_pretty(c) { let _ = std::fs::write(d.join("config.json"), t); } } }

fn e(x: git2::Error) -> String { x.message().to_string() }
fn cb(token: String) -> RemoteCallbacks<'static> { let mut c = RemoteCallbacks::new(); c.credentials(move |_, _, _| Cred::userpass_plaintext("x-access-token", &token)); c }

pub fn clone_ok(url: &str) -> bool { url.starts_with("https://") && !url.contains(char::is_whitespace) }
pub fn repo_name(url: &str) -> String { url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("").trim_end_matches(".git").to_string() }

pub fn clone(url: &str, dest: &Path, token: &str) -> Result<(), String> {
    if !clone_ok(url) { return Err("Use an https:// URL".into()); }
    let mut f = FetchOptions::new(); f.remote_callbacks(cb(token.to_string()));
    RepoBuilder::new().fetch_options(f).clone(url, dest).map(|_| ()).map_err(e)
}

pub fn pull(path: &Path, token: &str) -> Result<String, String> {
    let repo = Repository::open(path).map_err(e)?;
    let mut r = repo.find_remote("origin").map_err(|_| "No remote named origin")?;
    let mut f = FetchOptions::new(); f.remote_callbacks(cb(token.to_string())); r.fetch(&[] as &[&str], Some(&mut f), None).map_err(e)?;
    let fh = repo.find_reference("FETCH_HEAD").and_then(|r| repo.reference_to_annotated_commit(&r)).map_err(e)?;
    let (an, _) = repo.merge_analysis(&[&fh]).map_err(e)?;
    if an.is_up_to_date() { return Ok("Already up to date".into()); }
    if !an.is_fast_forward() { return Err("Both sides changed: this needs a merge, which Kiln doesn't do yet".into()); }
    let head = repo.head().map_err(e)?; let name = head.name().ok_or("Detached HEAD")?.to_string();
    repo.find_reference(&name).map_err(e)?.set_target(fh.id(), "pull").map_err(e)?;
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().safe())).map_err(e)?;
    Ok("Pulled new commits".into())
}

pub fn push(path: &Path, token: &str) -> Result<String, String> {
    let repo = Repository::open(path).map_err(e)?;
    let mut r = repo.find_remote("origin").map_err(|_| "No remote yet: use Publish to GitHub")?;
    let head = repo.head().map_err(e)?; let b = head.shorthand().ok_or("Detached HEAD")?.to_string();
    let mut o = PushOptions::new(); o.remote_callbacks(cb(token.to_string()));
    r.push(&[format!("refs/heads/{b}:refs/heads/{b}")], Some(&mut o)).map_err(e)?;
    if let Ok(mut br) = repo.find_branch(&b, git2::BranchType::Local) { let _ = br.set_upstream(Some(&format!("origin/{b}"))); }
    Ok(format!("Pushed {b}"))
}

fn api(token: &str, method: &str, url: &str, body: Option<Value>) -> Result<Value, String> {
    let auth = format!("Bearer {token}");
    let mut resp = match (method, body) {
        ("POST", Some(b)) => ureq::post(url).header("Authorization", &auth).header("User-Agent", "kiln").header("Accept", "application/vnd.github+json").send_json(b),
        _ => ureq::get(url).header("Authorization", &auth).header("User-Agent", "kiln").header("Accept", "application/vnd.github+json").call(),
    }.map_err(|x| match x { ureq::Error::StatusCode(401) => "GitHub rejected the token".to_string(), ureq::Error::StatusCode(c) => format!("GitHub error {c}"), o => o.to_string() })?;
    resp.body_mut().read_json::<Value>().map_err(|x| x.to_string())
}

pub fn login(token: &str) -> Result<String, String> { api(token, "GET", "https://api.github.com/user", None).map(|v| v["login"].as_str().unwrap_or("").to_string()) }

#[derive(Clone, Debug)] pub struct Repo { pub full: String, pub desc: String, pub private: bool, pub url: String, pub updated: String }
pub fn repos(token: &str) -> Result<Vec<Repo>, String> {
    let mut out = vec![];
    for page in 1..=3 {
        let v = api(token, "GET", &format!("https://api.github.com/user/repos?per_page=100&page={page}&sort=updated&affiliation=owner,collaborator,organization_member"), None)?;
        let a = v.as_array().cloned().unwrap_or_default(); let n = a.len();
        out.extend(a.iter().map(|r| Repo { full: r["full_name"].as_str().unwrap_or("").into(), desc: r["description"].as_str().unwrap_or("").into(), private: r["private"].as_bool().unwrap_or(false), url: r["clone_url"].as_str().unwrap_or("").into(), updated: r["updated_at"].as_str().unwrap_or("").chars().take(10).collect() }));
        if n < 100 { break; }
    }
    Ok(out)
}

pub fn create_repo(token: &str, path: &Path, private: bool) -> Result<String, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let v = api(token, "POST", "https://api.github.com/user/repos", Some(serde_json::json!({ "name": name, "private": private })))?;
    let url = v["clone_url"].as_str().ok_or("GitHub did not return a URL")?.to_string();
    Repository::open(path).map_err(e)?.remote("origin", &url).map_err(e)?;
    push(path, token)?; Ok(url)
}

#[derive(Clone, Debug)] pub struct Issue { pub number: u64, pub title: String, pub pr: bool, pub user: String, pub url: String }
pub fn github_slug(remote: &str) -> Option<String> { let r = remote.strip_prefix("https://github.com/")?.trim_end_matches('/').trim_end_matches(".git"); (r.matches('/').count() == 1).then(|| r.to_string()) }
pub fn issues(token: &str, slug: &str) -> Result<Vec<Issue>, String> {
    let v = api(token, "GET", &format!("https://api.github.com/repos/{slug}/issues?state=open&per_page=50"), None)?;
    Ok(v.as_array().cloned().unwrap_or_default().iter().map(|i| Issue { number: i["number"].as_u64().unwrap_or(0), title: i["title"].as_str().unwrap_or("").into(), pr: i.get("pull_request").is_some(), user: i["user"]["login"].as_str().unwrap_or("").into(), url: i["html_url"].as_str().unwrap_or("").into() }).collect())
}

pub fn branches(path: &Path) -> Vec<(String, bool)> {
    let Ok(repo) = Repository::open(path) else { return vec![] };
    let cur = repo.head().ok().and_then(|h| h.shorthand().map(String::from)).unwrap_or_default();
    repo.branches(Some(git2::BranchType::Local)).into_iter().flatten().flatten().filter_map(|(b, _)| b.name().ok().flatten().map(|n| (n.to_string(), n == cur))).collect()
}
pub fn checkout(path: &Path, name: &str) -> Result<(), String> {
    let repo = Repository::open(path).map_err(e)?; let (obj, r) = repo.revparse_ext(&format!("refs/heads/{name}")).map_err(e)?;
    repo.checkout_tree(&obj, Some(git2::build::CheckoutBuilder::new().safe())).map_err(|_| "Commit or discard your changes first".to_string())?;
    repo.set_head(r.and_then(|r| r.name().map(String::from)).as_deref().unwrap_or(&format!("refs/heads/{name}"))).map_err(e)
}
pub fn new_branch(path: &Path, name: &str) -> Result<(), String> {
    let repo = Repository::open(path).map_err(e)?; let c = repo.head().and_then(|h| h.peel_to_commit()).map_err(|_| "Make a first commit before branching")?;
    repo.branch(name, &c, false).map_err(e)?; drop(c); checkout(path, name)
}

pub fn changelog(path: &Path) -> (String, Vec<String>) {
    let Ok(repo) = Repository::open(path) else { return (String::new(), vec![]) };
    let mut tags: HashMap<git2::Oid, String> = HashMap::new();
    for r in repo.references_glob("refs/tags/*").into_iter().flatten().flatten() { if let (Some(n), Ok(c)) = (r.shorthand(), r.peel_to_commit()) { tags.insert(c.id(), n.to_string()); } }
    let Ok(mut w) = repo.revwalk() else { return (String::new(), vec![]) }; if w.push_head().is_err() { return (String::new(), vec![]); }
    let mut lines = vec![]; let mut last = String::new();
    for (i, oid) in w.flatten().enumerate() { if let Some(t) = tags.get(&oid) { if i > 0 { last = t.clone(); break; } } let Ok(c) = repo.find_commit(oid) else { continue }; lines.push(format!("- {}", c.summary().unwrap_or(""))); if lines.len() >= 60 { break; } }
    (last, lines)
}
pub fn version(path: &Path) -> String { Repository::open(path).ok().and_then(|r| r.describe(git2::DescribeOptions::new().describe_tags()).ok().and_then(|d| d.format(None).ok())).unwrap_or_else(|| "dev".into()) }

pub fn run(cmd: &mut Command, log: &(dyn Fn(String) + Sync)) -> Result<(), String> {
    let mut ch = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|x| format!("Could not start {}: {x}", cmd.get_program().to_string_lossy()))?;
    let (so, se) = (ch.stdout.take().ok_or("no output")?, ch.stderr.take().ok_or("no output")?);
    std::thread::scope(|s| { s.spawn(|| for l in BufReader::new(se).lines().map_while(Result::ok) { log(l) }); for l in BufReader::new(so).lines().map_while(Result::ok) { log(l) } });
    let st = ch.wait().map_err(|x| x.to_string())?; if st.success() { Ok(()) } else { Err(format!("Stopped with {st}")) }
}
