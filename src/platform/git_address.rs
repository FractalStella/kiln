//! Addresses of git repositories, and cloning from one.
use crate::platform::git;
use anyhow::{Result, bail};
use std::path::Path;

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

#[cfg(test)]
#[path = "../../tests/unit/platform/git_address/tests.rs"]
mod tests;
