//! What is left of pulling and pushing; the rest is in `crates/git/`. The words after a pull go with the interface,
//! `create_repo` with `sharing/`.
use crate::platform::{git, github};
use anyhow::{Context, Result};
use std::path::Path;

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
