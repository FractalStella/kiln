use super::engine_lint::EngineLintMode;
use super::ide_ui::{hash_of, line_col};
use super::*;
use crate::ember::{
    Style, docs,
    engine_diag::{lookup_summary, word_at},
    ide as eide,
};

const KIND_NAMES: [&str; 11] =
    ["class", "function", "signal", "variable", "member", "enum", "constant", "node path", "file path", "text", "keyword"];
const MAX_ITEMS: usize = 5000;
const HINT_MARKER: char = '\u{FFFF}';

#[derive(Clone, Debug)]
pub(super) struct CompleteTarget {
    pub path: PathBuf,
    pub hash: u64,
    pub cursor: usize,
    pub start: usize,
    pub manual: bool,
    pub dot: bool,
    pub csharp: bool,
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
    pub csharp: Option<String>,
}

#[derive(Default)]
pub(crate) struct CompleteState {
    pub complete_missing: bool,
    pub hint_missing: bool,
    pub lookup_missing: bool,
    pub hint: Option<(PathBuf, String)>,
    pub hint_key: Option<(PathBuf, u64, usize)>,
    pub hover_info: Option<(PathBuf, u64, usize, String)>,
    pub hover_key: Option<(PathBuf, u64, usize)>,
}

pub(super) fn own_names(items: &Value, written: &std::collections::HashMap<String, String>) -> Value {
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

pub(super) fn csharp_names(items: &Value) -> Value {
    let mut out = items.clone();
    for item in out.as_array_mut().into_iter().flatten() {
        if item["own"] != Value::Bool(true) && matches!(item["kind"].as_i64(), Some(1..=4)) {
            for key in ["display", "insert"] {
                if let Some(name) = item[key].as_str() {
                    let split = name.find(['(', ')']).unwrap_or(name.len());
                    let renamed = format!("{}{}", ember::names::api_name_in_csharp(&name[..split]), &name[split..]);
                    item[key] = Value::String(renamed);
                }
            }
        }
    }
    out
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

pub(super) fn engine_items(items: &Value, prefix: &str) -> Vec<eide::Item2> {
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

pub(super) fn type_receiver(text: &str, start: usize) -> Option<String> {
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

pub(super) fn type_members(class: &str, prefix: &str) -> Vec<eide::Item2> {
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

pub(super) fn add_type_members(items: &mut Vec<eide::Item2>, text: &str, start: usize, prefix: &str) {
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

pub(super) fn snippets_for(text: &str, start: usize, prefix: &str, own: &[super::code_tools::Snippet]) -> Vec<eide::Item2> {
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

pub(super) fn docs_for(text: &str, idx: usize) -> Option<docs::Target> {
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
    let snake = crate::ember::names::to_snake(&word);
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
        ui.label(egui::RichText::new(before).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
        ui.label(egui::RichText::new(active).monospace().size(crate::theme::text::BODY).strong().color(theme::ACCENT));
        ui.label(egui::RichText::new(after).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
    });
}

impl Engine {
    fn engine_point(&self, path: &Path, kind: FKind, text: &str, cursor: usize) -> Option<(String, String, usize, usize)> {
        let (line, column) = line_col(text, cursor);
        if kind == FKind::Kn && ember::detect(text) == Style::Cs {
            let point = ember::cs_bridge::cursor_in_gdscript(text, line, column)?;
            return Some((point.source, self.res_of(&path.with_extension("gd")), point.line, point.column));
        }
        let res = self.engine_source(path, kind, text)?;
        Some((text.to_string(), res, line, column))
    }

    fn with_node_type(&self, path: &Path, source: &str, before: &str, line: usize, column: usize) -> (String, usize) {
        let unchanged = (source.to_string(), column);
        if ember::detect(source) != Style::Gd || !source.starts_with(before) {
            return unchanged;
        }
        let Some((start, access, node)) = crate::lsp_engine::node_access_before(before) else { return unchanged };
        let Some(root) = self.project() else { return unchanged };
        let Some(kind) = crate::lsp_engine::node_type_in_project(&root, &self.res_of(path), &node) else { return unchanged };
        let typed = format!("({access} as {kind})");
        let rewritten = format!("{}{typed}{}", &source[..start], &source[start + access.len()..]);
        let _ = line;
        (rewritten, column + typed.chars().count() - access.chars().count())
    }

    fn engine_source(&self, path: &Path, kind: FKind, text: &str) -> Option<String> {
        if !path.exists()
            && matches!(kind, FKind::Gd | FKind::Kn)
            && ember::detect(text) == Style::Gd
            && let Some(root) = self.project()
        {
            return crate::lsp_engine::shadow_res(&root, path, text);
        }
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
        let Some((source, res, line, column)) = self.engine_point(path, kind, text, cursor) else { return false };
        let before: String = text.chars().take(cursor).collect();
        if ember::detect(text) == Style::Gd
            && let Some((typed, quoted)) = crate::lsp_engine::node_prefix(&before)
            && let Some(root) = self.project()
        {
            let items: Vec<eide::Item2> = crate::lsp_engine::project_node_paths(&root, &self.res_of(path))
                .into_iter()
                .filter(|p| p.starts_with(&typed))
                .map(|p| eide::Item2 {
                    insert: crate::lsp_engine::insertion_for_node(&p, quoted),
                    label: p,
                    detail: "node path".into(),
                    kind: 'p',
                })
                .collect();
            if !items.is_empty() {
                let start = cursor.saturating_sub(typed.chars().count());
                if let Some(file) = self.open_files.iter_mut().find(|file| file.path == path) {
                    file.comp = Some(Comp { items, sel: 0, start, at: cursor });
                    return true;
                }
            }
        }
        let characters: Vec<char> = text.chars().collect();
        let mut start: usize = cursor.min(characters.len());
        while start > 0 && (characters[start - 1].is_alphanumeric() || characters[start - 1] == '_') {
            start -= 1;
        }
        let dot: bool = start > 0 && characters[start - 1] == '.';
        let target: CompleteTarget = CompleteTarget {
            path: path.to_path_buf(),
            hash: hash_of(text),
            cursor,
            start,
            manual,
            dot,
            csharp: kind == FKind::Kn && ember::detect(text) == Style::Cs,
        };
        let (source, column) = self.with_node_type(path, &source, &before, line, column);
        self.call("complete", json!([source, res, line, column]), Rk::Complete(target));
        true
    }

    pub(super) fn apply_engine_completion(&mut self, target: CompleteTarget, reply: &Value) {
        let usable: bool = reply["ok"] == Value::Bool(true) && reply["result"]["items"].is_array();
        if !usable {
            self.xf.x.complete.complete_missing = true;
            self.rust_completion(&target);
            return;
        }
        let own = self.project().map(|p| super::code_tools::read_snippets(&p)).unwrap_or_default();
        let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) else { return };
        if hash_of(&file.text) != target.hash || file.cursor != target.cursor || file.comp_shut == Some((target.hash, target.cursor)) {
            return;
        }
        let prefix: String = file.text.chars().skip(target.start).take(target.cursor.saturating_sub(target.start)).collect();
        let offered: Value = if target.csharp {
            csharp_names(&own_names(&reply["result"]["items"], &ember::ide::written_names(&file.text)))
        } else {
            reply["result"]["items"].clone()
        };
        let mut items: Vec<eide::Item2> = engine_items(&offered, &prefix);
        add_type_members(&mut items, &file.text, target.start, &prefix);
        if !target.dot && !target.csharp {
            items.extend(snippets_for(&file.text, target.start, &prefix, &own));
        }
        if items.is_empty() {
            self.rust_completion(&target);
            return;
        }
        let exact: bool = items.len() == 1 && items[0].insert.trim_end_matches('(') == prefix;
        file.comp = if !items.is_empty() && (target.manual || target.dot || !prefix.is_empty()) && !(exact && !target.manual) {
            Some(Comp { items, sel: 0, start: target.start, at: target.cursor })
        } else {
            None
        };
    }

    fn rust_completion(&mut self, target: &CompleteTarget) {
        let Some((text, style, cursor, shut)) = self
            .open_files
            .iter()
            .find(|file| file.path == target.path)
            .map(|file| (file.text.clone(), Self::style_of(file), file.cursor, file.comp_shut))
        else {
            return;
        };
        if hash_of(&text) != target.hash || cursor != target.cursor || shut == Some((target.hash, target.cursor)) {
            return;
        }
        let (line, column) = line_col(&text, cursor);
        let (start, mut items) = eide::complete(&text, style, line, column, &self.db, &self.project_classes);
        let start_index: usize = line_start_index(&text, line) + start;
        if style == Style::Gd {
            let prefix: String = text.chars().skip(start_index).take(cursor.saturating_sub(start_index)).collect();
            add_type_members(&mut items, &text, start_index, &prefix);
        }
        if let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) {
            file.comp = if !items.is_empty() && (target.manual || target.dot || column > start) {
                Some(Comp { items, sel: 0, start: start_index, at: cursor })
            } else {
                None
            };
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
        let Some((source, res, line, column)) = self.engine_point(path, kind, text, cursor) else { return false };
        self.xf.x.complete.hint_key = Some(key);
        self.call(
            "hint",
            json!([source, res, line, column]),
            Rk::Hint(HintTarget { path: path.to_path_buf(), hash: hash_of(text), cursor }),
        );
        true
    }

    pub(super) fn apply_engine_hint(&mut self, target: HintTarget, reply: &Value) {
        if reply["ok"] != Value::Bool(true) || !reply["hint"].is_string() {
            self.xf.x.complete.hint_missing = true;
            return;
        }
        let current: bool = self
            .open_files
            .iter()
            .any(|file| file.path == target.path && hash_of(&file.text) == target.hash && file.cursor == target.cursor);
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
        let (line, column) = line_col(text, idx);
        let cs = kind == FKind::Kn && ember::detect(text) == Style::Cs;
        let (source, res, line, column, symbol) = if cs {
            let Some((point, named)) = ember::cs_bridge::symbol_in_gdscript(text, line, column) else { return false };
            (point.source, self.res_of(&path.with_extension("gd")), point.line, point.column.saturating_sub(1), named)
        } else {
            let Some(res) = self.engine_source(path, kind, text) else { return false };
            (text.to_string(), res, line, column, symbol)
        };
        let target: LookupTarget =
            LookupTarget { path: path.to_path_buf(), own_res: res.clone(), hash, idx, purpose, csharp: cs.then(|| text.to_string()) };
        self.call("lookup", json!([source, res, line, column, symbol]), Rk::Lookup(target));
        true
    }

    pub(super) fn engine_hover_info(&self, path: &Path, hash: u64, idx: usize) -> Option<String> {
        self.xf
            .x
            .complete
            .hover_info
            .as_ref()
            .filter(|(hover_path, hover_hash, hover_idx, _)| hover_path == path && *hover_hash == hash && *hover_idx == idx)
            .map(|(_, _, _, text)| text.clone())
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
            let mut line = (location - 1) as usize;
            if path == target.own_res
                && let Some(own) = &target.csharp
            {
                line = ember::cs_bridge::source_line_of(own, line).unwrap_or(line);
            }
            self.run(Act::OpenAt(file, line as u32, 0));
            return true;
        }
        let class: &str = result["class_name"].as_str().unwrap_or("");
        let member: &str = result["class_member"].as_str().unwrap_or("");
        if class.is_empty() {
            return false;
        }
        let docs_target: docs::Target = if member.is_empty() {
            docs::Target::Class(class.to_string())
        } else {
            docs::Target::Member(class.to_string(), member.to_string())
        };
        self.docs_open_at(docs_target);
        true
    }

    pub(super) fn go_to_definition(&mut self, file: &mut OpenFile, idx: usize, style: Style, tell_when_missing: bool) {
        if file.kind == FKind::Cs {
            self.cs_definition(file, idx, tell_when_missing);
            return;
        }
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
        self.docs_open_at(target);
        true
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/engine_complete/tests.rs"]
mod tests;
