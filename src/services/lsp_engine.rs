use crate::{
    ember::{
        Diag, Style,
        engine_diag::{diagnostics_from_engine, lookup_summary, word_at},
    },
    lint_worker::{LintWorker, project_root, resource_path},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_ITEMS: usize = 5000;
const KIND_NAMES: [&str; 11] =
    ["class", "function", "signal", "variable", "member", "enum", "constant", "node path", "file path", "text", "keyword"];

pub fn path_of_uri(uri: &str) -> Option<PathBuf> {
    let rest: &str = uri.strip_prefix("file://")?;
    let bytes: &[u8] = rest.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index: usize = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if let Some(value) = rest.get(index + 1..index + 3).and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
                decoded.push(value);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(decoded).ok().map(PathBuf::from)
}

pub fn uri_of_path(path: &Path) -> String {
    let mut text: String = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            text.push(byte as char);
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    text
}

pub fn lsp_kind(kind: i64) -> u32 {
    match kind {
        0 => 7,
        1 => 3,
        2 => 23,
        3 => 6,
        4 => 10,
        5 => 13,
        6 => 21,
        7 | 8 => 17,
        10 => 14,
        _ => 1,
    }
}

pub fn completion_items(result: &Value) -> Vec<Value> {
    let mut items: Vec<&Value> = result["items"].as_array().map(|list| list.iter().collect()).unwrap_or_default();
    items.sort_by(|first, second| {
        (first["location"].as_i64().unwrap_or(1024), first["display"].as_str().unwrap_or(""))
            .cmp(&(second["location"].as_i64().unwrap_or(1024), second["display"].as_str().unwrap_or("")))
    });
    let mut seen: HashSet<String> = HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item["display"].as_str().unwrap_or("").to_string()))
        .take(MAX_ITEMS)
        .map(|item| {
            let kind: i64 = item["kind"].as_i64().unwrap_or(3);
            json!({"label": item["display"], "insertText": item["insert"], "detail": KIND_NAMES.get(kind as usize).copied().unwrap_or(""), "kind": lsp_kind(kind)})
        })
        .collect()
}

fn csharp_item(item: &Value) -> Value {
    let mut out = item.clone();
    if matches!(item["detail"].as_str(), Some("function" | "signal" | "variable" | "member")) {
        for key in ["label", "insertText"] {
            if let Some(name) = item[key].as_str() {
                let split = name.find(['(', ')']).unwrap_or(name.len());
                out[key] = json!(format!("{}{}", crate::ember::names::api_name_in_csharp(&name[..split]), &name[split..]));
            }
        }
    }
    out
}

pub fn signature_help(hint: &str) -> Option<Value> {
    if hint.is_empty() {
        return None;
    }
    let marker: char = '\u{FFFF}';
    let before: &str = hint.split(marker).next().unwrap_or("");
    let open: usize = before.find('(')?;
    let mut depth: i32 = 0;
    let mut active: usize = 0;
    for character in before[open..].chars() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 1 => active += 1,
            _ => {}
        }
    }
    Some(json!({"signatures": [{"label": hint.replace(marker, "")}], "activeSignature": 0, "activeParameter": active}))
}

pub fn shadow_res(root: &Path, path: &Path, text: &str) -> Option<String> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hash);
    let name = format!("unsaved_{:016x}.gd", hash.finish());
    let folder = root.join(".godot").join("kiln_unsaved");
    std::fs::create_dir_all(&folder).ok()?;
    let own = text.lines().filter(|l| !l.trim_start().starts_with("class_name ")).collect::<Vec<_>>().join("\n");
    std::fs::write(folder.join(&name), own).ok()?;
    Some(format!("res://.godot/kiln_unsaved/{name}"))
}

fn attribute(line: &str, name: &str) -> Option<String> {
    let from = line.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &line[from..];
    Some(rest[..rest.find('"')?].to_string())
}

pub fn scene_node_paths(scene: &str, script: &str) -> Vec<String> {
    let mut ids: HashSet<String> = HashSet::new();
    let mut nodes: Vec<(Vec<String>, bool)> = vec![];
    for line in scene.lines() {
        if line.starts_with("[ext_resource") && attribute(line, "path").as_deref() == Some(script) {
            ids.extend(attribute(line, "id"));
        } else if line.starts_with("[node ") {
            let Some(name) = attribute(line, "name") else { continue };
            let path = match attribute(line, "parent").as_deref() {
                None => vec![],
                Some(".") => vec![name],
                Some(parent) => parent.split('/').map(str::to_string).chain([name]).collect(),
            };
            nodes.push((path, false));
        } else if let Some(id) = line.strip_prefix("script = ExtResource(\"").and_then(|r| r.split('"').next())
            && ids.contains(id)
            && let Some(last) = nodes.last_mut()
        {
            last.1 = true;
        }
    }
    let mut out = vec![];
    for (owner, _) in nodes.iter().filter(|n| n.1) {
        for (other, _) in &nodes {
            if other == owner {
                continue;
            }
            let shared = owner.iter().zip(other).take_while(|(a, b)| a == b).count();
            let mut steps: Vec<String> = vec!["..".to_string(); owner.len() - shared];
            steps.extend(other[shared..].iter().cloned());
            let text = steps.join("/");
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

pub fn scene_node_types(scene: &str, script: &str) -> Vec<(String, String)> {
    let mut ids: HashSet<String> = HashSet::new();
    let mut nodes: Vec<(Vec<String>, String, bool)> = vec![];
    for line in scene.lines() {
        if line.starts_with("[ext_resource") && attribute(line, "path").as_deref() == Some(script) {
            ids.extend(attribute(line, "id"));
        } else if line.starts_with("[node ") {
            let Some(name) = attribute(line, "name") else { continue };
            let path = match attribute(line, "parent").as_deref() {
                None => vec![],
                Some(".") => vec![name],
                Some(parent) => parent.split('/').map(str::to_string).chain([name]).collect(),
            };
            nodes.push((path, attribute(line, "type").unwrap_or_default(), false));
        } else if let Some(id) = line.strip_prefix("script = ExtResource(\"").and_then(|r| r.split('"').next())
            && ids.contains(id)
            && let Some(last) = nodes.last_mut()
        {
            last.2 = true;
        }
    }
    let mut out = vec![];
    for (owner, _, _) in nodes.iter().filter(|n| n.2) {
        for (other, kind, _) in &nodes {
            if other == owner || kind.is_empty() || !other.starts_with(owner) {
                continue;
            }
            out.push((other[owner.len()..].join("/"), kind.clone()));
        }
    }
    out
}

pub fn node_type_in_project(root: &Path, res: &str, wanted: &str) -> Option<String> {
    let mut folders = vec![root.to_path_buf()];
    let mut looked = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "tscn") && looked < 2000 {
                looked += 1;
                let Ok(scene) = std::fs::read_to_string(&path) else { continue };
                if scene.contains(res) {
                    if let Some((_, kind)) = scene_node_types(&scene, res).into_iter().find(|(path, _)| path == wanted) {
                        return Some(kind);
                    }
                }
            }
        }
    }
    None
}

pub fn node_access_before(before: &str) -> Option<(usize, String, String)> {
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = &before[line_start..];
    let body = line.strip_suffix('.')?;
    let tail_of = |text: &str| -> usize {
        text.char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric() || matches!(c, '_' | '/' | '$'))
            .last()
            .map_or(text.len(), |(i, _)| i)
    };
    let (start, path) = if let Some(inner) = body.strip_suffix("\")").and_then(|b| b.rsplit_once("get_node(\"")) {
        (body.len() - inner.1.len() - "get_node(\"".len() - 2, inner.1.to_string())
    } else if let Some(quoted) = body.strip_suffix('"').and_then(|b| b.rsplit_once("$\"")) {
        (quoted.0.len(), quoted.1.to_string())
    } else {
        let start = tail_of(body);
        let word = &body[start..];
        (start, word.strip_prefix('$')?.to_string())
    };
    if path.is_empty() || path.contains("..") {
        return None;
    }
    Some((line_start + start, body[start..].to_string(), path))
}

pub fn node_prefix(before: &str) -> Option<(String, bool)> {
    let line = before.rsplit('\n').next().unwrap_or("");
    let tail = |from: usize| &line[from..];
    for opener in ["get_node(\"", "get_node_or_null(\"", "has_node(\"", "$\""] {
        if let Some(at) = line.rfind(opener) {
            let typed = tail(at + opener.len());
            if !typed.contains('"') {
                return Some((typed.to_string(), true));
            }
        }
    }
    let at = line.rfind('$')?;
    let typed = tail(at + 1);
    typed.chars().all(|c| c.is_alphanumeric() || "_/.".contains(c)).then(|| (typed.to_string(), false))
}

pub fn project_node_paths(root: &Path, res: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut folders = vec![root.to_path_buf()];
    let mut looked = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "tscn") && looked < 2000 {
                looked += 1;
                let Ok(scene) = std::fs::read_to_string(&path) else { continue };
                if scene.contains(res) {
                    for found in scene_node_paths(&scene, res) {
                        if !out.contains(&found) {
                            out.push(found);
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn insertion_for_node(path: &str, quoted: bool) -> String {
    let plain = path.split('/').all(|part| part == ".." || part.chars().all(|c| c.is_alphanumeric() || c == '_'));
    if quoted || (plain && !path.starts_with("..")) { path.to_string() } else { format!("\"{path}\"") }
}

pub fn loose_project(base: &Path) -> Option<PathBuf> {
    let root = base.join("kiln-loose-scripts");
    std::fs::create_dir_all(&root).ok()?;
    let settings = root.join(crate::project::godot::GAME_FILE);
    if !settings.is_file() {
        std::fs::write(settings, "config_version=5\n\n[application]\n\nconfig/name=\"Loose scripts\"\n").ok()?;
    }
    Some(root)
}

pub struct EngineBridge {
    engine: Option<PathBuf>,
    workers: HashMap<PathBuf, LintWorker>,
    failed: HashSet<PathBuf>,
}

struct Prepared {
    root: PathBuf,
    res: String,
}

impl EngineBridge {
    pub fn new() -> EngineBridge {
        EngineBridge { engine: crate::platform::engine::binary(), workers: HashMap::new(), failed: HashSet::new() }
    }

    #[cfg(test)]
    pub fn without_engine() -> EngineBridge {
        EngineBridge { engine: None, workers: HashMap::new(), failed: HashSet::new() }
    }

    fn prepare(&self, uri: &str, text: &str, style: Style) -> Option<Prepared> {
        self.engine.as_ref()?;
        if style != Style::Gd || !(uri.ends_with(".gd") || uri.ends_with(".kn")) {
            return None;
        }
        let path: PathBuf = path_of_uri(uri)?;
        let (root, inside): (PathBuf, bool) = match project_root(&path) {
            Some(root) => (root, true),
            None => (loose_project(&crate::shell::data_dir(cfg!(test)).unwrap_or_else(std::env::temp_dir))?, false),
        };
        let res: String =
            if inside && path.exists() { resource_path(&root, &path.with_extension("gd")) } else { shadow_res(&root, &path, text)? };
        Some(Prepared { root, res })
    }

    fn worker(&mut self, root: &Path) -> Option<&mut LintWorker> {
        let engine: PathBuf = self.engine.clone()?;
        if self.failed.contains(root) {
            return None;
        }
        if self.workers.get_mut(root).is_some_and(|worker| !worker.is_alive()) {
            self.workers.remove(root);
        }
        if !self.workers.contains_key(root) {
            if !root.join(".godot").join("global_script_class_cache.cfg").is_file() {
                #[cfg(feature = "m-engine")]
                let _ = crate::modules::forge::tabs::forge::host::import_project(&engine, root, false);
            }
            match LintWorker::start(&engine, root) {
                Ok(worker) => {
                    self.workers.insert(root.to_path_buf(), worker);
                }
                Err(_) => {
                    self.failed.insert(root.to_path_buf());
                    return None;
                }
            }
        }
        self.workers.get_mut(root)
    }

    fn ask(&mut self, prepared: &Prepared, method: &str, args: Value) -> Option<Value> {
        let worker: &mut LintWorker = self.worker(&prepared.root)?;
        worker.call(method, args, TIMEOUT).ok().filter(|value| !value.is_null())
    }

    pub fn diagnostics(&mut self, uri: &str, text: &str, style: Style) -> Option<Vec<Diag>> {
        if style == Style::Cs {
            let (made, map) = crate::ember::compile(text, Style::Cs).ok()?;
            let prepared: Prepared = self.prepare(uri, &made, Style::Gd)?;
            let answer: Value = self.ask(&prepared, "validate", json!([made, prepared.res]))?;
            return Some(diagnostics_from_engine(&answer, text, &prepared.res, Some(&map)));
        }
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let answer: Value = self.ask(&prepared, "validate", json!([text, prepared.res]))?;
        Some(diagnostics_from_engine(&answer, text, &prepared.res, None))
    }

    pub fn completion(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Value> {
        if style == Style::Cs {
            let point = crate::ember::cs_bridge::cursor_in_gdscript(text, line, column)?;
            let found = self.completion(uri, &point.source, Style::Gd, point.line, point.column)?;
            let renamed: Vec<Value> = found.as_array()?.iter().map(csharp_item).collect();
            return Some(json!(renamed));
        }
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let before: String = {
            let current = text.split('\n').nth(line).unwrap_or("");
            current.chars().take(column).collect()
        };
        if style == Style::Gd
            && let Some((typed, quoted)) = node_prefix(&before)
        {
            let nodes: Vec<Value> = project_node_paths(&prepared.root, &prepared.res)
                .into_iter()
                .filter(|p| p.starts_with(&typed))
                .map(|p| json!({"label": p, "insertText": insertion_for_node(&p, quoted), "detail": "node path", "kind": lsp_kind(7)}))
                .collect();
            if !nodes.is_empty() {
                return Some(json!(nodes));
            }
        }
        let answer: Value = self.ask(&prepared, "complete", json!([text, prepared.res, line, column]))?;
        answer["items"].is_array().then(|| json!(completion_items(&answer)))
    }

    pub fn signature(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Option<Value>> {
        if style == Style::Cs {
            let point = crate::ember::cs_bridge::cursor_in_gdscript(text, line, column)?;
            return self.signature(uri, &point.source, Style::Gd, point.line, point.column);
        }
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let answer: Value = self.ask(&prepared, "hint", json!([text, prepared.res, line, column]))?;
        Some(signature_help(answer.as_str().unwrap_or("")))
    }

    fn lookup(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<(Prepared, Value)> {
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let index: usize = text.split('\n').take(line).map(|text_line| text_line.chars().count() + 1).sum::<usize>() + column;
        let symbol: String = word_at(text, index);
        if symbol.is_empty() {
            return None;
        }
        let answer: Value = self.ask(&prepared, "lookup", json!([text, prepared.res, line, column, symbol]))?;
        Some((prepared, answer))
    }

    pub fn hover(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Option<Value>> {
        if style == Style::Cs {
            let (point, _) = crate::ember::cs_bridge::symbol_in_gdscript(text, line, column)?;
            return self.hover(uri, &point.source, Style::Gd, point.line, point.column.saturating_sub(1));
        }
        let (_, answer) = self.lookup(uri, text, style, line, column)?;
        let summary: Option<String> = if answer["ok"] == Value::Bool(true) { lookup_summary(&answer) } else { None };
        Some(
            summary
                .map(|text| json!({"contents": {"kind": "markdown", "value": format!("```\n{}\n```", text.replace("\n\u{1}\n", "\n\n"))}})),
        )
    }

    pub fn definition(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Option<Value>> {
        if style == Style::Cs {
            let (point, _) = crate::ember::cs_bridge::symbol_in_gdscript(text, line, column)?;
            let found = self.definition(uri, &point.source, Style::Gd, point.line, point.column.saturating_sub(1))?;
            return Some(found.map(|mut at| {
                if at["uri"] == uri
                    && let Some(own) =
                        at["range"]["start"]["line"].as_u64().and_then(|l| crate::ember::cs_bridge::source_line_of(text, l as usize))
                {
                    at["range"] = json!({"start": {"line": own, "character": 0}, "end": {"line": own, "character": 0}});
                }
                at
            }));
        }
        let (prepared, answer) = self.lookup(uri, text, style, line, column)?;
        if answer["ok"] != Value::Bool(true) {
            return Some(None);
        }
        let path: &str = answer["path"].as_str().unwrap_or("");
        let location: i64 = answer["location"].as_i64().unwrap_or(-1);
        if path.is_empty() || location < 1 {
            return Some(None);
        }
        let target_uri: String =
            if path == prepared.res { uri.to_string() } else { uri_of_path(&prepared.root.join(path.trim_start_matches("res://"))) };
        let target_line: i64 = location - 1;
        Some(Some(
            json!({"uri": target_uri, "range": {"start": {"line": target_line, "character": 0}, "end": {"line": target_line, "character": 0}}}),
        ))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/services/lsp_engine/tests.rs"]
mod tests;

/// One place a script is used: the scene file, the node holding the script, every node of that scene,
/// the nodes that are instanced scenes (their insides are unknown here) and the unique (%) names.
#[derive(Clone, Debug)]
pub struct ScriptUse {
    pub scene: String,
    pub owner: Vec<String>,
    pub nodes: Vec<Vec<String>>,
    pub instanced: Vec<Vec<String>>,
    pub unique: Vec<String>,
    pub calls: Vec<(String, String, String)>,
}

pub fn script_uses_in_scene(scene_res: &str, scene: &str, script: &str) -> Vec<ScriptUse> {
    let mut ids: HashSet<String> = HashSet::new();
    let mut nodes: Vec<Vec<String>> = vec![];
    let mut instanced: Vec<Vec<String>> = vec![];
    let mut unique: Vec<String> = vec![];
    let mut owners: Vec<Vec<String>> = vec![];
    let mut connections: Vec<(String, String, String, String)> = vec![];
    let mut in_string = false;
    for line in scene.lines() {
        let was_in_string = in_string;
        let mut escaped = false;
        for c in line.chars() {
            if escaped {
                escaped = false;
            } else if c == '\\' && in_string {
                escaped = true;
            } else if c == '"' {
                in_string = !in_string;
            }
        }
        if was_in_string {
            continue;
        }
        if line.starts_with("[connection ") {
            if let (Some(signal), Some(from), Some(to), Some(method)) =
                (attribute(line, "signal"), attribute(line, "from"), attribute(line, "to"), attribute(line, "method"))
            {
                connections.push((signal, from, to, method));
            }
        } else if line.starts_with("[ext_resource") && attribute(line, "path").as_deref() == Some(script) {
            ids.extend(attribute(line, "id"));
        } else if line.starts_with("[node ") {
            let Some(name) = attribute(line, "name") else { continue };
            let path: Vec<String> = match attribute(line, "parent").as_deref() {
                None => vec![],
                Some(".") => vec![name],
                Some(parent) => parent.split('/').map(str::to_string).chain([name]).collect(),
            };
            if line.contains(" instance=") || line.contains(" instance_placeholder=") {
                instanced.push(path.clone());
            }
            nodes.push(path);
        } else if line.trim() == "unique_name_in_owner = true" {
            if let Some(last) = nodes.last() {
                unique.extend(last.last().cloned());
            }
        } else if let Some(id) = line.strip_prefix("script = ExtResource(\"").and_then(|r| r.split('"').next())
            && ids.contains(id)
            && let Some(last) = nodes.last()
        {
            owners.push(last.clone());
        }
    }
    owners
        .into_iter()
        .map(|owner| {
            let me = if owner.is_empty() { ".".to_string() } else { owner.join("/") };
            let calls = connections.iter().filter(|c| c.2 == me).map(|c| (c.0.clone(), c.1.clone(), c.3.clone())).collect();
            ScriptUse {
                scene: scene_res.to_string(),
                owner,
                nodes: nodes.clone(),
                instanced: instanced.clone(),
                unique: unique.clone(),
                calls,
            }
        })
        .collect()
}

fn script_uses(root: &Path, res: &str) -> Vec<ScriptUse> {
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, String), (Instant, Vec<ScriptUse>)>>> = OnceLock::new();
    let key = (root.to_path_buf(), res.to_string());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock()
        && let Some((at, uses)) = map.get(&key)
        && at.elapsed() < Duration::from_secs(3)
    {
        return uses.clone();
    }
    let mut out: Vec<ScriptUse> = vec![];
    let mut folders = vec![root.to_path_buf()];
    let mut looked = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "tscn") && looked < 2000 {
                looked += 1;
                let Ok(scene) = std::fs::read_to_string(&path) else { continue };
                if scene.contains(res) {
                    let scene_res = format!("res://{}", path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/"));
                    out.extend(script_uses_in_scene(&scene_res, &scene, res));
                }
            }
        }
    }
    if let Ok(mut map) = cache.lock() {
        map.insert(key, (Instant::now(), out.clone()));
    }
    out
}

/// Node paths written in a script: `$A/B`, `$"A B"`, `$%Name`, `get_node("A/B")`, with their line and columns.
pub fn node_paths_in_script(text: &str) -> Vec<(u32, u32, u32, String)> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut quote: Option<char> = None;
        while i < chars.len() {
            let c = chars[i];
            if let Some(q) = quote {
                if c == '\\' {
                    i += 2;
                    continue;
                }
                if c == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            if c == '#' {
                break;
            }
            if c == '"' || c == '\'' {
                let starts_get_node = {
                    let before: String = chars[..i].iter().collect();
                    let trimmed = before.trim_end();
                    trimmed.ends_with("get_node(") && !trimmed.ends_with("_get_node(")
                };
                if starts_get_node {
                    let end = chars[i + 1..].iter().position(|x| *x == c).map(|p| i + 1 + p);
                    if let Some(end) = end {
                        let inner: String = chars[i + 1..end].iter().collect();
                        out.push((line_no as u32, (i + 1) as u32, end as u32, inner));
                        i = end + 1;
                        continue;
                    }
                }
                quote = Some(c);
                i += 1;
                continue;
            }
            if c == '$' {
                let start = i + 1;
                if chars.get(start) == Some(&'"') || chars.get(start) == Some(&'\'') {
                    let q = chars[start];
                    if let Some(p) = chars[start + 1..].iter().position(|x| *x == q) {
                        let inner: String = chars[start + 1..start + 1 + p].iter().collect();
                        out.push((line_no as u32, (start + 1) as u32, (start + 1 + p) as u32, inner));
                        i = start + 2 + p;
                        continue;
                    }
                } else {
                    let mut j = start;
                    if chars.get(j) == Some(&'%') {
                        j += 1;
                    }
                    loop {
                        if chars.get(j) == Some(&'.') && chars.get(j + 1) == Some(&'.') {
                            j += 2;
                        } else {
                            let seg = j;
                            while chars.get(j).is_some_and(|x| x.is_alphanumeric() || *x == '_') {
                                j += 1;
                            }
                            if j == seg {
                                break;
                            }
                        }
                        if chars.get(j) == Some(&'/') && chars.get(j + 1).is_some_and(|x| x.is_alphanumeric() || *x == '_' || *x == '.') {
                            j += 1;
                        } else {
                            break;
                        }
                    }
                    if j > start {
                        let inner: String = chars[start..j].iter().collect();
                        out.push((line_no as u32, start as u32, j as u32, inner));
                    }
                    i = j.max(i + 1);
                    continue;
                }
            }
            i += 1;
        }
    }
    out
}

/// None: cannot tell (absolute, through an instanced scene). Some(true): the node is there.
fn resolves(using: &ScriptUse, path: &str) -> Option<bool> {
    if path.is_empty() || path.starts_with('/') || path.contains(':') {
        return None;
    }
    let mut at: Vec<String> = using.owner.clone();
    let mut parts = path.split('/').peekable();
    if let Some(first) = parts.peek()
        && let Some(name) = first.strip_prefix('%')
    {
        if !using.unique.iter().any(|u| u == name) {
            return Some(false);
        }
        let found = using.nodes.iter().find(|n| n.last().is_some_and(|l| l == name))?;
        at = found.clone();
        parts.next();
    }
    for part in parts {
        if using.instanced.iter().any(|inst| at.starts_with(inst)) {
            return None;
        }
        match part {
            "" | "." => {}
            ".." => {
                at.pop()?;
            }
            name => at.push(name.to_string()),
        }
        if !using.nodes.contains(&at) {
            return if using.instanced.iter().any(|inst| at.starts_with(inst) && at != *inst) { None } else { Some(false) };
        }
    }
    Some(true)
}

/// Warnings for node paths in a script that point at nothing in any scene using the script.
pub fn missing_node_diags(root: &Path, script_res: &str, text: &str) -> Vec<Diag> {
    let uses = script_uses(root, script_res);
    if uses.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for (line, col, end, path) in node_paths_in_script(text) {
        let answers: Vec<Option<bool>> = uses.iter().map(|u| resolves(u, &path)).collect();
        if answers.iter().all(|a| *a == Some(false)) {
            let first = &uses[0];
            let holder = first.owner.last().cloned().unwrap_or_else(|| "the root".to_string());
            out.push(Diag {
                line,
                col,
                end,
                msg: format!(
                    "No node \"{path}\" from {holder} in {}. Unless the game adds it while running, this line stops the game",
                    first.scene.trim_start_matches("res://")
                ),
                warn: true,
                code: None,
            });
        }
    }
    out
}

/// Warnings for scene connections into this script whose `_on_…` method the script no longer has.
pub fn missing_connection_diags(root: &Path, script_res: &str, text: &str) -> Vec<Diag> {
    let mut out: Vec<Diag> = vec![];
    for using in script_uses(root, script_res) {
        for (signal, from, method) in &using.calls {
            if !method.starts_with("_on_") || text.contains(method.as_str()) {
                continue;
            }
            if out.iter().any(|d| d.msg.contains(&format!("\"{method}\""))) {
                continue;
            }
            let source = if from == "." { "the root".to_string() } else { from.clone() };
            out.push(Diag {
                line: 0,
                col: 0,
                end: 1,
                msg: format!("{} connects {source}'s {signal} to \"{method}\", which this script does not have. Add it, or the game errors when {signal} fires", using.scene.trim_start_matches("res://")),
                warn: true,
                code: None,
            });
        }
    }
    out
}

/// Warnings for `preload("res://x.tscn")` when x.tscn uses this very script: the two would load each other forever.
pub fn cyclic_preload_diags(root: &Path, script_res: &str, text: &str) -> Vec<Diag> {
    let scenes: Vec<String> = script_uses(root, script_res).into_iter().map(|u| u.scene).collect();
    if scenes.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(at) = line[from..].find("preload(\"") {
            let start = from + at + "preload(\"".len();
            let Some(len) = line[start..].find('"') else { break };
            let path = &line[start..start + len];
            from = start + len;
            if line[..start].contains('#') {
                break;
            }
            if scenes.iter().any(|s| s == path) {
                let col = line[..start].chars().count() as u32;
                out.push(Diag {
                    line: line_no as u32,
                    col,
                    end: col + path.chars().count() as u32,
                    msg: format!("{} uses this script, so preloading it here makes a loading loop. Use load() inside a function, or get_tree().reload_current_scene()", path.trim_start_matches("res://")),
                    warn: true,
                    code: None,
                });
            }
        }
    }
    out
}
