use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub class: String,
    pub base: String,
    pub path: String,
    pub icon: String,
    pub is_abstract: bool,
    pub is_tool: bool,
    pub language: String,
}

struct Head {
    class: Option<String>,
    extends: Option<String>,
    icon: String,
    is_abstract: bool,
    is_tool: bool,
}

/// The line behind the notes that can stand before `class_name` and `extends` (`@tool`, `@icon("…")`).
pub fn after_notes(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        rest = if let Some(after) = rest.strip_prefix("@icon(") {
            after.split_once(')').map_or("", |(_, r)| r)
        } else if let Some(after) = ["@tool", "@abstract", "@static_unload"].into_iter().find_map(|note| rest.strip_prefix(note)) {
            after
        } else {
            return rest;
        }
        .trim_start();
    }
}

fn head_of(text: &str) -> Head {
    let mut head = Head { class: None, extends: None, icon: String::new(), is_abstract: false, is_tool: false };
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("func ")
            || line.starts_with("var ")
            || line.starts_with("const ")
            || line.starts_with("signal ")
            || line.starts_with("static func ")
        {
            break;
        }
        let rest = after_notes(line);
        let notes = &line[..line.len() - rest.len()];
        head.is_tool |= notes.contains("@tool");
        head.is_abstract |= notes.contains("@abstract");
        if let Some((_, icon)) = notes.split_once("@icon(") {
            head.icon = icon.split('"').nth(1).unwrap_or("").to_string();
        }
        if let Some(after) = rest.strip_prefix("class_name ") {
            let name: String = after.trim().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                head.class = Some(name);
            }
            if let Some(at) = after.find("extends ") {
                head.extends = Some(after[at + 8..].trim().to_string());
            }
        } else if let Some(after) = rest.strip_prefix("extends ") {
            head.extends = Some(after.trim().to_string());
        }
    }
    head
}

fn scripts(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if !path.join(".gdignore").exists() {
                scripts(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "gd") {
            out.push(path);
        }
    }
}

fn res(project: &Path, file: &Path) -> String {
    format!("res://{}", file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/"))
}

/// The global classes Godot's editor would list for the project's GDScript files.
pub fn gdscript_entries(project: &Path) -> Vec<Entry> {
    let mut files = vec![];
    scripts(project, &mut files);
    let heads: Vec<(String, Head)> =
        files.iter().filter_map(|f| std::fs::read_to_string(f).ok().map(|t| (res(project, f), head_of(&t)))).collect();
    let base_of = |start: &Option<String>| -> String {
        let mut current = start.clone();
        for _ in 0..16 {
            let Some(text) = current.clone() else { return "RefCounted".to_string() };
            let quoted = text.trim().trim_start_matches('"').trim_end_matches('"').to_string();
            if text.trim().starts_with('"') {
                match heads.iter().find(|(p, _)| *p == quoted) {
                    Some((_, h)) if h.class.is_some() => return h.class.clone().unwrap_or_default(),
                    Some((_, h)) => current = h.extends.clone(),
                    None => return "RefCounted".to_string(),
                }
            } else {
                return text.split(['.', ' ']).next().unwrap_or("RefCounted").to_string();
            }
        }
        "RefCounted".to_string()
    };
    let mut out: Vec<Entry> = heads
        .iter()
        .filter_map(|(path, h)| {
            h.class.clone().map(|class| Entry {
                class,
                base: base_of(&h.extends),
                path: path.clone(),
                icon: h.icon.clone(),
                is_abstract: h.is_abstract,
                is_tool: h.is_tool,
                language: "GDScript".to_string(),
            })
        })
        .collect();
    out.sort();
    out
}

/// The project script this script extends, as its res:// path: named by its path or by its class_name. None for an engine class.
pub fn extended_script(project: &Path, script_res: &str, text: &str) -> Option<String> {
    let extends = head_of(text).extends?;
    let Some(quoted) = extends.strip_prefix('"') else {
        let class = extends.split(['.', ' ']).next()?;
        return gdscript_entries(project).into_iter().find(|e| e.class == class).map(|e| e.path);
    };
    let path = quoted.split('"').next()?;
    if path.contains("://") {
        return Some(path.to_string());
    }
    Some(format!("{}/{path}", script_res.rsplit_once('/')?.0))
}

fn field<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let at = block.find(&format!("\"{key}\": "))? + key.len() + 4;
    let rest = &block[at..];
    let end = rest.find([',', '\n', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim())
}

fn unquote(value: &str) -> String {
    value.trim().trim_start_matches('&').trim_matches('"').to_string()
}

pub fn read(text: &str) -> Vec<Entry> {
    let Some(start) = text.find("list=[") else { return vec![] };
    let body = &text[start + 6..];
    body.split('{')
        .skip(1)
        .filter_map(|block| {
            let block = block.split('}').next().unwrap_or("");
            Some(Entry {
                class: unquote(field(block, "class")?),
                base: unquote(field(block, "base")?),
                path: unquote(field(block, "path")?),
                icon: field(block, "icon").map(unquote).unwrap_or_default(),
                is_abstract: field(block, "is_abstract") == Some("true"),
                is_tool: field(block, "is_tool") == Some("true"),
                language: unquote(field(block, "language")?),
            })
        })
        .collect()
}

pub fn write(entries: &[Entry]) -> String {
    if entries.is_empty() {
        return "list=[]\n".to_string();
    }
    let blocks: Vec<String> = entries
        .iter()
        .map(|e| {
            format!(
                "{{\n\"base\": &\"{}\",\n\"class\": &\"{}\",\n\"icon\": \"{}\",\n\"is_abstract\": {},\n\"is_tool\": {},\n\"language\": &\"{}\",\n\"path\": \"{}\"\n}}",
                e.base, e.class, e.icon, e.is_abstract, e.is_tool, e.language, e.path
            )
        })
        .collect();
    format!("list=[{}]\n", blocks.join(", "))
}

fn cache_file(project: &Path) -> PathBuf {
    project.join(".godot").join("global_script_class_cache.cfg")
}

/// The global classes that a game started now would know, sorted.
pub fn known(project: &Path) -> Vec<Entry> {
    let mut found = read(&std::fs::read_to_string(cache_file(project)).unwrap_or_default());
    found.sort();
    found
}

/// Brings .godot/global_script_class_cache.cfg in line with the project's GDScript class_names, keeping other languages' entries.
/// Godot reads only this file when a game starts, so a class_name added in Kiln is otherwise unknown to the game. True when it changed.
pub fn sync(project: &Path) -> bool {
    let file = cache_file(project);
    if !project.join(".godot").is_dir() {
        return false;
    }
    let old_text = std::fs::read_to_string(&file).unwrap_or_default();
    let old = read(&old_text);
    // The engine takes Ember scripts for GDScript. Their compiler lists their classes, and a deleted script loses its own here.
    let ember = |e: &Entry| e.path.ends_with(".ember") && project.join(e.path.trim_start_matches("res://")).is_file();
    let mut wanted: Vec<Entry> = old.iter().filter(|e| e.language != "GDScript" || ember(e)).cloned().collect();
    wanted.extend(gdscript_entries(project));
    wanted.sort();
    let mut had = old.clone();
    had.sort();
    if had == wanted && !old_text.is_empty() {
        return false;
    }
    crate::util::files::save_file(&file, write(&wanted)).is_ok()
}

#[cfg(test)]
#[path = "../../tests/unit/project/class_cache/tests.rs"]
mod tests;
