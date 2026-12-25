//! Reads what Godot's own script tools answer (completion, call hints) and adds what they leave out: constants of a type, snippets, the reference page of a name.

use super::project::{is_script, res_path, runs_as, style_of};
use super::{Style, cs_bridge, docs, engine_diag, ide as eide};
use crate::lang::lsp_engine;
use crate::ui::code::text::line_col;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

const KIND_NAMES: [&str; 11] =
    ["class", "function", "signal", "variable", "member", "enum", "constant", "node path", "file path", "text", "keyword"];
const MAX_ITEMS: usize = 5000;
const HINT_MARKER: char = '\u{FFFF}';

/// A piece of code the user saved under a word (kiln/snippets.json in the project).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snippet {
    pub word: String,
    pub body: String,
    #[serde(default)]
    pub about: String,
}

pub fn own_names(items: &Value, written: &std::collections::HashMap<String, String>) -> Value {
    let mut out = items.clone();
    for item in out.as_array_mut().into_iter().flatten() {
        let mut own = false;
        for key in ["display", "insert"] {
            if let Some(name) = item[key].as_str() {
                let split = name.find(['(', ')']).unwrap_or(name.len());
                if let Some(w) = written.get(&name[..split]) {
                    item[key] = Value::String(format!("{w}{}", &name[split..]));
                    own = true;
                }
            }
        }
        if own {
            item["own"] = Value::Bool(true);
        }
    }
    out
}

pub fn csharp_names(items: &Value) -> Value {
    let mut out = items.clone();
    for item in out.as_array_mut().into_iter().flatten() {
        if item["own"] != Value::Bool(true) && matches!(item["kind"].as_i64(), Some(1..=4)) {
            for key in ["display", "insert"] {
                if let Some(name) = item[key].as_str() {
                    let split = name.find(['(', ')']).unwrap_or(name.len());
                    let renamed = format!("{}{}", super::names::api_name_in_csharp(&name[..split]), &name[split..]);
                    item[key] = Value::String(renamed);
                }
            }
        }
    }
    out
}

pub fn completion_kind(kind: i64) -> char {
    match kind {
        0 | 5 | 8 | 9 => 't',
        1 => 'f',
        2 => 's',
        4 | 7 => 'p',
        6 => 'c',
        10 => 'k',
        _ => 'v',
    }
}

fn prefix_rank(candidate: &str, prefix: &str) -> Option<u8> {
    if prefix.is_empty() {
        return Some(2);
    }
    if candidate == prefix {
        return Some(0);
    }
    if candidate.starts_with(prefix) {
        return Some(1);
    }
    let candidate: String = candidate.to_lowercase();
    let prefix: String = prefix.to_lowercase();
    if candidate.starts_with(&prefix) {
        return Some(2);
    }
    let mut wanted = prefix.chars().peekable();
    for character in candidate.chars() {
        if wanted.peek() == Some(&character) {
            wanted.next();
        }
    }
    if wanted.peek().is_none() { Some(3) } else { None }
}

pub fn engine_items(items: &Value, prefix: &str) -> Vec<eide::Item2> {
    let mut ranked: Vec<(u8, i64, usize, eide::Item2)> = Vec::new();
    for item in items.as_array().map(|list| list.as_slice()).unwrap_or(&[]) {
        let display: &str = item["display"].as_str().unwrap_or("");
        let insert: &str = item["insert"].as_str().unwrap_or(display);
        let matchable: &str =
            insert.trim_matches(|character: char| character == '(' || character == '"' || character == '\'' || character == '/');
        let Some(rank) = prefix_rank(matchable, prefix) else { continue };
        let kind: i64 = item["kind"].as_i64().unwrap_or(3);
        let detail: String = match item["default"].as_str() {
            Some(value) if !value.is_empty() => format!("{} = {value}", KIND_NAMES.get(kind as usize).copied().unwrap_or("")),
            _ => KIND_NAMES.get(kind as usize).copied().unwrap_or("").to_string(),
        };
        ranked.push((
            rank,
            item["location"].as_i64().unwrap_or(1024),
            if prefix.is_empty() { 0 } else { matchable.chars().count() },
            eide::Item2 { label: display.to_string(), insert: insert.to_string(), detail, kind: completion_kind(kind) },
        ));
    }
    ranked.sort_by(|first, second| (first.0, first.1, first.2, &first.3.label).cmp(&(second.0, second.1, second.2, &second.3.label)));
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    ranked.into_iter().filter(|(_, _, _, item)| seen.insert(item.label.clone())).take(MAX_ITEMS).map(|(_, _, _, item)| item).collect()
}

pub fn type_receiver(text: &str, start: usize) -> Option<String> {
    let before: Vec<char> = text.chars().take(start).collect();
    if before.last() != Some(&'.') {
        return None;
    }
    let end = before.len() - 1;
    let mut from = end;
    while from > 0 && (before[from - 1].is_alphanumeric() || before[from - 1] == '_') {
        from -= 1;
    }
    if from > 0 && before[from - 1] == '.' {
        return None;
    }
    let word: String = before[from..end].iter().collect();
    word.starts_with(|c: char| c.is_uppercase()).then_some(word)
}

pub fn type_members(class: &str, prefix: &str) -> Vec<eide::Item2> {
    let all = docs::blocking();
    let mut out: Vec<eide::Item2> = vec![];
    let Some(doc) = all.class(class).filter(|c| c.origin == docs::Origin::Godot) else { return out };
    for m in &doc.members {
        let (insert, kind) = match m.kind {
            docs::Kind::Constant => (m.name.clone(), 'c'),
            docs::Kind::Method if m.q.contains("static") => (format!("{}(", m.name), 'f'),
            _ => continue,
        };
        if prefix_rank(&m.name, prefix).is_some() {
            out.push(eide::Item2 { label: m.name.clone(), insert, detail: m.signature(), kind });
        }
    }
    out
}

pub fn add_type_members(items: &mut Vec<eide::Item2>, text: &str, start: usize, prefix: &str) {
    let Some(class) = type_receiver(text, start) else { return };
    let missing: Vec<eide::Item2> = type_members(&class, prefix)
        .into_iter()
        .filter(|new| !items.iter().any(|old| old.insert.trim_end_matches(['(', ')']) == new.insert.trim_end_matches('(')))
        .collect();
    items.splice(0..0, missing);
}

const SNIPPETS: [(&str, &str, &str); 9] = [
    ("for", "for i in range(10):\n\tpass", "loop over a range"),
    ("fore", "for item in items:\n\tpass", "loop over a list"),
    ("while", "while true:\n\tpass", "loop while true"),
    ("if", "if true:\n\tpass", "if block"),
    ("ifelse", "if true:\n\tpass\nelse:\n\tpass", "if and else"),
    ("match", "match value:\n\t_:\n\t\tpass", "match block"),
    ("func", "func name() -> void:\n\tpass", "new function"),
    ("signal", "signal changed", "new signal"),
    ("ready", "func _ready() -> void:\n\tpass", "runs once when the node enters the scene"),
];

pub fn snippets_for(text: &str, start: usize, prefix: &str, own: &[Snippet]) -> Vec<eide::Item2> {
    if prefix.chars().count() < 2 {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut line_start = start.min(chars.len());
    while line_start > 0 && chars[line_start - 1] != '\n' {
        line_start -= 1;
    }
    let lead: String = chars[line_start..start.min(chars.len())].iter().collect();
    if !lead.chars().all(|c| c == ' ' || c == '\t') {
        return Vec::new();
    }
    let mine = own.iter().map(|s| (s.word.as_str(), s.body.as_str(), s.about.as_str()));
    mine.chain(SNIPPETS.iter().copied())
        .filter(|(word, _, _)| word.starts_with(prefix))
        .map(|(word, body, about)| eide::Item2 {
            label: format!("{word} (snippet)"),
            insert: body.replace('\n', &format!("\n{lead}")),
            detail: about.to_string(),
            kind: 's',
        })
        .collect()
}

pub fn docs_for(text: &str, idx: usize) -> Option<docs::Target> {
    let all = docs::blocking();
    let chars: Vec<char> = text.chars().collect();
    let word_char = |c: &char| c.is_alphanumeric() || *c == '_';
    let mut a = idx.min(chars.len());
    let mut b = a;
    while a > 0 && word_char(&chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && word_char(&chars[b]) {
        b += 1;
    }
    if a == b {
        return None;
    }
    let word: String = chars[a..b].iter().collect();
    let godot = |name: &str| all.class(name).is_some_and(|c| c.origin == docs::Origin::Godot);
    if godot(&word) {
        return Some(docs::Target::Class(word));
    }
    let snake = super::names::to_snake(&word);
    let names = [word.clone(), snake.clone(), format!("_{}", snake.trim_start_matches('_'))];
    let receiver: Option<String> = (a > 0 && chars[a - 1] == '.').then(|| {
        let mut from = a - 1;
        while from > 0 && word_char(&chars[from - 1]) {
            from -= 1;
        }
        chars[from..a - 1].iter().collect()
    });
    let base: Option<String> = text.lines().find_map(|l| {
        let l = l.trim();
        l.strip_prefix("extends ")
            .or_else(|| l.contains("class ").then(|| l.split_once(':').map(|x| x.1)).flatten())
            .map(|x| x.trim().trim_end_matches(['{', ':']).split([',', ' ']).next().unwrap_or("").to_string())
    });
    for class in receiver.iter().filter(|r| godot(r)).chain(base.iter()).map(String::as_str).chain([
        "Node",
        "Node2D",
        "Node3D",
        "@GlobalScope",
        "@GDScript",
    ]) {
        for name in &names {
            if let Some((owner, member)) = all.member(class, name) {
                return Some(docs::Target::Member(owner.name.clone(), member.name.clone()));
            }
        }
    }
    let mut found: Vec<(&String, &str)> = all
        .classes
        .values()
        .filter(|c| c.origin == docs::Origin::Godot)
        .filter_map(|c| c.members.iter().find(|m| names.contains(&m.name)).map(|m| (&c.name, m.name.as_str())))
        .collect();
    found.sort_by_key(|f| (f.0.len(), f.0.clone()));
    found.first().map(|(class, member)| docs::Target::Member((*class).clone(), member.to_string()))
}

pub fn split_hint(hint: &str) -> (String, String, String) {
    let mut parts = hint.splitn(3, HINT_MARKER);
    let before: String = parts.next().unwrap_or("").to_string();
    let active: String = parts.next().unwrap_or("").to_string();
    let after: String = parts.next().unwrap_or("").replace(HINT_MARKER, "");
    (before, active, after)
}

/// A place in GDScript source, as Godot's script tools want it. `res` is the script's res:// path; lines and columns count from 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub source: String,
    pub res: String,
    pub line: usize,
    pub column: usize,
}

/// The res:// path the engine gets for a script. A script that is not on disk yet borrows a stand-in, so the engine can still place it.
fn engine_res(root: &Path, path: &Path, text: &str) -> Option<String> {
    if !path.exists() && style_of(path, text) == Style::Gd {
        return lsp_engine::shadow_res(root, path, text);
    }
    Some(res_path(root, &runs_as(path)))
}

/// Gives `$Node` the type it has in the scene, which the engine only knows for the scene it has open.
fn with_node_type(root: &Path, path: &Path, mut point: Point, before: &str) -> Point {
    let Some((start, access, node)) = lsp_engine::node_access_before(before) else { return point };
    let Some(kind) = lsp_engine::node_type_in_project(root, &res_path(root, path), &node) else { return point };
    let typed = format!("({access} as {kind})");
    point.column = point.column + typed.chars().count() - access.chars().count();
    point.source.replace_range(start..start + access.len(), &typed);
    point
}

/// The caret in the GDScript the engine reads for this script.
pub fn caret_point(root: &Path, path: &Path, text: &str, cursor: usize) -> Option<Point> {
    if !is_script(path) {
        return None;
    }
    let (line, column) = line_col(text, cursor);
    let res = engine_res(root, path, text)?;
    if style_of(path, text) == Style::Cs {
        let at = cs_bridge::cursor_in_gdscript(text, line, column)?;
        return Some(Point { source: at.source, res, line: at.line, column: at.column });
    }
    let before: String = text.chars().take(cursor).collect();
    Some(with_node_type(root, path, Point { source: text.to_string(), res, line, column }, &before))
}

/// The name at a character and its place in the GDScript the engine reads.
pub fn symbol_point(root: &Path, path: &Path, text: &str, index: usize) -> Option<(Point, String)> {
    let symbol = engine_diag::word_at(text, index);
    if symbol.is_empty() || !is_script(path) {
        return None;
    }
    let (line, column) = line_col(text, index);
    let res = engine_res(root, path, text)?;
    if style_of(path, text) == Style::Cs {
        let (at, named) = cs_bridge::symbol_in_gdscript(text, line, column)?;
        return Some((Point { source: at.source, res, line: at.line, column: at.column.saturating_sub(1) }, named));
    }
    Some((Point { source: text.to_string(), res, line, column }, symbol))
}

/// What the engine's analyzer reads for a script: the source, its res:// path, and for written GDScript the line each line came from.
pub fn lint_source(root: &Path, path: &Path, text: &str) -> Option<(String, String, Option<Vec<u32>>)> {
    if !is_script(path) {
        return None;
    }
    let res = res_path(root, &runs_as(path));
    match style_of(path, text) {
        Style::Cs => super::compile(text, Style::Cs).ok().map(|(made, map)| (made, res, Some(map))),
        _ => Some((text.to_string(), res, None)),
    }
}

/// The problems in an analyzer's answer, without the ones about classes the engine has not read yet. Nothing when it could not answer.
pub fn problems(reply: &Value, text: &str, res: &str, map: Option<&[u32]>, classes: &[String]) -> Option<Vec<super::Diag>> {
    if reply["ok"] != Value::Bool(true) || !reply["diags"].is_array() {
        return None;
    }
    let mut found = engine_diag::diagnostics_from_engine(&reply["diags"], text, res, map);
    let unknown = |m: &str| m.contains("not declared") || m.contains("Could not find") || m.contains("Could not resolve");
    found.retain(|d| !(unknown(&d.msg) && classes.iter().any(|c| d.msg.contains(&format!("\"{c}\"")))));
    Some(found)
}

/// The nodes a `$` or `get_node("` being typed can reach, and where the typed path starts.
pub fn node_paths(root: &Path, path: &Path, text: &str, cursor: usize) -> Option<(usize, Vec<eide::Item2>)> {
    if style_of(path, text) != Style::Gd {
        return None;
    }
    let before: String = text.chars().take(cursor).collect();
    let (typed, quoted) = lsp_engine::node_prefix(&before)?;
    let items: Vec<eide::Item2> = lsp_engine::project_node_paths(root, &res_path(root, path))
        .into_iter()
        .filter(|p| p.starts_with(&typed))
        .map(|p| eide::Item2 { insert: lsp_engine::insertion_for_node(&p, quoted), label: p, detail: "node path".into(), kind: 'p' })
        .collect();
    (!items.is_empty()).then(|| (cursor.saturating_sub(typed.chars().count()), items))
}

/// The list to offer from the engine's answer, for the word between `start` and `cursor`.
pub fn offered(items: &Value, path: &Path, text: &str, (start, cursor): (usize, usize), own: &[Snippet]) -> Vec<eide::Item2> {
    let prefix: String = text.chars().skip(start).take(cursor.saturating_sub(start)).collect();
    let csharp = style_of(path, text) == Style::Cs;
    let mut list = if csharp {
        engine_items(&csharp_names(&own_names(items, &eide::written_names(text))), &prefix)
    } else {
        engine_items(items, &prefix)
    };
    add_type_members(&mut list, text, start, &prefix);
    if !csharp && start.checked_sub(1).and_then(|before| text.chars().nth(before)) != Some('.') {
        list.extend(snippets_for(text, start, &prefix, own));
    }
    list
}

/// The engine's reference page or file for a name it looked up: a class member, or a (res:// path, line from 0).
pub enum Found {
    Page(docs::Target),
    Place(String, usize),
}

pub fn found(result: &Value) -> Option<Found> {
    let text = |key: &str| result[key].as_str().unwrap_or("").to_string();
    let (path, line) = (text("path"), result["location"].as_i64().unwrap_or(-1));
    if !path.is_empty() && line >= 1 {
        return Some(Found::Place(path, line as usize - 1));
    }
    let (class, member) = (text("class_name"), text("class_member"));
    match (class.is_empty(), member.is_empty()) {
        (true, _) => None,
        (false, true) => Some(Found::Page(docs::Target::Class(class))),
        (false, false) => Some(Found::Page(docs::Target::Member(class, member))),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/engine_answers/tests.rs"]
mod tests;
