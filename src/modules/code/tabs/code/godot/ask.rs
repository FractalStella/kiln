//! Questions to the running engine, and what Code does with each answer. Kiln's own help answers whenever the engine cannot.

use super::super::cs::Comp;
use super::Code;
use crate::csharp::server::Suggestion;
use crate::gdscript::engine_answers::{self as answers, Found};
use crate::gdscript::ide::{self, DocHit, Item2};
use crate::gdscript::{docs, engine_diag, project, spots};
use crate::modules::scripting::{self, Question, ToForge};
use crate::ui::code::text::{char_idx, hash_of, line_col, splice, word_start};
use crate::ui::code::widget::CodeDoc;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The text and caret a question was about: an answer for an older text is dropped.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    path: PathBuf,
    hash: u64,
    at: usize,
}

impl Spot {
    fn of(d: &CodeDoc, at: usize) -> Spot {
        Spot { path: d.path.clone(), hash: hash_of(&d.text), at }
    }
    fn same_text(&self, d: &CodeDoc) -> bool {
        d.path == self.path && hash_of(&d.text) == self.hash
    }
}

enum Want {
    Complete { spot: Spot, start: usize, manual: bool },
    Hint(Spot),
    Hover(Spot),
    Definition { spot: Spot, res: String },
    Check { path: PathBuf, text: String, res: String, map: Option<Vec<u32>> },
    Class(String),
    Evaluate { spot: Spot, from: usize, to: usize },
    Shader,
    Tests,
    Shown,
}

#[derive(Default)]
pub struct Asks {
    last: u64,
    waiting: HashMap<u64, Want>,
    /// The engine answered its last check, so its answers replace Kiln's quick check.
    trusted: bool,
    classes: HashSet<String>,
    hint: Option<(Spot, Option<String>)>,
    kiln_hint: Option<(Spot, Option<ide::Sig2>)>,
    hover: Option<(Spot, Option<String>)>,
    kiln_hover: Option<(Spot, Option<String>)>,
    /// Where the list was closed with Escape, so a late answer does not open it again.
    shut: Option<Spot>,
    list_at: Option<Spot>,
    pub testing: bool,
}

/// The call being typed, split around the parameter the caret is in.
pub type Hint = (String, String, String);

fn suggestion(item: Item2) -> Suggestion {
    Suggestion {
        filter: item.label.clone(),
        sort: String::new(),
        label: item.label,
        insert: item.insert,
        detail: item.detail,
        kind: item.kind,
        raw: Value::Null,
    }
}

impl Code {
    /// An engine runs this very project.
    pub(in super::super) fn engine_ready(&self) -> bool {
        self.engine().ready
    }

    fn ask(&mut self, question: Question, want: Want) -> bool {
        if !self.engine_ready() {
            self.godot.asks.waiting.clear();
            self.godot.asks.classes.clear();
            self.godot.asks.trusted = false;
            return false;
        }
        let asks = &mut self.godot.asks;
        asks.last += 1;
        asks.waiting.insert(asks.last, want);
        let id = asks.last;
        self.tell_forge(ToForge::Ask { id, question });
        true
    }

    /// Asks about the engine's classes the scripts use and Kiln has not read yet.
    pub(super) fn ask_classes(&mut self) {
        let needed: Vec<String> = self.godot.db.needed.borrow_mut().drain(..).collect();
        for class in needed {
            if !self.godot.db.info.contains_key(&class)
                && !self.godot.asks.classes.contains(&class)
                && self.ask(Question::ClassInfo(class.clone()), Want::Class(class.clone()))
            {
                self.godot.asks.classes.insert(class);
            }
        }
    }

    /// True when the engine's answer will replace the problems shown now; false when Kiln should check meanwhile.
    pub(super) fn ask_check(&mut self, path: &Path, text: &str) -> bool {
        let Some(root) = self.root.clone() else { return false };
        let Some((source, res, map)) = answers::lint_source(&root, path, text) else { return false };
        let want = Want::Check { path: path.to_path_buf(), text: text.to_string(), res: res.clone(), map };
        self.ask(Question::Lint { source, res }, want) && self.godot.asks.trusted
    }

    pub(super) fn ask_shader(&mut self, code: &str) -> bool {
        self.ask(Question::Shader(code.to_string()), Want::Shader)
    }

    pub(in super::super) fn ask_tests(&mut self, runner: String) {
        self.godot.asks.testing = self.ask(Question::Run(runner), Want::Tests);
    }

    pub(in super::super) fn forget_script_tests(&mut self) {
        self.godot.asks.testing = false;
        self.godot.asks.waiting.retain(|_, want| !matches!(want, Want::Tests));
    }

    pub(in super::super) fn testing_scripts(&self) -> bool {
        self.godot.asks.testing && self.engine_ready()
    }

    pub(super) fn ask_evaluate(&mut self, from: usize, to: usize) {
        let Some(d) = self.current() else { return };
        let selected: String = d.text.chars().skip(from).take(to - from).collect();
        let want = Want::Evaluate { spot: Spot::of(d, from), from, to };
        if !self.ask(Question::Evaluate(selected), want) {
            self.needs_engine();
        }
    }

    pub(super) fn ask_editor_script(&mut self) {
        let Some(text) = self.current().map(|d| d.text.clone()) else { return };
        if !self.ask(Question::EditorScript(text), Want::Shown) {
            self.needs_engine();
        }
    }

    pub(in super::super) fn needs_engine(&mut self) {
        self.say("This needs the game open in Forge, with its engine started");
    }

    pub(super) fn take_answer(&mut self, id: u64, reply: &Value) {
        let Some(want) = self.godot.asks.waiting.remove(&id) else { return };
        let ok = reply["ok"] == Value::Bool(true);
        match want {
            Want::Complete { spot, start, manual } => self.show_offered(&spot, start, manual, reply),
            Want::Hint(spot) => {
                let hint = reply["hint"].as_str().filter(|h| ok && !h.is_empty()).map(String::from);
                self.godot.asks.hint = Some((spot, hint));
            }
            Want::Hover(spot) => {
                let known = ok && reply["result"]["ok"] == Value::Bool(true);
                let text = known.then(|| engine_diag::lookup_summary(&reply["result"])).flatten();
                self.godot.asks.hover = Some((spot, text));
            }
            Want::Definition { spot, res } => {
                let known = ok && reply["result"]["ok"] == Value::Bool(true);
                if !known || !self.show_found(&spot, &res, &reply["result"]) {
                    self.definition_by_kiln(&spot);
                }
            }
            Want::Check { path, text, res, map } => {
                let found = answers::problems(reply, &text, &res, map.as_deref(), &self.godot.classes);
                self.godot.asks.trusted = found.is_some();
                let found = match (found, self.root.as_deref()) {
                    (Some(mut found), Some(root)) => {
                        found.extend(crate::gdscript::script_checks::kiln_extra_diags(root, &path, &text));
                        found
                    }
                    _ => self.quick_check(&path, &text),
                };
                if let Some(d) = self.docs.iter_mut().find(|d| d.path == path && d.text == text) {
                    d.diags = found;
                }
            }
            Want::Class(name) => match project::class_info(reply) {
                Some(info) => {
                    self.godot.db.info.insert(name, info);
                    self.godot.checked.clear();
                }
                // An engine that stopped is asked again. One that does not know the class would only repeat it.
                None if !self.engine_ready() => drop(self.godot.asks.classes.remove(&name)),
                None => {}
            },
            Want::Evaluate { spot, from, to } => match reply["result"].as_str() {
                Some(result) => {
                    if let Some(d) = self.docs.iter_mut().find(|d| spot.same_text(d)) {
                        splice(&mut d.text, from, to, result);
                    }
                }
                None => self.say(reply["err"].as_str().unwrap_or("That is not a sum the engine can work out").to_string()),
            },
            Want::Shader => {
                if let Some(file) = reply["file"].as_str() {
                    self.godot.preview.file = file.to_string();
                }
                let errors = reply["errors"].as_array().into_iter().flatten();
                self.godot.preview_errors = errors.filter_map(|e| e.as_str().map(String::from)).collect();
            }
            Want::Tests => {
                self.godot.asks.testing = false;
                self.script_tests_done(reply);
            }
            Want::Shown => {
                if let Some(message) = reply["err"].as_str().or(reply["msg"].as_str()) {
                    self.say(message.to_string());
                }
            }
        }
    }

    /// After typing in a script: opens, narrows or closes the list of names.
    pub(in super::super) fn script_typed(&mut self) {
        let Some(d) = self.current() else { return };
        let braces = project::style_of(&d.path, &d.text) == crate::gdscript::Style::Cs;
        let (line, column) = line_col(&d.text, d.cursor);
        let before: String = d.text.split('\n').nth(line).unwrap_or("").chars().take(column).collect();
        let naming = before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.' || c == '$' || c == '/');
        if naming && !spots::naming_spot(&before, braces) && (!spots::quiet_spot(&before, braces) || in_node_path(&before)) {
            self.offer(false);
        } else {
            self.comp = None;
        }
    }

    /// Shows what can be written at the caret. `manual` is Ctrl+Space: it lists everything, also before a letter is typed.
    pub(in super::super) fn offer(&mut self, manual: bool) {
        self.read_classes();
        let Some(d) = self.current() else { return };
        let (spot, path, text) = (Spot::of(d, d.cursor), d.path.clone(), d.text.clone());
        if manual {
            self.godot.asks.shut = None;
        }
        let Some(root) = self.root.clone() else { return };
        if let Some((start, items)) = answers::node_paths(&root, &path, &text, spot.at) {
            self.show_items(spot, start, items);
            return;
        }
        let start = word_start(&text, spot.at);
        if let Some(point) = self.engine_ready().then(|| answers::caret_point(&root, &path, &text, spot.at)).flatten()
            && self.ask(Question::Complete(point), Want::Complete { spot: spot.clone(), start, manual })
        {
            return;
        }
        self.offer_by_kiln(&spot, manual);
    }

    fn show_offered(&mut self, spot: &Spot, start: usize, manual: bool, reply: &Value) {
        let Some(d) = self.current().filter(|d| spot.same_text(d) && d.cursor == spot.at) else { return };
        let own = self.root.as_deref().and_then(|r| super::super::tools::read_snippets(r).ok()).unwrap_or_default();
        let items = &reply["result"]["items"];
        let list = if items.is_array() { answers::offered(items, &d.path, &d.text, (start, spot.at), &own) } else { vec![] };
        if list.is_empty() {
            self.offer_by_kiln(spot, manual);
        } else {
            self.show_unless_written(spot.clone(), start, list, manual);
        }
    }

    fn offer_by_kiln(&mut self, spot: &Spot, manual: bool) {
        let Some(d) = self.current().filter(|d| spot.same_text(d) && d.cursor == spot.at) else { return };
        let style = project::style_of(&d.path, &d.text);
        let (line, column) = line_col(&d.text, spot.at);
        let (from, mut items) = ide::complete(&d.text, style, line, column, &self.godot.db, &self.godot.classes);
        let start = char_idx(&d.text, line, from);
        if style == crate::gdscript::Style::Gd {
            let prefix: String = d.text.chars().skip(start).take(spot.at.saturating_sub(start)).collect();
            answers::add_type_members(&mut items, &d.text, start, &prefix);
        }
        self.show_unless_written(spot.clone(), start, items, manual);
    }

    /// Shows the list, unless the only name in it is already written or nothing was typed yet.
    fn show_unless_written(&mut self, spot: Spot, start: usize, items: Vec<Item2>, manual: bool) {
        let Some(d) = self.current() else { return };
        let typed: String = d.text.chars().skip(start).take(spot.at.saturating_sub(start)).collect();
        let after_dot = start.checked_sub(1).and_then(|i| d.text.chars().nth(i)) == Some('.');
        let written = items.len() == 1 && items[0].insert.trim_end_matches(['(', ')']) == typed;
        if manual || ((after_dot || !typed.is_empty()) && !written) {
            self.show_items(spot, start, items);
        } else {
            self.comp = None;
        }
    }

    fn show_items(&mut self, spot: Spot, start: usize, items: Vec<Item2>) {
        if items.is_empty() || self.godot.asks.shut.as_ref() == Some(&spot) {
            self.comp = None;
            return;
        }
        self.godot.asks.list_at = Some(spot);
        let Some(file) = self.current().map(|d| d.path.clone()) else { return };
        self.comp = Some(Comp { file, start, items: items.into_iter().map(suggestion).collect(), sel: 0 });
    }

    /// Closes the list when the caret left the word it was for.
    pub(super) fn close_stale_list(&mut self) {
        let Some(d) = self.current() else { return };
        let moved = self.godot.asks.list_at.as_ref().is_none_or(|s| s.path != d.path || s.at != d.cursor);
        if self.comp.is_some() && moved {
            self.comp = None;
        }
    }

    /// Escape: the list stays closed for this text and caret, also when a late answer arrives.
    pub(in super::super) fn shut_list(&mut self) {
        self.comp = None;
        self.godot.asks.shut = self.current().map(|d| Spot::of(d, d.cursor));
    }

    /// The call around the caret: the engine's answer, or Kiln's while there is none.
    pub(super) fn call_hint(&mut self) -> Option<Hint> {
        let d = self.current()?;
        let (spot, path, text) = (Spot::of(d, d.cursor), d.path.clone(), d.text.clone());
        let kept = self.godot.asks.kiln_hint.as_ref().filter(|(s, _)| *s == spot).map(|(_, sig)| sig.clone());
        let sig = match kept {
            Some(sig) => sig,
            None => {
                let (line, column) = line_col(&text, spot.at);
                let sig = ide::signature(&text, project::style_of(&path, &text), line, column, &self.godot.db);
                self.godot.asks.kiln_hint = Some((spot.clone(), sig.clone()));
                if sig.is_some()
                    && let Some(point) = self.root.clone().and_then(|root| answers::caret_point(&root, &path, &text, spot.at))
                {
                    self.ask(Question::Hint(point), Want::Hint(spot.clone()));
                }
                sig
            }
        }?;
        if let Some((_, Some(hint))) = self.godot.asks.hint.as_ref().filter(|(s, _)| *s == spot) {
            return Some(answers::split_hint(hint));
        }
        let comma = |parts: &[String]| parts.iter().map(|p| format!("{p}, ")).collect::<String>();
        let at = sig.active.min(sig.params.len());
        let rest = sig.params.get(at + 1..).unwrap_or(&[]);
        let end = if sig.ret.is_empty() { ")".to_string() } else { format!(") -> {}", sig.ret) };
        let after = if rest.is_empty() { end } else { format!(", {}{end}", rest.join(", ")) };
        Some((format!("{}({}", sig.name, comma(&sig.params[..at])), sig.params.get(at).cloned().unwrap_or_default(), after))
    }

    /// What the name under the pointer is.
    pub(in super::super) fn script_hover(&mut self, index: usize) -> Vec<String> {
        self.read_classes();
        let Some(d) = self.current() else { return vec![] };
        let (spot, path, text) = (Spot::of(d, index), d.path.clone(), d.text.clone());
        if self.godot.asks.kiln_hover.as_ref().is_none_or(|(s, _)| *s != spot) {
            let own = self.hover_by_kiln(&path, &text, index);
            self.godot.asks.kiln_hover = Some((spot.clone(), own));
            if let Some((point, name)) = self.root.clone().and_then(|root| answers::symbol_point(&root, &path, &text, index)) {
                self.ask(Question::Lookup(point, name), Want::Hover(spot.clone()));
            }
        }
        let asks = &self.godot.asks;
        [&asks.kiln_hover, &asks.hover].into_iter().flatten().filter(|(s, _)| *s == spot).filter_map(|(_, text)| text.clone()).collect()
    }

    /// The parts are marked the way the editor's tooltip reads them (`ui::tip::code`): \u{1} between parts, \u{2} before prose.
    fn hover_by_kiln(&self, path: &Path, text: &str, index: usize) -> Option<String> {
        let (line, column) = line_col(text, index);
        let style = project::style_of(path, text);
        let sig = ide::hover(text, style, line, column, &self.godot.db);
        let hit = ide::doc_hit(text, style, line, column, &self.godot.db);
        let summary = hit.as_ref().and_then(ide::doc_summary);
        let more = match (&hit, &summary) {
            (Some(DocHit::Ref(_)), _) => "\n\u{1}\nCtrl+click or Shift+F1 for the full reference",
            (Some(DocHit::Local(_)), Some(_)) => "\n\u{1}\nCtrl+click to jump to it",
            _ => "",
        };
        match (sig, summary) {
            (Some(a), Some(b)) => Some(format!("{a}\n\u{1}\n{b}{more}")),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(format!("\u{2}{b}{more}")),
            (None, None) => None,
        }
    }

    pub(in super::super) fn script_definition(&mut self, index: usize) {
        self.read_classes();
        let Some(d) = self.current() else { return };
        let (spot, path, text) = (Spot::of(d, index), d.path.clone(), d.text.clone());
        if self.engine_ready()
            && let Some((point, name)) = self.root.clone().and_then(|root| answers::symbol_point(&root, &path, &text, index))
        {
            let want = Want::Definition { spot: spot.clone(), res: point.res.clone() };
            if self.ask(Question::Lookup(point, name), want) {
                return;
            }
        }
        self.definition_by_kiln(&spot);
    }

    fn show_found(&mut self, spot: &Spot, own_res: &str, result: &Value) -> bool {
        let Some(root) = self.root.clone() else { return false };
        match answers::found(result) {
            Some(Found::Page(page)) => self.godot.reference.open_at(page),
            Some(Found::Place(res, line)) => {
                let (file, line) = if res == own_res {
                    let Some(d) = self.docs.iter().find(|d| spot.same_text(d)) else { return true };
                    let csharp = project::style_of(&d.path, &d.text) == crate::gdscript::Style::Cs;
                    let own = csharp.then(|| crate::gdscript::cs_bridge::source_line_of(&d.text, line)).flatten();
                    (spot.path.clone(), own.unwrap_or(line))
                } else {
                    let (file, line) = project::source_place(&root, &res, line as i64 + 1, scripting::text_of);
                    (file, line as usize)
                };
                self.open_file(&file, Some((line, 0)));
            }
            None => return false,
        }
        true
    }

    fn definition_by_kiln(&mut self, spot: &Spot) {
        let Some(i) = self.docs.iter().position(|d| spot.same_text(d)) else { return };
        let (path, text) = (self.docs[i].path.clone(), self.docs[i].text.clone());
        let style = project::style_of(&path, &text);
        let (line, column) = line_col(&text, spot.at);
        if let Some((line, column)) = ide::definition(&text, style, line, column) {
            self.open_file(&path, Some((line as usize, column as usize)));
        } else if let Some(DocHit::Ref(page)) = ide::doc_hit(&text, style, line, column, &self.godot.db) {
            self.godot.reference.open_at(page);
        } else if !self.show_docs(&text, spot.at) {
            self.say("No definition was found for that name");
        }
    }

    /// Opens the reference page of the name at a character.
    pub(in super::super) fn show_docs(&mut self, text: &str, index: usize) -> bool {
        docs::warm();
        let Some(page) = answers::docs_for(text, index) else { return false };
        self.godot.reference.open_at(page);
        true
    }
}

/// `$"Some node/` or `get_node("Some node/`: text, but a list of nodes helps.
fn in_node_path(before: &str) -> bool {
    crate::lang::lsp_engine::node_prefix(before).is_some()
}
