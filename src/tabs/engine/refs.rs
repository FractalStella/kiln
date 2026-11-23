use std::path::{Path, PathBuf};

const TEXT_EXTENSIONS: [&str; 14] = ["tscn", "tres", "gd", "kn", "cfg", "godot", "json", "kdlg", "import", "gdshader", "gdshaderinc", "md", "txt", "csv"];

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
        if updated != text && std::fs::write(&file, updated).is_ok() {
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
        if text.contains(&from) && std::fs::write(&file, text.replace(&from, &to)).is_ok() {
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
        if touched && std::fs::write(&file, text).is_ok() {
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
mod tests {
    use super::*;

    #[test]
    fn paths_are_rewritten_on_whole_names_only() {
        let text: &str = "path=\"res://art/hero.png\"\nother=\"res://art/hero.png.import\"\nlike=\"res://art/hero.png2\"";
        let out: String = replace_path_in_text(text, "res://art/hero.png", "res://chars/hero.png");
        assert!(out.contains("path=\"res://chars/hero.png\""));
        assert!(out.contains("res://art/hero.png2"));
        assert!(out.contains("res://chars/hero.png.import"));
    }

    #[test]
    fn replacing_is_case_insensitive_and_keeps_the_rest() {
        assert_eq!(replace_all_ci("Hero hero HERO", "hero", "ally"), "ally ally ally");
        assert_eq!(replace_in_line("a\nfoo Foo\nc", 1, "foo", "x").unwrap(), "a\nx x\nc");
        assert!(replace_in_line("a\nb", 0, "zzz", "x").is_none());
        assert!(replace_in_line("a\nb", 9, "a", "x").is_none());
    }

    #[test]
    fn project_files_follow_a_rename_on_disk() {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-refs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scenes")).unwrap();
        std::fs::write(dir.join("scenes/a.tscn"), "[ext_resource path=\"res://old.gd\"]\n[connection signal=\"x\" method=\"on_hit\"]\n").unwrap();
        assert_eq!(move_references(&dir, "res://old.gd", "res://new.gd"), 1);
        assert_eq!(rename_method_in_scenes(&dir, "on_hit", "on_damage"), 1);
        let text: String = std::fs::read_to_string(dir.join("scenes/a.tscn")).unwrap();
        assert!(text.contains("res://new.gd") && text.contains("method=\"on_damage\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ini_values_are_read_and_written() {
        let text: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[rendering]\n\ntextures/streaming/enabled=false\n";
        assert_eq!(ini_get(text, "rendering", "textures/streaming/enabled").as_deref(), Some("false"));
        let changed: String = ini_set(text, "rendering", "textures/streaming/enabled", "true");
        assert_eq!(ini_get(&changed, "rendering", "textures/streaming/enabled").as_deref(), Some("true"));
        let added: String = ini_set(text, "rendering", "lights_and_shadows/contact_shadow/enabled", "true");
        assert!(ini_get(&added, "rendering", "lights_and_shadows/contact_shadow/enabled").is_some());
        let fresh: String = ini_set("config_version=5\n", "display", "window/size/viewport_width", "1920");
        assert_eq!(ini_get(&fresh, "display", "window/size/viewport_width").as_deref(), Some("1920"));
    }

    #[test]
    fn picks_are_applied_per_line() {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-picks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file: PathBuf = dir.join("a.gd");
        std::fs::write(&file, "var speed = 1\nvar speed2 = speed\n").unwrap();
        let (files, lines) = replace_picks(&[(file.clone(), 1)], "speed", "pace");
        assert_eq!((files, lines), (1, 1));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "var speed = 1\nvar pace2 = pace\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
