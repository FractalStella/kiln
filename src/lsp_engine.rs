use crate::{
    ember::{
        engine_diag::{diagnostics_from_engine, lookup_summary, word_at},
        Diag, Style,
    },
    lint_worker::{engine_binary, project_root, resource_path, LintWorker},
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_ITEMS: usize = 500;
const KIND_NAMES: [&str; 11] = ["class", "function", "signal", "variable", "member", "enum", "constant", "node path", "file path", "text", "keyword"];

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
    items.sort_by(|first, second| (first["location"].as_i64().unwrap_or(1024), first["display"].as_str().unwrap_or("")).cmp(&(second["location"].as_i64().unwrap_or(1024), second["display"].as_str().unwrap_or(""))));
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
        EngineBridge { engine: engine_binary(), workers: HashMap::new(), failed: HashSet::new() }
    }

    #[cfg(test)] pub fn without_engine() -> EngineBridge {
        EngineBridge { engine: None, workers: HashMap::new(), failed: HashSet::new() }
    }

    fn prepare(&self, uri: &str, text: &str, style: Style) -> Option<Prepared> {
        self.engine.as_ref()?;
        if uri.ends_with(".kn") && style != Style::Gd || !(uri.ends_with(".gd") || uri.ends_with(".kn")) {
            return None;
        }
        let path: PathBuf = path_of_uri(uri)?;
        let root: PathBuf = project_root(&path)?;
        let res: String = resource_path(&root, &path.with_extension("gd"));
        let _ = text;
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
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let answer: Value = self.ask(&prepared, "validate", json!([text, prepared.res]))?;
        Some(diagnostics_from_engine(&answer, text, &prepared.res, None))
    }

    pub fn completion(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Value> {
        let prepared: Prepared = self.prepare(uri, text, style)?;
        let answer: Value = self.ask(&prepared, "complete", json!([text, prepared.res, line, column]))?;
        answer["items"].is_array().then(|| json!(completion_items(&answer)))
    }

    pub fn signature(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Option<Value>> {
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
        let (_, answer) = self.lookup(uri, text, style, line, column)?;
        let summary: Option<String> = if answer["ok"] == Value::Bool(true) { lookup_summary(&answer) } else { None };
        Some(summary.map(|text| json!({"contents": {"kind": "markdown", "value": format!("```\n{}\n```", text.replace("\n\u{1}\n", "\n\n"))}})))
    }

    pub fn definition(&mut self, uri: &str, text: &str, style: Style, line: usize, column: usize) -> Option<Option<Value>> {
        let (prepared, answer) = self.lookup(uri, text, style, line, column)?;
        if answer["ok"] != Value::Bool(true) {
            return Some(None);
        }
        let path: &str = answer["path"].as_str().unwrap_or("");
        let location: i64 = answer["location"].as_i64().unwrap_or(-1);
        if path.is_empty() || location < 1 {
            return Some(None);
        }
        let target_uri: String = if path == prepared.res { uri.to_string() } else { uri_of_path(&prepared.root.join(path.trim_start_matches("res://"))) };
        let target_line: i64 = location - 1;
        Some(Some(json!({"uri": target_uri, "range": {"start": {"line": target_line, "character": 0}, "end": {"line": target_line, "character": 0}}})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_and_paths_round_trip_including_spaces() {
        let path: &Path = Path::new("/home/user/My Game/scripts/a b.gd");
        let uri: String = uri_of_path(path);
        assert_eq!(uri, "file:///home/user/My%20Game/scripts/a%20b.gd");
        assert_eq!(path_of_uri(&uri), Some(path.to_path_buf()));
        assert_eq!(path_of_uri("untitled:1"), None);
        assert_eq!(path_of_uri("file:///a%2"), Some(PathBuf::from("/a%2")));
    }

    #[test]
    fn completion_items_are_sorted_by_scope_without_repeats() {
        let result: Value = json!({"items": [
            {"display": "zeta", "insert": "zeta", "kind": 3, "location": 1024},
            {"display": "alpha", "insert": "alpha", "kind": 3, "location": 0},
            {"display": "alpha", "insert": "alpha", "kind": 3, "location": 1024},
            {"display": "run()", "insert": "run(", "kind": 1, "location": 0}
        ]});
        let items: Vec<Value> = completion_items(&result);
        let labels: Vec<&str> = items.iter().map(|item| item["label"].as_str().unwrap()).collect();
        assert_eq!(labels, vec!["alpha", "run()", "zeta"]);
        assert_eq!((items[1]["kind"].as_u64(), items[1]["detail"].as_str(), items[1]["insertText"].as_str()), (Some(3), Some("function"), Some("run(")));
    }

    #[test]
    fn a_call_hint_becomes_signature_help_with_the_active_parameter() {
        let help: Value = signature_help("void add(a: int, \u{FFFF}b: int\u{FFFF}, c: int)").unwrap();
        assert_eq!(help["signatures"][0]["label"], "void add(a: int, b: int, c: int)");
        assert_eq!(help["activeParameter"], 1);
        assert_eq!(signature_help("f(\u{FFFF}x\u{FFFF})").unwrap()["activeParameter"], 0);
        assert!(signature_help("").is_none());
    }

    #[test]
    fn without_an_engine_or_a_project_nothing_is_asked() {
        let mut bridge: EngineBridge = EngineBridge::without_engine();
        assert!(bridge.diagnostics("file:///tmp/a.gd", "extends Node\n", Style::Gd).is_none());
        assert!(bridge.completion("file:///tmp/a.gd", "x", Style::Gd, 0, 0).is_none());
        let with_engine_but_no_project: EngineBridge = EngineBridge { engine: Some(PathBuf::from("/does/not/exist")), workers: HashMap::new(), failed: HashSet::new() };
        assert!(with_engine_but_no_project.prepare("file:///tmp/nowhere/a.gd", "", Style::Gd).is_none());
        assert!(with_engine_but_no_project.prepare("file:///tmp/a.txt", "", Style::Gd).is_none());
    }
}
