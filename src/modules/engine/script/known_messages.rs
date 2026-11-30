use super::console::is_continuation;
use super::*;

const KNOWN_MARKERS: [&str; 2] = ["resources still in use at exit", "leaked at exit"];
const LABEL: &str = "Known Godot issue";
const LEVEL_PREFIXES: [&str; 2] = ["ERROR: ", "WARNING: "];
const LOG_VIEW_LIMIT: usize = 600;

fn is_known_start(line: &str) -> bool {
    (line.contains("ERROR") || line.contains("WARNING")) && KNOWN_MARKERS.iter().any(|marker| line.contains(marker))
}

fn split_groups(lines: &[String]) -> Vec<(bool, Vec<String>)> {
    let mut groups: Vec<(bool, Vec<String>)> = Vec::new();
    for line in lines {
        if is_known_start(line) {
            groups.push((true, vec![line.clone()]));
            continue;
        }
        if is_continuation(line) {
            if let Some((true, group)) = groups.last_mut() {
                group.push(line.clone());
                continue;
            }
        }
        groups.push((false, vec![line.clone()]));
    }
    groups
}

fn label_group(group: &[String]) -> String {
    let mut message: &str = group[0].trim();
    while let Some(rest) = LEVEL_PREFIXES.iter().find_map(|prefix| message.strip_prefix(prefix)) {
        message = rest.trim_start();
    }
    let details: Vec<&str> = group[1..].iter().map(|line| line.trim()).collect();
    if details.is_empty() { format!("{LABEL}: {message}") } else { format!("{LABEL}: {message} ({})", details.join("; ")) }
}

pub(super) fn visible(lines: Vec<String>, show_known: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    for (known, group) in split_groups(&lines) {
        if !known {
            out.extend(group);
        } else if show_known {
            out.push(label_group(&group));
        }
    }
    out
}

impl Engine {
    pub(super) fn visible_log(&self) -> Vec<String> {
        let raw: Vec<String> = self.host.as_ref().and_then(|host| host.log.lock().ok().map(|log| log.clone())).unwrap_or_default();
        let lines: Vec<String> = visible(raw, self.xf.x.ep.prefs.show_known_godot_messages);
        let skip: usize = lines.len().saturating_sub(LOG_VIEW_LIMIT);
        lines.into_iter().skip(skip).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/known_messages/tests.rs"]
mod tests;
