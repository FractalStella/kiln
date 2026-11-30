use super::engine_lint::EngineLintMode;
use super::ide_ui::{hash_of, line_col};
use super::*;
use crate::ember::{docs, engine_diag::{lookup_summary, word_at}, ide as eide, Style};

const KIND_NAMES: [&str; 11] = ["class", "function", "signal", "variable", "member", "enum", "constant", "node path", "file path", "text", "keyword"];
const MAX_ITEMS: usize = 300;
const HINT_MARKER: char = '\u{FFFF}';

#[derive(Clone, Debug)]
pub(super) struct CompleteTarget {
    pub path: PathBuf,
    pub hash: u64,
    pub cursor: usize,
    pub start: usize,
    pub manual: bool,
    pub dot: bool,
}

#[derive(Clone, Debug)]
pub(super) struct HintTarget {
    pub path: PathBuf,
    pub hash: u64,
    pub cursor: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LookupPurpose {
    Definition,
    Hover,
}

#[derive(Clone, Debug)]
pub(super) struct LookupTarget {
    pub path: PathBuf,
    pub own_res: String,
    pub hash: u64,
    pub idx: usize,
    pub purpose: LookupPurpose,
}

#[derive(Default)]
pub(super) struct CompleteState {
    pub complete_missing: bool,
    pub hint_missing: bool,
    pub lookup_missing: bool,
    pub hint: Option<(PathBuf, String)>,
    pub hint_key: Option<(PathBuf, u64, usize)>,
    pub hover_info: Option<(PathBuf, u64, usize, String)>,
    pub hover_key: Option<(PathBuf, u64, usize)>,
}

pub(super) fn completion_kind(kind: i64) -> char {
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
        return Some(0);
    }
    let candidate: String = candidate.to_lowercase();
    let prefix: String = prefix.to_lowercase();
    if candidate.starts_with(&prefix) {
        return Some(0);
    }
    let mut wanted = prefix.chars().peekable();
    for character in candidate.chars() {
        if wanted.peek() == Some(&character) {
            wanted.next();
        }
    }
    if wanted.peek().is_none() { Some(1) } else { None }
}

pub(super) fn engine_items(items: &Value, prefix: &str) -> Vec<eide::Item2> {
    let mut ranked: Vec<(u8, i64, eide::Item2)> = Vec::new();
    for item in items.as_array().map(|list| list.as_slice()).unwrap_or(&[]) {
        let display: &str = item["display"].as_str().unwrap_or("");
        let insert: &str = item["insert"].as_str().unwrap_or(display);
        let matchable: &str = insert.trim_matches(|character: char| character == '(' || character == '"' || character == '\'' || character == '/');
        let Some(rank) = prefix_rank(matchable, prefix) else { continue };
        let kind: i64 = item["kind"].as_i64().unwrap_or(3);
        let detail: String = match item["default"].as_str() {
            Some(value) if !value.is_empty() => format!("{} = {value}", KIND_NAMES.get(kind as usize).copied().unwrap_or("")),
            _ => KIND_NAMES.get(kind as usize).copied().unwrap_or("").to_string(),
        };
        ranked.push((rank, item["location"].as_i64().unwrap_or(1024), eide::Item2 { label: display.to_string(), insert: insert.to_string(), detail, kind: completion_kind(kind) }));
    }
    ranked.sort_by(|first, second| (first.0, first.1, &first.2.label).cmp(&(second.0, second.1, &second.2.label)));
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    ranked.into_iter().filter(|(_, _, item)| seen.insert(item.label.clone())).take(MAX_ITEMS).map(|(_, _, item)| item).collect()
}

pub(super) fn type_receiver(text: &str, start: usize) -> Option<String> {
    let before: Vec<char> = text.chars().take(start).collect();
    if before.last() != Some(&'.') { return None; }
    let end = before.len() - 1; let mut from = end;
    while from > 0 && (before[from - 1].is_alphanumeric() || before[from - 1] == '_') { from -= 1; }
    if from > 0 && before[from - 1] == '.' { return None; }
    let word: String = before[from..end].iter().collect();
    word.starts_with(|c: char| c.is_uppercase()).then_some(word)
}

pub(super) fn type_members(class: &str, prefix: &str) -> Vec<eide::Item2> {
    let all = docs::blocking(); let mut out: Vec<eide::Item2> = vec![];
    let Some(doc) = all.class(class).filter(|c| c.origin == docs::Origin::Godot) else { return out };
    for m in &doc.members {
        let (insert, kind) = match m.kind { docs::Kind::Constant => (m.name.clone(), 'c'), docs::Kind::Method if m.q.contains("static") => (format!("{}(", m.name), 'f'), _ => continue };
        if prefix_rank(&m.name, prefix).is_some() { out.push(eide::Item2 { label: m.name.clone(), insert, detail: m.signature(), kind }); }
    }
    out
}

pub(super) fn add_type_members(items: &mut Vec<eide::Item2>, text: &str, start: usize, prefix: &str) {
    let Some(class) = type_receiver(text, start) else { return };
    let missing: Vec<eide::Item2> = type_members(&class, prefix).into_iter().filter(|new| !items.iter().any(|old| old.insert.trim_end_matches(['(', ')']) == new.insert.trim_end_matches('('))).collect();
    items.splice(0..0, missing);
}

pub(super) fn docs_for(text: &str, idx: usize) -> Option<docs::Target> {
    let all = docs::blocking();
    let chars: Vec<char> = text.chars().collect(); let word_char = |c: &char| c.is_alphanumeric() || *c == '_';
    let mut a = idx.min(chars.len()); let mut b = a; while a > 0 && word_char(&chars[a - 1]) { a -= 1; } while b < chars.len() && word_char(&chars[b]) { b += 1; }
    if a == b { return None; }
    let word: String = chars[a..b].iter().collect();
    let godot = |name: &str| all.class(name).is_some_and(|c| c.origin == docs::Origin::Godot);
    if godot(&word) { return Some(docs::Target::Class(word)); }
    let snake = crate::ember::names::to_snake(&word);
    let names = [word.clone(), snake.clone(), format!("_{}", snake.trim_start_matches('_'))];
    let receiver: Option<String> = (a > 0 && chars[a - 1] == '.').then(|| { let mut from = a - 1; while from > 0 && word_char(&chars[from - 1]) { from -= 1; } chars[from..a - 1].iter().collect() });
    let base: Option<String> = text.lines().find_map(|l| { let l = l.trim(); l.strip_prefix("extends ").or_else(|| l.contains("class ").then(|| l.split_once(':').map(|x| x.1)).flatten()).map(|x| x.trim().trim_end_matches(['{', ':']).split([',', ' ']).next().unwrap_or("").to_string()) });
    for class in receiver.iter().filter(|r| godot(r)).chain(base.iter()).map(String::as_str).chain(["Node", "Node2D", "Node3D", "@GlobalScope", "@GDScript"]) {
        for name in &names { if let Some((owner, member)) = all.member(class, name) { return Some(docs::Target::Member(owner.name.clone(), member.name.clone())); } }
    }
    let mut found: Vec<(&String, &str)> = all.classes.values().filter(|c| c.origin == docs::Origin::Godot).filter_map(|c| c.members.iter().find(|m| names.contains(&m.name)).map(|m| (&c.name, m.name.as_str()))).collect();
    found.sort_by_key(|f| (f.0.len(), f.0.clone()));
    found.first().map(|(class, member)| docs::Target::Member((*class).clone(), member.to_string()))
}

pub(super) fn split_hint(hint: &str) -> (String, String, String) {
    let mut parts = hint.splitn(3, HINT_MARKER);
    let before: String = parts.next().unwrap_or("").to_string();
    let active: String = parts.next().unwrap_or("").to_string();
    let after: String = parts.next().unwrap_or("").replace(HINT_MARKER, "");
    (before, active, after)
}

pub(super) fn draw_hint(ui: &mut egui::Ui, hint: &str) {
    let (before, active, after) = split_hint(hint);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(egui::RichText::new(before).monospace().size(12.0).color(theme::BONE2));
        ui.label(egui::RichText::new(active).monospace().size(12.0).strong().color(theme::EMBER_HI));
        ui.label(egui::RichText::new(after).monospace().size(12.0).color(theme::BONE2));
    });
}

impl Engine {
    fn engine_source(&self, path: &Path, kind: FKind, text: &str) -> Option<String> {
        match kind {
            FKind::Gd => Some(self.res_of(path)),
            FKind::Kn if ember::detect(text) == Style::Gd => Some(self.res_of(&path.with_extension("gd"))),
            _ => None,
        }
    }

    fn engine_ide_ready(&self) -> bool {
        self.engine_lint_ready() && self.xf.x.lint.mode == EngineLintMode::Works
    }

    pub(super) fn request_engine_completion(&mut self, path: &Path, kind: FKind, text: &str, cursor: usize, manual: bool) -> bool {
        if !self.engine_ide_ready() || self.xf.x.complete.complete_missing {
            return false;
        }
        let Some(res) = self.engine_source(path, kind, text) else { return false };
        let (line, column) = line_col(text, cursor);
        let characters: Vec<char> = text.chars().collect();
        let mut start: usize = cursor.min(characters.len());
        while start > 0 && (characters[start - 1].is_alphanumeric() || characters[start - 1] == '_') {
            start -= 1;
        }
        let dot: bool = start > 0 && characters[start - 1] == '.';
        let target: CompleteTarget = CompleteTarget { path: path.to_path_buf(), hash: hash_of(text), cursor, start, manual, dot };
        self.call("complete", json!([text, res, line, column]), Rk::Complete(target));
        true
    }

    pub(super) fn apply_engine_completion(&mut self, target: CompleteTarget, reply: &Value) {
        let usable: bool = reply["ok"] == Value::Bool(true) && reply["result"]["items"].is_array();
        if !usable {
            self.xf.x.complete.complete_missing = true;
            self.rust_completion(&target);
            return;
        }
        let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) else { return };
        if hash_of(&file.text) != target.hash || file.cursor != target.cursor {
            return;
        }
        let prefix: String = file.text.chars().skip(target.start).take(target.cursor.saturating_sub(target.start)).collect();
        let mut items: Vec<eide::Item2> = engine_items(&reply["result"]["items"], &prefix);
        add_type_members(&mut items, &file.text, target.start, &prefix);
        if items.is_empty() { self.rust_completion(&target); return; }
        let exact: bool = items.len() == 1 && items[0].insert.trim_end_matches('(') == prefix;
        file.comp = if !items.is_empty() && (target.manual || target.dot || !prefix.is_empty()) && !(exact && !target.manual) { Some(Comp { items, sel: 0, start: target.start, at: target.cursor }) } else { None };
    }

    fn rust_completion(&mut self, target: &CompleteTarget) {
        let Some((text, style, cursor)) = self.open_files.iter().find(|file| file.path == target.path).map(|file| (file.text.clone(), Self::style_of(file), file.cursor)) else { return };
        if hash_of(&text) != target.hash || cursor != target.cursor {
            return;
        }
        let (line, column) = line_col(&text, cursor);
        let (start, mut items) = eide::complete(&text, style, line, column, &self.db, &self.project_classes);
        let start_index: usize = line_start_index(&text, line) + start;
        if style == Style::Gd { let prefix: String = text.chars().skip(start_index).take(cursor.saturating_sub(start_index)).collect(); add_type_members(&mut items, &text, start_index, &prefix); }
        if let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) {
            file.comp = if !items.is_empty() && (target.manual || target.dot || column > start) { Some(Comp { items, sel: 0, start: start_index, at: cursor }) } else { None };
        }
    }

    pub(super) fn request_engine_hint(&mut self, path: &Path, kind: FKind, text: &str, cursor: usize) -> bool {
        if !self.engine_ide_ready() || self.xf.x.complete.hint_missing {
            return false;
        }
        let key: (PathBuf, u64, usize) = (path.to_path_buf(), hash_of(text), cursor);
        if self.xf.x.complete.hint_key.as_ref() == Some(&key) {
            return true;
        }
        let Some(res) = self.engine_source(path, kind, text) else { return false };
        let (line, column) = line_col(text, cursor);
        self.xf.x.complete.hint_key = Some(key);
        self.call("hint", json!([text, res, line, column]), Rk::Hint(HintTarget { path: path.to_path_buf(), hash: hash_of(text), cursor }));
        true
    }

    pub(super) fn apply_engine_hint(&mut self, target: HintTarget, reply: &Value) {
        if reply["ok"] != Value::Bool(true) || !reply["hint"].is_string() {
            self.xf.x.complete.hint_missing = true;
            return;
        }
        let current: bool = self.open_files.iter().any(|file| file.path == target.path && hash_of(&file.text) == target.hash && file.cursor == target.cursor);
        if !current {
            return;
        }
        let hint: &str = reply["hint"].as_str().unwrap_or("");
        self.xf.x.complete.hint = if hint.is_empty() { None } else { Some((target.path, hint.to_string())) };
    }

    pub(super) fn engine_hint_for(&self, path: &Path) -> Option<String> {
        if !self.engine_ide_ready() || self.xf.x.complete.hint_missing {
            return None;
        }
        self.xf.x.complete.hint.as_ref().filter(|(hint_path, _)| hint_path == path).map(|(_, hint)| hint.clone())
    }

    pub(super) fn clear_engine_hint(&mut self) {
        self.xf.x.complete.hint = None;
        self.xf.x.complete.hint_key = None;
    }

    pub(super) fn request_engine_lookup(&mut self, path: &Path, kind: FKind, text: &str, idx: usize, purpose: LookupPurpose) -> bool {
        if !self.engine_ide_ready() || self.xf.x.complete.lookup_missing {
            return false;
        }
        let symbol: String = word_at(text, idx);
        if symbol.is_empty() {
            return false;
        }
        let hash: u64 = hash_of(text);
        if purpose == LookupPurpose::Hover {
            let key: (PathBuf, u64, usize) = (path.to_path_buf(), hash, idx);
            if self.xf.x.complete.hover_key.as_ref() == Some(&key) {
                return true;
            }
            self.xf.x.complete.hover_key = Some(key);
        }
        let Some(res) = self.engine_source(path, kind, text) else { return false };
        let (line, column) = line_col(text, idx);
        let target: LookupTarget = LookupTarget { path: path.to_path_buf(), own_res: res.clone(), hash, idx, purpose };
        self.call("lookup", json!([text, res, line, column, symbol]), Rk::Lookup(target));
        true
    }

    pub(super) fn engine_hover_info(&self, path: &Path, hash: u64, idx: usize) -> Option<String> {
        self.xf.x.complete.hover_info.as_ref().filter(|(hover_path, hover_hash, hover_idx, _)| hover_path == path && *hover_hash == hash && *hover_idx == idx).map(|(_, _, _, text)| text.clone())
    }

    pub(super) fn apply_engine_lookup(&mut self, target: LookupTarget, reply: &Value) {
        let result: &Value = &reply["result"];
        let usable: bool = reply["ok"] == Value::Bool(true) && result.is_object();
        if !usable {
            self.xf.x.complete.lookup_missing = true;
            if target.purpose == LookupPurpose::Definition {
                self.definition_by_kiln(&target.path, target.idx, true);
            }
            return;
        }
        let found: bool = result["ok"] == Value::Bool(true);
        match target.purpose {
            LookupPurpose::Hover => {
                let text: Option<String> = if found { lookup_summary(result) } else { None };
                self.xf.x.complete.hover_info = text.map(|text| (target.path.clone(), target.hash, target.idx, text));
            }
            LookupPurpose::Definition => {
                if !found || !self.jump_to_engine_result(&target, result) {
                    self.definition_by_kiln(&target.path, target.idx, true);
                }
            }
        }
    }

    fn jump_to_engine_result(&mut self, target: &LookupTarget, result: &Value) -> bool {
        let path: &str = result["path"].as_str().unwrap_or("");
        let location: i64 = result["location"].as_i64().unwrap_or(-1);
        if !path.is_empty() && location >= 1 {
            let file: PathBuf = if path == target.own_res {
                target.path.clone()
            } else {
                match self.project() {
                    Some(root) => root.join(path.trim_start_matches("res://")),
                    None => return false,
                }
            };
            self.run(Act::OpenAt(file, (location - 1) as u32, 0));
            return true;
        }
        let class: &str = result["class_name"].as_str().unwrap_or("");
        let member: &str = result["class_member"].as_str().unwrap_or("");
        if class.is_empty() {
            return false;
        }
        let docs_target: docs::Target = if member.is_empty() { docs::Target::Class(class.to_string()) } else { docs::Target::Member(class.to_string(), member.to_string()) };
        self.docs_open_at(docs_target);
        true
    }

    pub(super) fn go_to_definition(&mut self, file: &mut OpenFile, idx: usize, style: Style, tell_when_missing: bool) {
        if file.kind == FKind::Cs { self.cs_definition(file, idx, tell_when_missing); return; }
        if self.request_engine_lookup(&file.path, file.kind, &file.text, idx, LookupPurpose::Definition) {
            return;
        }
        self.definition_in(file, idx, style, tell_when_missing);
    }

    fn definition_by_kiln(&mut self, path: &Path, idx: usize, tell_when_missing: bool) {
        let Some(position) = self.open_files.iter().position(|file| file.path == path) else { return };
        let mut file: OpenFile = self.open_files.remove(position);
        let style: Style = Self::style_of(&file);
        self.definition_in(&mut file, idx, style, tell_when_missing);
        self.open_files.insert(position, file);
    }

    pub(super) fn show_symbol_docs(&mut self, text: &str, idx: usize) -> bool {
        let Some(target) = docs_for(text, idx) else { return false };
        self.docs_open_at(target); true
    }

    fn definition_in(&mut self, file: &mut OpenFile, idx: usize, style: Style, tell_when_missing: bool) {
        let (line, column) = line_col(&file.text, idx);
        if let Some((target_line, target_column)) = eide::definition(&file.text, style, line, column) {
            file.goto = Some((target_line as usize, target_column as usize));
        } else if let Some(eide::DocHit::Ref(target)) = eide::doc_hit(&file.text, style, line, column, &self.db) {
            self.docs_open_at(target);
        } else if !self.show_symbol_docs(&file.text, idx) && tell_when_missing {
            notify(Level::Info, "No definition in this script");
        }
    }
}

fn line_start_index(text: &str, line: usize) -> usize {
    let mut index: usize = 0;
    for (number, text_line) in text.split('\n').enumerate() {
        if number == line {
            return index;
        }
        index += text_line.chars().count() + 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_method_name_finds_its_documentation_from_csharp_or_gdscript() {
        let cs = "public partial class P : CharacterBody2D {\n  void F() { MoveAndSlide(); }\n}\n"; let at = cs.find("MoveAndSlide").unwrap() + 3;
        assert_eq!(docs_for(cs, at), Some(docs::Target::Member("CharacterBody2D".into(), "move_and_slide".into())));
        let gd = "extends Node2D\nfunc _ready():\n\tadd_child(null)\n"; assert_eq!(docs_for(gd, gd.find("add_child").unwrap() + 2), Some(docs::Target::Member("Node".into(), "add_child".into())));
        assert_eq!(docs_for("var v = Vector2.ZERO", 10), Some(docs::Target::Class("Vector2".into())));
    }
    #[test] fn a_type_name_and_a_dot_lists_its_constants() {
        let text = "var a = Vector2."; assert_eq!(type_receiver(text, text.chars().count()).as_deref(), Some("Vector2")); assert!(type_receiver("self.position.", 14).is_none());
        let names: Vec<String> = type_members("Vector2", "").into_iter().map(|i| i.label).collect(); assert!(["ZERO", "ONE", "UP", "AXIS_X", "from_angle"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
        assert!(type_members("Color", "RE").iter().any(|i| i.label == "RED"));
    }

    fn items() -> Value {
        json!([
            {"display": "speed", "insert": "speed", "kind": 3, "location": 0},
            {"display": "spawn()", "insert": "spawn(", "kind": 1, "location": 0},
            {"display": "Sprite2D", "insert": "Sprite2D", "kind": 0, "location": 1024},
            {"display": "rotation", "insert": "rotation", "kind": 4, "location": 256, "default": "0.0"},
            {"display": "speed", "insert": "speed", "kind": 3, "location": 1024},
            {"display": "set_process", "insert": "set_process(", "kind": 1, "location": 256}
        ])
    }

    #[test]
    fn items_are_filtered_by_what_was_typed_and_closest_scope_comes_first() {
        let shown: Vec<String> = engine_items(&items(), "sp").into_iter().map(|item| item.label).collect();
        assert_eq!(shown, vec!["spawn()", "speed", "Sprite2D", "set_process"]);
    }

    #[test]
    fn matching_is_case_insensitive_and_allows_skipped_letters() {
        let shown: Vec<String> = engine_items(&items(), "SPD").into_iter().map(|item| item.label).collect();
        assert_eq!(shown, vec!["speed", "Sprite2D"]);
        assert!(engine_items(&items(), "zzz").is_empty());
    }

    #[test]
    fn an_empty_prefix_lists_everything_without_repeating_a_name() {
        let shown: Vec<String> = engine_items(&items(), "").into_iter().map(|item| item.label).collect();
        assert_eq!(shown.len(), 5);
        assert_eq!(shown.iter().filter(|label| *label == "speed").count(), 1);
        assert_eq!(shown[0], "spawn()");
    }

    #[test]
    fn kinds_become_the_letters_the_popup_colours() {
        assert_eq!((completion_kind(1), completion_kind(2), completion_kind(3), completion_kind(4), completion_kind(6), completion_kind(10), completion_kind(0)), ('f', 's', 'v', 'p', 'c', 'k', 't'));
        let detailed: Vec<eide::Item2> = engine_items(&items(), "rot");
        assert_eq!((detailed[0].kind, detailed[0].detail.as_str()), ('p', "member = 0.0"));
    }

    #[test]
    fn a_call_hint_is_split_around_the_active_parameter() {
        assert_eq!(split_hint("void print(\u{FFFF}...args: Array\u{FFFF})"), ("void print(".to_string(), "...args: Array".to_string(), ")".to_string()));
        assert_eq!(split_hint("no marker"), ("no marker".to_string(), String::new(), String::new()));
        assert_eq!(split_hint("a(\u{FFFF}b\u{FFFF}, c\u{FFFF})").2, ", c)");
    }

    #[test]
    fn the_start_of_a_line_is_counted_in_characters() {
        assert_eq!(line_start_index("ab\ncd\nef", 0), 0);
        assert_eq!(line_start_index("ab\ncd\nef", 1), 3);
        assert_eq!(line_start_index("ab\ncd\nef", 2), 6);
        assert_eq!(line_start_index("é\nx", 1), 2);
    }
}
