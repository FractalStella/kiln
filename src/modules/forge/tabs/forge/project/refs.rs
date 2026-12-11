use std::path::{Path, PathBuf};

const TEXT_EXTENSIONS: [&str; 15] =
    ["tscn", "tres", "gd", "kn", "cs", "cfg", "godot", "json", "kdlg", "import", "gdshader", "gdshaderinc", "md", "txt", "csv"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path: PathBuf = entry.path();
        let name: String = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || matches!(name.as_str(), "builds" | "node_modules" | "target") {
            continue;
        }
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| TEXT_EXTENSIONS.contains(&extension)) {
            out.push(path);
        }
    }
}

pub fn replace_path_in_text(text: &str, old: &str, new: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut rest: &str = text;
    while let Some(at) = rest.find(old) {
        let end: usize = at + old.len();
        let boundary: bool = rest[end..].chars().next().is_none_or(|next| !(next.is_alphanumeric() || next == '_' || next == '-'));
        out.push_str(&rest[..at]);
        out.push_str(if boundary { new } else { old });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Project files (outside `target`) that mention `target` by its res:// path.
pub fn users_of(project: &Path, target: &Path) -> Vec<PathBuf> {
    let Ok(rel) = target.strip_prefix(project) else { return vec![] };
    let res = format!("res://{}", rel.to_string_lossy().replace('\\', "/"));
    let folder = target.is_dir();
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    files
        .into_iter()
        .filter(|file| !file.starts_with(target) && !file.to_string_lossy().ends_with(".import"))
        .filter(|file| {
            let Ok(text) = std::fs::read_to_string(file) else { return false };
            if folder { text.contains(&format!("{res}/")) } else { replace_path_in_text(&text, &res, "\u{0}") != text }
        })
        .collect()
}

pub fn move_references(project: &Path, old_res: &str, new_res: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed: usize = 0;
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains(old_res) {
            continue;
        }
        let updated: String = replace_path_in_text(&text, old_res, new_res);
        if updated != text && crate::util::files::save_file(&file, updated).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// Renames `method="old"` only in connections whose target node holds `script_res`.
pub fn rename_method_for_script(project: &Path, script_res: &str, old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed: usize = 0;
    for file in files.into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "tscn")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains(script_res) || !text.contains(&format!("method=\"{old}\"")) {
            continue;
        }
        let owners: Vec<String> = crate::lsp_engine::script_uses_in_scene("", &text, script_res)
            .into_iter()
            .map(|u| if u.owner.is_empty() { ".".to_string() } else { u.owner.join("/") })
            .collect();
        let mut out: Vec<String> = vec![];
        let mut touched = false;
        for line in text.split('\n') {
            if line.starts_with("[connection ")
                && line.contains(&format!("method=\"{old}\""))
                && owners.iter().any(|o| line.contains(&format!(" to=\"{o}\"")))
            {
                out.push(line.replace(&format!("method=\"{old}\""), &format!("method=\"{new}\"")));
                touched = true;
            } else {
                out.push(line.to_string());
            }
        }
        if touched && crate::util::files::save_file(&file, out.join("\n")).is_ok() {
            changed += 1;
        }
    }
    changed
}

pub fn rename_method_in_scenes(project: &Path, old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let from: String = format!("method=\"{old}\"");
    let to: String = format!("method=\"{new}\"");
    let mut changed: usize = 0;
    for file in files.into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "tscn" || extension == "tres")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if text.contains(&from) && crate::util::files::save_file(&file, text.replace(&from, &to)).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// True when the script source declares `old` as an exported variable.
pub fn exports_var(source: &str, name: &str) -> bool {
    let mut exported = false;
    for line in source.lines() {
        let t = line.trim();
        let declares = |rest: &str| {
            let rest = rest.trim_start();
            rest.strip_prefix(name).is_some_and(|after| after.starts_with([' ', ':', '=']) || after.is_empty())
        };
        if t.starts_with("@export") {
            if let Some(at) = t.find("var ") {
                if declares(&t[at + 4..]) {
                    return true;
                }
            }
            exported = true;
            continue;
        }
        if exported && t.strip_prefix("var ").is_some_and(declares) {
            return true;
        }
        exported = false;
    }
    false
}

/// Renames the saved value `old = ...` to `new = ...` on every scene node that uses one of `scripts` (res:// paths).
pub fn rename_property_in_scenes(project: &Path, scripts: &[String], old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed = 0;
    for file in files.into_iter().filter(|p| p.extension().is_some_and(|x| x == "tscn")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let ids: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("[ext_resource") && scripts.iter().any(|s| l.contains(&format!("path=\"{s}\""))))
            .filter_map(|l| l.split("id=\"").nth(1).and_then(|r| r.split('"').next()).map(String::from))
            .collect();
        if ids.is_empty() {
            continue;
        }
        let blocks: Vec<&str> = text.split_inclusive('\n').collect();
        let mut out = String::with_capacity(text.len());
        let mut in_node = false;
        let mut uses = false;
        let mut block: Vec<String> = vec![];
        let flush = |block: &mut Vec<String>, uses: bool, out: &mut String| {
            for l in block.drain(..) {
                if uses && l.starts_with(&format!("{old} = ")) {
                    out.push_str(&l.replacen(&format!("{old} = "), &format!("{new} = "), 1));
                } else {
                    out.push_str(&l);
                }
            }
        };
        for line in blocks {
            if line.starts_with('[') {
                flush(&mut block, in_node && uses, &mut out);
                in_node = line.starts_with("[node ");
                uses = false;
            }
            if in_node && ids.iter().any(|id| line.trim() == format!("script = ExtResource(\"{id}\")")) {
                uses = true;
            }
            block.push(line.to_string());
        }
        flush(&mut block, in_node && uses, &mut out);
        if out != text && crate::util::files::save_file(&file, out).is_ok() {
            changed += 1;
        }
    }
    changed
}

pub fn replace_all_ci(text: &str, find: &str, with: &str) -> String {
    if find.is_empty() {
        return text.to_string();
    }
    let lower_text: String = text.to_lowercase();
    let lower_find: String = find.to_lowercase();
    if lower_text.len() != text.len() {
        return text.replace(find, with);
    }
    let mut out: String = String::new();
    let mut cursor: usize = 0;
    while let Some(found) = lower_text[cursor..].find(&lower_find) {
        let start: usize = cursor + found;
        out.push_str(&text[cursor..start]);
        out.push_str(with);
        cursor = start + find.len();
    }
    out.push_str(&text[cursor..]);
    out
}

pub fn replace_in_line(text: &str, line: usize, find: &str, with: &str) -> Option<String> {
    let mut lines: Vec<String> = text.split('\n').map(|piece| piece.to_string()).collect();
    let target: &mut String = lines.get_mut(line)?;
    let updated: String = replace_all_ci(target, find, with);
    if updated == *target {
        return None;
    }
    *target = updated;
    Some(lines.join("\n"))
}

pub fn replace_picks(picks: &[(PathBuf, u32)], find: &str, with: &str) -> (usize, usize) {
    let mut files: Vec<PathBuf> = picks.iter().map(|pick| pick.0.clone()).collect();
    files.sort();
    files.dedup();
    let (mut files_changed, mut lines_changed): (usize, usize) = (0, 0);
    for file in files {
        let Ok(mut text) = std::fs::read_to_string(&file) else { continue };
        let mut touched: bool = false;
        for (path, line) in picks.iter().filter(|pick| pick.0 == file) {
            let _ = path;
            if let Some(next) = replace_in_line(&text, *line as usize, find, with) {
                text = next;
                touched = true;
                lines_changed += 1;
            }
        }
        if touched && crate::util::files::save_file(&file, text).is_ok() {
            files_changed += 1;
        }
    }
    (files_changed, lines_changed)
}

pub fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside: bool = false;
    for line in text.lines() {
        let trimmed: &str = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            inside = &trimmed[1..trimmed.len() - 1] == section;
        } else if inside {
            if let Some((name, value)) = trimmed.split_once('=') {
                if name.trim() == key {
                    return Some(value.trim().to_string());
                }
            }
        }
    }
    None
}

pub fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    let header: String = format!("[{section}]");
    let mut section_at: Option<usize> = None;
    let mut insert_at: Option<usize> = None;
    let mut replaced: bool = false;
    for index in 0..lines.len() {
        let trimmed: String = lines[index].trim().to_string();
        if trimmed == header {
            section_at = Some(index);
            insert_at = Some(index + 1);
            continue;
        }
        if section_at.is_some() && !replaced {
            if trimmed.starts_with('[') {
                break;
            }
            if let Some((name, _)) = trimmed.split_once('=') {
                if name.trim() == key {
                    lines[index] = format!("{key}={value}");
                    replaced = true;
                } else {
                    insert_at = Some(index + 1);
                }
            }
        }
    }
    if !replaced {
        match (section_at, insert_at) {
            (Some(_), Some(at)) => lines.insert(at, format!("{key}={value}")),
            _ => {
                if !lines.last().is_some_and(|line| line.is_empty()) && !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(header);
                lines.push(String::new());
                lines.push(format!("{key}={value}"));
            }
        }
    }
    let mut out: String = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/refs/tests.rs"]
mod tests;
