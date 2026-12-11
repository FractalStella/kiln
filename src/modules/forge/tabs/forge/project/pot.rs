use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SCENE_KEYS: [&str; 7] = ["text", "title", "tooltip_text", "placeholder_text", "dialog_text", "ok_button_text", "cancel_button_text"];

/// A Godot or GDScript string's text with its escapes undone, in one pass (also used by core/tres_data.rs).
pub(super) fn unescape(raw: &str) -> String {
    let mut out: String = String::new();
    let mut chars = raw.chars();
    while let Some(letter) = chars.next() {
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn quoted_at(text: &str) -> Option<(String, usize)> {
    let quote: char = text.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let mut escaped: bool = false;
    for (index, letter) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if letter == '\\' {
            escaped = true;
        } else if letter == quote {
            return Some((unescape(&text[1..index]), index + 1));
        }
    }
    None
}

fn script_strings(source: &str) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let mut rest: &str = line;
        while let Some(at) = rest.find("tr(") {
            let before_ok: bool = at == 0 || !rest[..at].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_');
            let after: &str = rest[at + 3..].trim_start();
            if before_ok {
                if let Some((text, _)) = quoted_at(after) {
                    if !text.is_empty() {
                        found.push((text, line_index + 1));
                    }
                }
            }
            rest = &rest[at + 3..];
        }
    }
    found
}

fn scene_strings(source: &str) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let Some((key, value)) = line.split_once(" = ") else { continue };
        let key: &str = key.trim();
        let plain: &str = key.rsplit('/').next().unwrap_or(key);
        if !SCENE_KEYS.contains(&plain) {
            continue;
        }
        if let Some((text, _)) = quoted_at(value.trim()) {
            if !text.is_empty() && text.chars().any(|c| c.is_alphabetic()) {
                found.push((text, line_index + 1));
            }
        }
    }
    found
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        let name: String = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "addons" || name == "builds" {
            continue;
        }
        if path.is_dir() {
            files(&path, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("gd" | "tscn" | "tres" | "kn")) {
            out.push(path);
        }
    }
}

fn quote(text: &str) -> String {
    let mut lines: Vec<String> = text
        .split_inclusive('\n')
        .map(|part| format!("\"{}\"", part.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")))
        .collect();
    if lines.is_empty() {
        lines.push("\"\"".to_string());
    }
    if lines.len() > 1 {
        lines.insert(0, "\"\"".to_string());
    }
    lines.join("\n")
}

pub fn render(entries: &BTreeMap<String, Vec<String>>, name: &str) -> String {
    let mut out: String = format!(
        "# Translation template for {name}\nmsgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: {name}\\n\"\n\"MIME-Version: 1.0\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"Content-Transfer-Encoding: 8bit\\n\"\n"
    );
    for (text, places) in entries {
        out.push('\n');
        for place in places {
            out.push_str(&format!("#: {place}\n"));
        }
        out.push_str(&format!("msgid {}\nmsgstr \"\"\n", quote(text)));
    }
    out
}

/// Every quoted string in the project's own scripts and every Label/Button text in its scenes.
pub fn strings(project: &Path) -> Vec<String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    files(project, &mut paths);
    let mut out: Vec<String> = vec![];
    for path in paths {
        let Ok(source) = std::fs::read_to_string(&path) else { continue };
        let found = match path.extension().and_then(|e| e.to_str()) {
            Some("gd" | "kn") => script_strings(&source),
            _ => scene_strings(&source),
        };
        out.extend(found.into_iter().map(|f| f.0));
    }
    out.sort();
    out.dedup();
    out
}

/// The singular/plural pairs of tn("one", "many", n) calls in scripts.
pub fn plural_pairs(project: &Path) -> Vec<(String, String)> {
    let mut paths: Vec<PathBuf> = Vec::new();
    files(project, &mut paths);
    let mut out = vec![];
    for path in paths.iter().filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("gd" | "kn"))) {
        let Ok(source) = std::fs::read_to_string(path) else { continue };
        let mut rest = source.as_str();
        while let Some(at) = rest.find("tn(") {
            rest = rest[at + 3..].trim_start();
            let Some((one, used)) = quoted_at(rest) else { continue };
            let after = rest[used..].trim_start().strip_prefix(',').unwrap_or("").trim_start();
            if let Some((many, _)) = quoted_at(after) {
                out.push((one, many));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn generate(project: &Path) -> (String, usize) {
    let mut paths: Vec<PathBuf> = Vec::new();
    files(project, &mut paths);
    paths.sort();
    let mut entries: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in paths {
        let Ok(source) = std::fs::read_to_string(&path) else { continue };
        let found: Vec<(String, usize)> = match path.extension().and_then(|e| e.to_str()) {
            Some("gd" | "kn") => script_strings(&source),
            _ => scene_strings(&source),
        };
        let relative: String = path.strip_prefix(project).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        for (text, line) in found {
            let places: &mut Vec<String> = entries.entry(text).or_default();
            let place: String = format!("res://{relative}:{line}");
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    let name: String = project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "game".to_string());
    (render(&entries, &name), entries.len())
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/pot/tests.rs"]
mod tests;
