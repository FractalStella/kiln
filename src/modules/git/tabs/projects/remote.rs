use super::net::api;
use anyhow::Context as _;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn slug_ok(s: &str) -> anyhow::Result<()> {
    if s.matches('/').count() == 1 && !s.contains(char::is_whitespace) {
        Ok(())
    } else {
        Err(anyhow::anyhow!("This project has no GitHub remote yet"))
    }
}

pub fn issue_request(slug: &str, title: &str, body: &str, labels: &[String]) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if title.trim().is_empty() {
        return Err(anyhow::anyhow!("Give the issue a title"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/issues"), json!({"title": title.trim(), "body": body, "labels": labels})))
}
pub fn comment_request(slug: &str, number: u64, body: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if body.trim().is_empty() {
        return Err(anyhow::anyhow!("Write a comment first"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/issues/{number}/comments"), json!({"body": body})))
}
pub fn pr_request(slug: &str, title: &str, body: &str, head: &str, base: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if title.trim().is_empty() || head.is_empty() || base.is_empty() {
        return Err(anyhow::anyhow!("A pull request needs a title, a branch and a target branch"));
    }
    if head == base {
        return Err(anyhow::anyhow!("Pick a different branch than the target"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/pulls"), json!({"title": title.trim(), "body": body, "head": head, "base": base})))
}
pub fn review_request(slug: &str, number: u64, verdict: &str, body: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    let ev = match verdict {
        "approve" => "APPROVE",
        "changes" => "REQUEST_CHANGES",
        _ => "COMMENT",
    };
    if ev != "APPROVE" && body.trim().is_empty() {
        return Err(anyhow::anyhow!("Say what you think in the review text"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/pulls/{number}/reviews"), json!({"event": ev, "body": body})))
}
pub fn close_request(slug: &str, number: u64) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    Ok((format!("https://api.github.com/repos/{slug}/issues/{number}"), json!({"state": "closed"})))
}

fn send(token: &str, method: &str, r: (String, Value)) -> anyhow::Result<String> {
    let v = api(token, method, &r.0, Some(r.1))?;
    Ok(v["html_url"].as_str().unwrap_or("").to_string())
}
pub fn create_issue(token: &str, slug: &str, title: &str, body: &str, labels: &[String]) -> anyhow::Result<String> {
    send(token, "POST", issue_request(slug, title, body, labels)?)
}
pub fn comment(token: &str, slug: &str, number: u64, body: &str) -> anyhow::Result<String> {
    send(token, "POST", comment_request(slug, number, body)?)
}
pub fn create_pr(token: &str, slug: &str, title: &str, body: &str, head: &str, base: &str) -> anyhow::Result<String> {
    send(token, "POST", pr_request(slug, title, body, head, base)?)
}
pub fn review(token: &str, slug: &str, number: u64, verdict: &str, body: &str) -> anyhow::Result<String> {
    send(token, "POST", review_request(slug, number, verdict, body)?)
}
pub fn close_issue(token: &str, slug: &str, number: u64) -> anyhow::Result<String> {
    send(token, "PATCH", close_request(slug, number)?)
}

pub fn person_from(v: &Value) -> crate::team::Member {
    let login = v["login"].as_str().unwrap_or("").to_string();
    let id = v["id"].as_u64().unwrap_or(0);
    let name = v["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(&login).to_string();
    let email = v["email"]
        .as_str()
        .filter(|m| !m.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("{id}+{login}@users.noreply.github.com"));
    crate::team::Member { name, email, github: format!("@{login}"), ..Default::default() }
}
pub fn my_profile(token: &str) -> anyhow::Result<crate::team::Member> {
    let v = api(token, "GET", "https://api.github.com/user", None)?;
    if v["login"].as_str().is_none() {
        return Err(anyhow::anyhow!("GitHub did not say who you are"));
    }
    Ok(person_from(&v))
}
/// The people of a repository on GitHub.
pub struct People {
    pub list: Vec<crate::team::Member>,
    /// GitHub tells who can open it only to those who may push. Without that, these are the people who committed to it.
    pub only_committed: bool,
}
pub fn project_people(token: &str, slug: &str) -> anyhow::Result<People> {
    slug_ok(slug)?;
    let list = |what: &str| super::net::api_list(token, &format!("https://api.github.com/repos/{slug}/{what}"));
    let (found, only_committed) = match list("collaborators") {
        Ok(found) => (found, false),
        Err(_) => (list("contributors")?, true),
    };
    Ok(People { list: found.iter().filter(|v| v["type"].as_str() != Some("Bot")).map(person_from).collect(), only_committed })
}
pub fn add_collaborator(token: &str, slug: &str, user: &str) -> anyhow::Result<String> {
    slug_ok(slug)?;
    let user = user.trim().trim_start_matches('@');
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(anyhow::anyhow!("Type a GitHub username, such as octocat"));
    }
    if token.is_empty() {
        return Err(anyhow::anyhow!("{}. Sign in to GitHub", super::net::TOKEN_REFUSED));
    }
    let url = format!("https://api.github.com/repos/{slug}/collaborators/{user}");
    let answer = ureq::put(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("User-Agent", "kiln")
        .header("Accept", "application/vnd.github+json")
        .send_json(json!({}));
    match answer {
        Ok(r) if r.status().as_u16() == 204 => Ok(format!("{user} already has access")),
        Ok(_) => Ok(format!("Invitation sent to {user}. They accept it from the e-mail GitHub sends")),
        Err(ureq::Error::StatusCode(404)) => Err(anyhow::anyhow!("GitHub has no user called {user}, or you may not invite people here")),
        Err(ureq::Error::StatusCode(403)) => Err(anyhow::anyhow!("Only someone who manages this repository can add people")),
        Err(e) => Err(anyhow::anyhow!("{e}")),
    }
}

pub struct Device {
    pub device_code: String,
    pub user_code: String,
    pub url: String,
    pub interval: u64,
    pub expires: u64,
}
pub fn parse_device(v: &Value) -> anyhow::Result<Device> {
    Ok(Device {
        device_code: v["device_code"]
            .as_str()
            .ok_or_else(|| v["error_description"].as_str().unwrap_or("GitHub did not start the login").to_string())
            .map_err(anyhow::Error::msg)?
            .to_string(),
        user_code: v["user_code"].as_str().unwrap_or("").to_string(),
        url: v["verification_uri"].as_str().unwrap_or("https://github.com/login/device").to_string(),
        interval: v["interval"].as_u64().unwrap_or(5),
        expires: v["expires_in"].as_u64().unwrap_or(900),
    })
}
pub enum Poll {
    Wait(u64),
    Token(String),
    Failed(String),
}
pub fn parse_poll(v: &Value, interval: u64) -> Poll {
    if let Some(t) = v["access_token"].as_str() {
        return Poll::Token(t.to_string());
    }
    match v["error"].as_str() {
        Some("authorization_pending") => Poll::Wait(interval),
        Some("slow_down") => Poll::Wait(interval + 5),
        Some("expired_token") => Poll::Failed("The code expired: start again".into()),
        Some("access_denied") => Poll::Failed("You cancelled the login".into()),
        Some(o) => Poll::Failed(format!("GitHub said: {o}")),
        None => Poll::Failed("Unexpected answer from GitHub".into()),
    }
}
fn form(url: &str, fields: &[(&str, &str)]) -> anyhow::Result<Value> {
    let mut r = ureq::post(url).header("Accept", "application/json").header("User-Agent", "kiln").send_form(fields.iter().copied())?;
    r.body_mut().read_json::<Value>().map_err(anyhow::Error::from)
}
pub fn device_start(client_id: &str) -> anyhow::Result<Device> {
    if client_id.trim().is_empty() {
        return Err(anyhow::anyhow!(
            "Add your GitHub OAuth app's client id first (Settings > Developer settings > OAuth Apps, tick Device Flow)"
        ));
    }
    parse_device(&form("https://github.com/login/device/code", &[("client_id", client_id.trim()), ("scope", "repo read:user")])?)
}
pub fn device_poll(client_id: &str, d: &Device) -> anyhow::Result<Poll> {
    Ok(parse_poll(
        &form(
            "https://github.com/login/oauth/access_token",
            &[
                ("client_id", client_id.trim()),
                ("device_code", &d.device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        )?,
        d.interval,
    ))
}

pub fn steamcmd_dir() -> Option<PathBuf> {
    super::net::dir().map(|d| d.join("steamcmd"))
}
pub fn steamcmd_url() -> &'static str {
    if cfg!(windows) {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip"
    } else if cfg!(target_os = "macos") {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_osx.tar.gz"
    } else {
        "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_linux.tar.gz"
    }
}
fn steamcmd_in(folder: &Path) -> PathBuf {
    folder.join(if cfg!(windows) { "steamcmd.exe" } else { "steamcmd.sh" })
}
/// The steamcmd that Kiln downloaded, or else the one that is installed.
pub fn steamcmd_here() -> PathBuf {
    steamcmd_dir().map(|d| steamcmd_in(&d)).filter(|exe| exe.exists()).unwrap_or_else(|| "steamcmd".into())
}
pub fn steamcmd(log: &(dyn Fn(String) + Sync)) -> anyhow::Result<PathBuf> {
    let d = steamcmd_dir().context("No data folder")?;
    let exe = steamcmd_in(&d);
    if exe.exists() {
        return Ok(exe);
    }
    log("Downloading steamcmd from Valve…".into());
    std::fs::create_dir_all(&d)?;
    let mut r = ureq::get(steamcmd_url()).call().map_err(|e| anyhow::anyhow!("Could not download steamcmd: {e}"))?;
    let bytes = r.body_mut().with_config().limit(60 << 20).read_to_vec()?;
    if cfg!(windows) {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        z.extract(&d)?;
    } else {
        let gz = flate2::read::GzDecoder::new(std::io::Cursor::new(bytes));
        tar::Archive::new(gz).unpack(&d)?;
    }
    if exe.exists() { Ok(exe) } else { Err(anyhow::anyhow!("steamcmd archive had no steamcmd program")) }
}
fn program_path(program: &str, search: Option<std::ffi::OsString>, windows: bool) -> PathBuf {
    let plain = PathBuf::from(program);
    if !windows || plain.extension().is_some() || plain.components().count() > 1 {
        return plain;
    }
    for folder in search.iter().flat_map(std::env::split_paths) {
        for ending in ["exe", "cmd", "bat"] {
            let found = folder.join(format!("{program}.{ending}"));
            if found.is_file() {
                return found;
            }
        }
    }
    plain
}
/// The program and the arguments of an editor setting. A program whose path has spaces stands in quotes, or alone.
fn editor_parts(editor: &str) -> Option<(&str, Vec<&str>)> {
    let editor = editor.trim();
    if Path::new(editor).is_file() {
        return Some((editor, vec![]));
    }
    let (program, rest) = match editor.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?,
        None => editor.split_once(char::is_whitespace).unwrap_or((editor, "")),
    };
    (!program.is_empty()).then(|| (program, rest.split_whitespace().collect()))
}
pub fn open_with(editor: &str, path: &Path) -> anyhow::Result<()> {
    let (prog, args) = editor_parts(editor).context("No editor set for this project")?;
    crate::quiet_command::quiet_command(program_path(prog, std::env::var_os("PATH"), cfg!(windows)))
        .args(args)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("Could not start {prog}: {e}"))
}

// An outside terminal on purpose: Kiln's own terminal (ui::code::terminal) lives inside the Code module's IDE, and the
// Git tracker only needs a shell in the project folder for the git commands it has no button for.
pub fn open_shell(dir: &Path) -> anyhow::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    {
        let r = Command::new("wt")
            .arg("-d")
            .arg(dir)
            .spawn()
            .or_else(|_| Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn());
        return r.map(|_| ()).map_err(|e| anyhow::anyhow!("Could not open a terminal in {}: {e}", dir.display()));
    }
    #[cfg(not(windows))]
    {
        for t in ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "kitty", "alacritty", "xterm"] {
            if Command::new(t).current_dir(dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err(anyhow::anyhow!("Could not open a terminal in {}: no terminal program found", dir.display()))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/remote/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/remote/program_tests.rs"]
mod program_tests;
