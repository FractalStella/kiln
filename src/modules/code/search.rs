use super::{Bottom, Code, Row, tree};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub with: String,
    pub regex: bool,
    pub case: bool,
    pub word: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FindBar {
    pub q: Query,
    pub replacing: bool,
    pub line_mode: bool,
}

#[derive(Default)]
pub struct FolderSearch {
    pub q: Query,
    pub open: bool,
    pub rows: Vec<Row>,
    pub note: String,
}

pub fn pattern(q: &Query) -> Result<regex::Regex, String> {
    let core = if q.regex { q.text.clone() } else { regex::escape(&q.text) };
    let core = if q.word { format!(r"\b{core}\b") } else { core };
    regex::RegexBuilder::new(&core).case_insensitive(!q.case).multi_line(true).build().map_err(|e| e.to_string())
}

fn char_at(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

pub fn find_all(text: &str, q: &Query) -> Vec<(usize, usize)> {
    if q.text.is_empty() {
        return Vec::new();
    }
    let Ok(re) = pattern(q) else { return Vec::new() };
    re.find_iter(text).filter(|m| m.end() > m.start()).map(|m| (char_at(text, m.start()), char_at(text, m.end()))).collect()
}

pub fn replace_all(text: &str, q: &Query) -> (String, usize) {
    if q.text.is_empty() {
        return (text.to_string(), 0);
    }
    let Ok(re) = pattern(q) else { return (text.to_string(), 0) };
    let n = re.find_iter(text).filter(|m| m.end() > m.start()).count();
    let with = if q.regex { q.with.clone() } else { q.with.replace('$', "$$") };
    (re.replace_all(text, with.as_str()).into_owned(), n)
}

pub fn search_files(files: &[PathBuf], q: &Query, limit: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let Ok(re) = pattern(q) else { return rows };
    if q.text.is_empty() {
        return rows;
    }
    for f in files {
        let Ok(bytes) = std::fs::read(f) else { continue };
        if bytes.len() > 4_000_000 || bytes.iter().take(2048).any(|b| *b == 0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        for (i, line) in text.lines().enumerate() {
            if let Some(m) = re.find(line) {
                rows.push(Row {
                    file: f.clone(),
                    line: i,
                    col: line[..m.start()].chars().count(),
                    text: line.trim().chars().take(200).collect(),
                    warn: false,
                });
                if rows.len() >= limit {
                    return rows;
                }
            }
        }
    }
    rows
}

pub fn template_for(root: &Path, file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "cs" => {
            let mut ns: Vec<String> = vec![crate::csharp::identifier(
                &root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "App".into()),
            )];
            if let Some(dir) = file.parent().and_then(|p| p.strip_prefix(root).ok()) {
                ns.extend(dir.components().map(|c| crate::csharp::identifier(&c.as_os_str().to_string_lossy())));
            }
            let name = crate::csharp::identifier(&stem);
            let kind = if name.len() > 1 && name.starts_with('I') && name.chars().nth(1).is_some_and(|c| c.is_uppercase()) {
                "interface"
            } else {
                "class"
            };
            format!("namespace {};\n\npublic {kind} {name}\n{{\n}}\n", ns.join("."))
        }
        _ => String::new(),
    }
}

pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    NewFile(PathBuf, String),
    NewFolder(PathBuf, String),
    Rename(PathBuf, String),
    Delete(PathBuf),
}

impl Code {
    pub(super) fn search_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::F) {
            self.folder.open = true;
            self.bottom = Bottom::Search;
        }
        if kc(Modifiers::COMMAND, Key::H) {
            let q = self.find.as_ref().map(|f| f.q.clone()).unwrap_or_default();
            self.find = Some(FindBar { q, replacing: true, line_mode: false });
        }
    }

    pub(super) fn step_find(&mut self, back: bool) {
        let Some(fb) = self.find.clone() else { return };
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let hits = find_all(&d.text, &fb.q);
        if hits.is_empty() {
            return;
        }
        let at = d.cursor;
        let pick = if back {
            hits.iter().rev().find(|h| h.0 < at.saturating_sub(1)).or(hits.last())
        } else {
            hits.iter().find(|h| h.0 > at).or(hits.first())
        };
        if let Some(&(a, b)) = pick {
            d.select = Some((a, b));
            d.cursor = a;
            let (l, c) = crate::ui::code::text::line_col(&d.text, a);
            d.goto = Some((l, c));
            d.select = Some((a, b));
        }
    }

    pub(super) fn find_bar(&mut self, ui: &mut egui::Ui) {
        let Some(mut fb) = self.find.clone() else { return };
        let mut close = false;
        let mut next: Option<bool> = None;
        let mut replace_one = false;
        let mut replace_every = false;
        let count = self.docs.get(self.cur).map(|d| find_all(&d.text, &fb.q).len()).unwrap_or(0);
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut fb.q.text)
                    .desired_width(240.0)
                    .id(egui::Id::new("code_find_bar"))
                    .hint_text(if fb.line_mode { ":line" } else { "Find" }),
            );
            if !r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                next = Some(ui.input(|i| i.modifiers.shift));
                r.request_focus();
            }
            ui.toggle_value(&mut fb.q.case, "Aa").on_hover_text("Match case");
            ui.toggle_value(&mut fb.q.word, "W").on_hover_text("Whole word");
            ui.toggle_value(&mut fb.q.regex, ".*").on_hover_text("Regular expression");
            if fb.q.regex && pattern(&fb.q).is_err() && !fb.q.text.is_empty() {
                ui.label(RichText::new("bad pattern").color(theme::DANGER));
            } else if !fb.q.text.is_empty() && !fb.line_mode {
                ui.label(RichText::new(format!("{count}")).color(theme::BONE3));
            }
            if ui.button("↑").on_hover_text("Shift+Enter or Shift+F3").clicked() {
                next = Some(true);
            }
            if ui.button("↓").on_hover_text("Enter or F3").clicked() {
                next = Some(false);
            }
            if theme::quiet_button(ui, "Replace", "Ctrl+H").clicked() {
                fb.replacing = !fb.replacing;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) || theme::quiet_button(ui, "x", "Esc").clicked() {
                close = true;
            }
        });
        if fb.replacing {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut fb.q.with).desired_width(240.0).hint_text("Replace with"));
                if ui.button("Replace").clicked() {
                    replace_one = true;
                }
                if ui.button("Replace all").clicked() {
                    replace_every = true;
                }
            });
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3)) {
            next = Some(false);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F3)) {
            next = Some(true);
        }
        fb.line_mode = fb.q.text.starts_with(':');
        self.find = Some(fb.clone());
        if let Some(back) = next {
            if let Some(line) = fb.q.text.strip_prefix(':').and_then(|n| n.trim().parse::<usize>().ok()) {
                if let Some(d) = self.docs.get_mut(self.cur) {
                    d.goto = Some((line.saturating_sub(1), 0));
                }
                close = true;
            } else {
                self.step_find(back);
            }
        }
        if replace_one {
            if let Some(d) = self.docs.get_mut(self.cur) {
                let hits = find_all(&d.text, &fb.q);
                if let Some(&(a, b)) = hits.iter().find(|h| h.0 >= d.cursor).or(hits.first()) {
                    let piece: String = d.text.chars().skip(a).take(b - a).collect();
                    let one = Query { text: piece.clone(), ..fb.q.clone() };
                    let with = if fb.q.regex {
                        pattern(&fb.q).map(|re| re.replace(&piece, fb.q.with.as_str()).into_owned()).unwrap_or_default()
                    } else {
                        fb.q.with.clone()
                    };
                    let _ = one;
                    crate::ui::code::text::splice(&mut d.text, a, b, &with);
                    d.cursor = a + with.chars().count();
                }
            }
            self.step_find(false);
        }
        if replace_every {
            if let Some(d) = self.docs.get_mut(self.cur) {
                let (t, n) = replace_all(&d.text, &fb.q);
                d.text = t;
                self.output.push(format!("Replaced {n}"));
            }
        }
        if close {
            self.find = None;
        }
    }

    pub(super) fn folder_search_ui(&mut self, ui: &mut egui::Ui) {
        let mut go = false;
        let mut replace = false;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.folder.q.text).desired_width(260.0).hint_text("Find in folder"));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                go = true;
            }
            ui.toggle_value(&mut self.folder.q.case, "Aa").on_hover_text("Match case");
            ui.toggle_value(&mut self.folder.q.word, "W").on_hover_text("Whole word");
            ui.toggle_value(&mut self.folder.q.regex, ".*").on_hover_text("Regular expression");
            ui.add(egui::TextEdit::singleline(&mut self.folder.q.with).desired_width(200.0).hint_text("Replace with"));
            if ui.button("Find").clicked() {
                go = true;
            }
            if ui.add_enabled(!self.folder.rows.is_empty(), egui::Button::new("Replace in all files")).clicked() {
                replace = true;
            }
            if !self.folder.note.is_empty() {
                ui.label(RichText::new(&self.folder.note).color(theme::BONE3));
            }
        });
        if go {
            if let Err(e) = pattern(&self.folder.q) {
                self.folder.note = e.lines().last().unwrap_or("bad pattern").to_string();
            } else {
                let files = self.all_files();
                self.folder.rows = search_files(&files, &self.folder.q, 2000);
                self.folder.note = format!("{} lines", self.folder.rows.len());
            }
        }
        if replace {
            let mut files: Vec<PathBuf> = self.folder.rows.iter().map(|r| r.file.clone()).collect();
            files.dedup();
            let mut changed = 0;
            for f in files {
                if let Some(d) = self.docs.iter_mut().find(|d| d.path == f) {
                    let (t, n) = replace_all(&d.text, &self.folder.q);
                    if n > 0 {
                        d.text = t;
                        changed += n;
                    }
                } else if let Ok(text) = std::fs::read_to_string(&f) {
                    let (t, n) = replace_all(&text, &self.folder.q);
                    if n > 0 && crate::project::write_bytes_atomic(&f, t.as_bytes()).is_ok() {
                        changed += n;
                    }
                }
            }
            self.folder.note = format!("Replaced {changed}");
            self.folder.rows.clear();
        }
        let root = self.root.clone().unwrap_or_default();
        let mut jump: Option<(PathBuf, usize, usize)> = None;
        egui::ScrollArea::vertical().id_salt("code_folder_search").auto_shrink([false, false]).show(ui, |ui| {
            for r in &self.folder.rows {
                let label = format!("{}:{}  {}", tree::relative(&root, &r.file), r.line + 1, r.text);
                if ui
                    .add(egui::Label::new(RichText::new(label).size(12.0).color(theme::BONE2)).sense(egui::Sense::click()).truncate())
                    .clicked()
                {
                    jump = Some((r.file.clone(), r.line, r.col));
                }
            }
        });
        if let Some((f, l, c)) = jump {
            self.open_file(&f, Some((l, c)));
        }
    }

    pub(super) fn tree_action(&mut self, ctx: &egui::Context, path: &Path, dir: bool, id: &str) {
        let folder = if dir { path.to_path_buf() } else { path.parent().map(Path::to_path_buf).unwrap_or_default() };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.file_ask = match id {
            "new_file" => Some(FileAsk::NewFile(folder, String::new())),
            "new_folder" => Some(FileAsk::NewFolder(folder, String::new())),
            "rename" => Some(FileAsk::Rename(path.to_path_buf(), name)),
            "delete" => Some(FileAsk::Delete(path.to_path_buf())),
            "copy_path" => {
                ctx.copy_text(path.display().to_string());
                None
            }
            _ => None,
        };
    }

    pub(super) fn file_window(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.file_ask.clone() else { return };
        let mut ok = false;
        let mut close = false;
        let title = match &ask {
            FileAsk::NewFile(..) => "New file",
            FileAsk::NewFolder(..) => "New folder",
            FileAsk::Rename(..) => "Rename",
            FileAsk::Delete(..) => "Delete",
        };
        egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(ctx, |ui| {
            theme::dialog_look(ui);
            match &mut ask {
                FileAsk::NewFile(_, name) | FileAsk::NewFolder(_, name) | FileAsk::Rename(_, name) => {
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(280.0));
                    r.request_focus();
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        ok = valid_name(name);
                    }
                }
                FileAsk::Delete(p) => {
                    ui.label(format!("Delete {} for good?", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                }
            }
            ui.horizontal(|ui| {
                let label = if matches!(ask, FileAsk::Delete(_)) { theme::danger("Delete") } else { RichText::new("OK") };
                if ui.button(label).clicked() {
                    ok = match &ask {
                        FileAsk::NewFile(_, n) | FileAsk::NewFolder(_, n) | FileAsk::Rename(_, n) => valid_name(n),
                        FileAsk::Delete(_) => true,
                    };
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
            });
        });
        if ok {
            let result: Result<(), String> = match &ask {
                FileAsk::NewFile(dir, name) => {
                    let p = dir.join(name.trim());
                    if p.exists() {
                        Err("That name is taken".into())
                    } else {
                        let root = self.root.clone().unwrap_or_default();
                        std::fs::write(&p, template_for(&root, &p)).map_err(|e| e.to_string()).map(|_| {
                            self.open_file(&p, None);
                        })
                    }
                }
                FileAsk::NewFolder(dir, name) => std::fs::create_dir_all(dir.join(name.trim())).map_err(|e| e.to_string()),
                FileAsk::Rename(p, name) => {
                    let to = p.with_file_name(name.trim());
                    if to.exists() {
                        Err("That name is taken".into())
                    } else {
                        std::fs::rename(p, &to).map_err(|e| e.to_string()).map(|_| {
                            for d in &mut self.docs {
                                if let Ok(rest) = d.path.strip_prefix(p) {
                                    d.path = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
                                }
                            }
                        })
                    }
                }
                FileAsk::Delete(p) => {
                    let gone = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                    gone.map_err(|e| e.to_string()).map(|_| self.docs.retain(|d| !d.path.starts_with(p)))
                }
            };
            match result {
                Ok(()) => close = true,
                Err(e) => self.output.push(e),
            }
            self.cur = self.cur.min(self.docs.len().saturating_sub(1));
            self.refresh_tree();
        }
        self.file_ask = if close { None } else { Some(ask) };
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/code/search_tests.rs"]
mod tests;
