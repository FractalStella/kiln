//! The words after a pull, for the interface. Pulling itself is in `crates/git/`, and `Merged::Done` has the commits.
use crate::platform::git;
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
