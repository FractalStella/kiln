use super::net::api;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn slug_ok(s: &str) -> Result<(), String> { if s.matches('/').count() == 1 && !s.contains(char::is_whitespace) { Ok(()) } else { Err("This project has no GitHub remote yet".into()) } }

pub fn issue_request(slug: &str, title: &str, body: &str, labels: &[String]) -> Result<(String, Value), String> { slug_ok(slug)?; if title.trim().is_empty() { return Err("Give the issue a title".into()); } Ok((format!("https://api.github.com/repos/{slug}/issues"), json!({"title": title.trim(), "body": body, "labels": labels}))) }
pub fn comment_request(slug: &str, number: u64, body: &str) -> Result<(String, Value), String> { slug_ok(slug)?; if body.trim().is_empty() { return Err("Write a comment first".into()); } Ok((format!("https://api.github.com/repos/{slug}/issues/{number}/comments"), json!({"body": body}))) }
pub fn pr_request(slug: &str, title: &str, body: &str, head: &str, base: &str) -> Result<(String, Value), String> { slug_ok(slug)?; if title.trim().is_empty() || head.is_empty() || base.is_empty() { return Err("A pull request needs a title, a branch and a target branch".into()); } if head == base { return Err("Pick a different branch than the target".into()); } Ok((format!("https://api.github.com/repos/{slug}/pulls"), json!({"title": title.trim(), "body": body, "head": head, "base": base}))) }
pub fn review_request(slug: &str, number: u64, verdict: &str, body: &str) -> Result<(String, Value), String> { slug_ok(slug)?; let ev = match verdict { "approve" => "APPROVE", "changes" => "REQUEST_CHANGES", _ => "COMMENT" }; if ev != "APPROVE" && body.trim().is_empty() { return Err("Say what you think in the review text".into()); } Ok((format!("https://api.github.com/repos/{slug}/pulls/{number}/reviews"), json!({"event": ev, "body": body}))) }
pub fn close_request(slug: &str, number: u64) -> Result<(String, Value), String> { slug_ok(slug)?; Ok((format!("https://api.github.com/repos/{slug}/issues/{number}"), json!({"state": "closed"}))) }

fn send(token: &str, method: &str, r: (String, Value)) -> Result<String, String> { let v = api(token, method, &r.0, Some(r.1))?; Ok(v["html_url"].as_str().unwrap_or("").to_string()) }
pub fn create_issue(token: &str, slug: &str, title: &str, body: &str, labels: &[String]) -> Result<String, String> { send(token, "POST", issue_request(slug, title, body, labels)?) }
pub fn comment(token: &str, slug: &str, number: u64, body: &str) -> Result<String, String> { send(token, "POST", comment_request(slug, number, body)?) }
pub fn create_pr(token: &str, slug: &str, title: &str, body: &str, head: &str, base: &str) -> Result<String, String> { send(token, "POST", pr_request(slug, title, body, head, base)?) }
pub fn review(token: &str, slug: &str, number: u64, verdict: &str, body: &str) -> Result<String, String> { send(token, "POST", review_request(slug, number, verdict, body)?) }
pub fn close_issue(token: &str, slug: &str, number: u64) -> Result<String, String> { send(token, "PATCH", close_request(slug, number)?) }

pub struct Device { pub device_code: String, pub user_code: String, pub url: String, pub interval: u64, pub expires: u64 }
pub fn parse_device(v: &Value) -> Result<Device, String> { Ok(Device { device_code: v["device_code"].as_str().ok_or_else(|| v["error_description"].as_str().unwrap_or("GitHub did not start the login").to_string())?.to_string(), user_code: v["user_code"].as_str().unwrap_or("").to_string(), url: v["verification_uri"].as_str().unwrap_or("https://github.com/login/device").to_string(), interval: v["interval"].as_u64().unwrap_or(5), expires: v["expires_in"].as_u64().unwrap_or(900) }) }
pub enum Poll { Wait(u64), Token(String), Failed(String) }
pub fn parse_poll(v: &Value, interval: u64) -> Poll { if let Some(t) = v["access_token"].as_str() { return Poll::Token(t.to_string()); } match v["error"].as_str() { Some("authorization_pending") => Poll::Wait(interval), Some("slow_down") => Poll::Wait(interval + 5), Some("expired_token") => Poll::Failed("The code expired: start again".into()), Some("access_denied") => Poll::Failed("You cancelled the login".into()), Some(o) => Poll::Failed(format!("GitHub said: {o}")), None => Poll::Failed("Unexpected answer from GitHub".into()) } }
fn form(url: &str, fields: &[(&str, &str)]) -> Result<Value, String> { let mut r = ureq::post(url).header("Accept", "application/json").header("User-Agent", "kiln").send_form(fields.iter().copied()).map_err(|e| e.to_string())?; r.body_mut().read_json::<Value>().map_err(|e| e.to_string()) }
pub fn device_start(client_id: &str) -> Result<Device, String> { if client_id.trim().is_empty() { return Err("Add your GitHub OAuth app's client id first (Settings > Developer settings > OAuth Apps, tick Device Flow)".into()); } parse_device(&form("https://github.com/login/device/code", &[("client_id", client_id.trim()), ("scope", "repo read:user")])?) }
pub fn device_poll(client_id: &str, d: &Device) -> Result<Poll, String> { Ok(parse_poll(&form("https://github.com/login/oauth/access_token", &[("client_id", client_id.trim()), ("device_code", &d.device_code), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")])?, d.interval)) }

pub fn steamcmd_dir() -> Option<PathBuf> { super::net::dir().map(|d| d.join("steamcmd")) }
pub fn steamcmd_url() -> &'static str { if cfg!(windows) { "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip" } else if cfg!(target_os = "macos") { "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_osx.tar.gz" } else { "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_linux.tar.gz" } }
pub fn steamcmd(log: &(dyn Fn(String) + Sync)) -> Result<PathBuf, String> {
    let d = steamcmd_dir().ok_or("No data folder")?; let exe = d.join(if cfg!(windows) { "steamcmd.exe" } else { "steamcmd.sh" }); if exe.exists() { return Ok(exe); }
    log("Downloading steamcmd from Valve…".into()); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut r = ureq::get(steamcmd_url()).call().map_err(|e| format!("Could not download steamcmd: {e}"))?; let bytes = r.body_mut().with_config().limit(60 << 20).read_to_vec().map_err(|e| e.to_string())?;
    if cfg!(windows) { let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?; z.extract(&d).map_err(|e| e.to_string())?; }
    else { let gz = flate2::read::GzDecoder::new(std::io::Cursor::new(bytes)); tar::Archive::new(gz).unpack(&d).map_err(|e| e.to_string())?; }
    if exe.exists() { Ok(exe) } else { Err("steamcmd archive had no steamcmd program".into()) }
}
fn program_path(program: &str, search: Option<std::ffi::OsString>, windows: bool) -> PathBuf {
    let plain = PathBuf::from(program);
    if !windows || plain.extension().is_some() || plain.components().count() > 1 { return plain; }
    for folder in search.iter().flat_map(std::env::split_paths) {
        for ending in ["exe", "cmd", "bat"] { let found = folder.join(format!("{program}.{ending}")); if found.is_file() { return found; } }
    }
    plain
}
pub fn open_with(editor: &str, path: &Path) -> Result<(), String> {
    let mut parts = editor.split_whitespace(); let prog = parts.next().ok_or("No editor set for this project")?;
    crate::engine_command::engine_command(program_path(prog, std::env::var_os("PATH"), cfg!(windows))).args(parts).arg(path).spawn().map(|_| ()).map_err(|e| format!("Could not start {prog}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn requests_are_built_and_validated() {
        let (u, b) = issue_request("a/b", " Bug ", "text", &["bug".into()]).unwrap(); assert_eq!(u, "https://api.github.com/repos/a/b/issues"); assert_eq!(b["title"], "Bug"); assert!(issue_request("", "x", "", &[]).is_err()); assert!(issue_request("a/b", "  ", "", &[]).is_err());
        assert!(comment_request("a/b", 3, "ok").unwrap().0.ends_with("/issues/3/comments")); assert!(comment_request("a/b", 3, " ").is_err());
        assert!(pr_request("a/b", "T", "", "feat", "main").unwrap().1["head"] == "feat"); assert!(pr_request("a/b", "T", "", "main", "main").is_err());
        assert_eq!(review_request("a/b", 1, "approve", "").unwrap().1["event"], "APPROVE"); assert!(review_request("a/b", 1, "changes", "").is_err()); assert_eq!(review_request("a/b", 1, "changes", "fix").unwrap().1["event"], "REQUEST_CHANGES");
        assert_eq!(close_request("a/b", 4).unwrap().1["state"], "closed");
    }
    #[test] fn device_flow_parsing() {
        let d = parse_device(&json!({"device_code": "dc", "user_code": "ABCD-1234", "verification_uri": "https://github.com/login/device", "interval": 5, "expires_in": 900})).unwrap(); assert_eq!(d.user_code, "ABCD-1234"); assert!(parse_device(&json!({"error_description": "bad id"})).is_err());
        assert!(matches!(parse_poll(&json!({"error": "authorization_pending"}), 5), Poll::Wait(5))); assert!(matches!(parse_poll(&json!({"error": "slow_down"}), 5), Poll::Wait(10))); assert!(matches!(parse_poll(&json!({"access_token": "gho_x"}), 5), Poll::Token(t) if t == "gho_x")); assert!(matches!(parse_poll(&json!({"error": "access_denied"}), 5), Poll::Failed(_)));
    }
    #[test] fn ssh_urls_are_accepted() { assert!(super::super::net::clone_ok("git@github.com:a/b.git")); assert!(super::super::net::clone_ok("ssh://git@host/a/b")); assert!(!super::super::net::clone_ok("ftp://x")); assert_eq!(super::super::net::repo_name("git@github.com:a/b.git"), "b"); }
}

#[cfg(test)]
mod program_tests {
    use super::*;
    #[test] fn a_windows_editor_that_is_a_cmd_file_is_found_on_the_path() {
        let dir = std::env::temp_dir().join(format!("kiln-editor-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("code.cmd"), "").unwrap();
        let search = Some(dir.clone().into_os_string());
        assert_eq!(program_path("code", search.clone(), true), dir.join("code.cmd"));
        assert_eq!(program_path("code", search.clone(), false), PathBuf::from("code"));
        assert_eq!(program_path("missing", search, true), PathBuf::from("missing"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
