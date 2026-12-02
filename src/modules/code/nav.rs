use super::{Bottom, Code, Row};
use crate::csharp::server::{FileEdits, Spot};
use crate::ui::code::text::{ide_word, line_col};
use crate::ui::code::widget::Lang;
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Peek {
    pub file: PathBuf,
    pub line: usize,
    pub first: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Picker {
    pub project: bool,
    pub query: String,
    pub sel: usize,
    pub asked: Option<String>,
}

#[derive(Default)]
pub struct NavUi {
    pub back: Vec<(PathBuf, usize)>,
    pub fwd: Vec<(PathBuf, usize)>,
    pub replaying: bool,
    pub peek: Option<Peek>,
    pub peek_wanted: bool,
    pub picker: Option<Picker>,
    pub project_syms: Vec<(String, String, Spot)>,
    pub rename_preview: Option<FileEdits>,
}

pub const MODERN_CSHARP: &str = "root = true

[*.cs]
csharp_style_implicit_object_creation_when_type_is_apparent = true:suggestion
dotnet_diagnostic.IDE0090.severity = suggestion
csharp_style_namespace_declarations = file_scoped:suggestion
dotnet_diagnostic.IDE0161.severity = suggestion
csharp_style_prefer_primary_constructors = true:suggestion
dotnet_diagnostic.IDE0290.severity = suggestion
dotnet_style_prefer_collection_expression = when_types_loosely_match:suggestion
dotnet_diagnostic.IDE0028.severity = suggestion
dotnet_diagnostic.IDE0300.severity = suggestion
dotnet_diagnostic.IDE0301.severity = suggestion
dotnet_diagnostic.IDE0302.severity = suggestion
dotnet_diagnostic.IDE0303.severity = suggestion
dotnet_diagnostic.IDE0304.severity = suggestion
dotnet_diagnostic.IDE0305.severity = suggestion
csharp_prefer_simple_using_statement = true:suggestion
dotnet_diagnostic.IDE0063.severity = suggestion
csharp_style_prefer_switch_expression = true:suggestion
dotnet_diagnostic.IDE0066.severity = suggestion
csharp_style_pattern_matching_over_as_with_null_check = true:suggestion
dotnet_diagnostic.IDE0019.severity = suggestion
csharp_style_pattern_matching_over_is_with_cast_check = true:suggestion
dotnet_diagnostic.IDE0020.severity = suggestion
csharp_style_prefer_pattern_matching = true:suggestion
dotnet_diagnostic.IDE0078.severity = suggestion
csharp_style_prefer_range_operator = true:suggestion
dotnet_diagnostic.IDE0057.severity = suggestion
dotnet_style_prefer_compound_assignment = true:suggestion
dotnet_diagnostic.IDE0074.severity = suggestion
dotnet_style_coalesce_expression = true:suggestion
dotnet_diagnostic.IDE0270.severity = suggestion
";

pub fn modern_reason(code: &str) -> Option<&'static str> {
    Some(match code {
        "IDE0090" => "Newer C# can write this shorter: new()",
        "IDE0161" => "Newer C# can drop the namespace braces",
        "IDE0290" => "Newer C# can use a primary constructor here",
        "IDE0028" | "IDE0300" | "IDE0301" | "IDE0302" | "IDE0303" | "IDE0304" | "IDE0305" => "Newer C# can write this list as [ ... ]",
        "IDE0063" => "Newer C# can use a using line without braces",
        "IDE0066" => "Newer C# can make this a switch expression",
        "IDE0019" | "IDE0020" | "IDE0078" => "Newer C# can check this with a pattern",
        "IDE0057" => "Newer C# can slice with a range like [1..]",
        "IDE0074" => "This can use a compound assignment like +=",
        "IDE0270" => "This null check can be written with ??",
        _ => return None,
    })
}

pub fn write_editorconfig(root: &Path) -> Result<bool, String> {
    let path = root.join(".editorconfig");
    if path.exists() {
        let old = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if old.contains("IDE0090") {
            return Ok(false);
        }
        let extra = MODERN_CSHARP.trim_start_matches("root = true\n\n");
        std::fs::write(&path, format!("{}\n\n{extra}", old.trim_end())).map_err(|e| e.to_string())?;
    } else {
        std::fs::write(&path, MODERN_CSHARP).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

impl Code {
    pub(super) fn record_jump(&mut self) {
        if self.nav.replaying {
            return;
        }
        if let Some(d) = self.docs.get(self.cur) {
            let here = (d.path.clone(), d.cursor);
            if self.nav.back.last() != Some(&here) {
                self.nav.back.push(here);
                if self.nav.back.len() > 100 {
                    self.nav.back.remove(0);
                }
            }
            self.nav.fwd.clear();
        }
    }

    fn step_history(&mut self, back: bool) {
        let target = if back { self.nav.back.pop() } else { self.nav.fwd.pop() };
        let Some((path, cursor)) = target else { return };
        if let Some(d) = self.docs.get(self.cur) {
            let here = (d.path.clone(), d.cursor);
            if back {
                self.nav.fwd.push(here);
            } else {
                self.nav.back.push(here);
            }
        }
        self.nav.replaying = true;
        if self.open_file(&path, None) {
            if let Some(d) = self.docs.get_mut(self.cur) {
                let (l, c) = line_col(&d.text, cursor.min(d.text.chars().count()));
                d.goto = Some((l, c));
            }
        }
        self.nav.replaying = false;
    }

    fn word_here(&self) -> Option<(PathBuf, String, usize, usize, String)> {
        let d = self.docs.get(self.cur)?;
        let (line, col) = line_col(&d.text, d.cursor);
        Some((d.path.clone(), d.text.clone(), line, col, ide_word(&d.text, d.cursor)))
    }

    pub(super) fn go_implementations(&mut self) {
        let Some((path, text, line, col, word)) = self.word_here().filter(|_| self.cs_here().is_some()) else { return };
        if let Some(s) = self.cs_ready() {
            s.sync(&path, &text);
            s.implementations(&path, line, col, &word);
        }
    }

    pub(super) fn go_callers(&mut self) {
        let Some((path, text, line, col, word)) = self.word_here().filter(|_| self.cs_here().is_some()) else { return };
        if let Some(s) = self.cs_ready() {
            s.sync(&path, &text);
            s.callers(&path, line, col, &word);
        }
    }

    pub(super) fn go_types(&mut self, derived: bool) {
        let Some((path, text, line, col, word)) = self.word_here().filter(|_| self.cs_here().is_some()) else { return };
        if let Some(s) = self.cs_ready() {
            s.sync(&path, &text);
            s.types(&path, line, col, &word, derived);
        }
    }

    pub(super) fn peek_definition(&mut self) {
        let Some((path, text, line, col, _)) = self.word_here().filter(|_| self.cs_here().is_some()) else { return };
        if let Some(s) = self.cs_ready() {
            s.sync(&path, &text);
            s.definition(&path, line, col, false);
            self.nav.peek_wanted = true;
        }
    }

    pub(super) fn show_peek(&mut self, spot: &Spot) {
        let text =
            self.docs.iter().find(|d| d.path == spot.file).map(|d| d.text.clone()).or_else(|| std::fs::read_to_string(&spot.file).ok());
        let Some(text) = text else { return };
        let all: Vec<&str> = text.lines().collect();
        let line = spot.line as usize;
        let first = line.saturating_sub(3);
        let lines = all.iter().skip(first).take(14).map(|l| l.to_string()).collect();
        self.nav.peek = Some(Peek { file: spot.file.clone(), line, first, lines });
    }

    pub(super) fn places(&mut self, title: String, spots: Vec<Spot>) {
        if spots.len() == 1 && title.starts_with("Where") && title.ends_with("implemented") {
            let s = &spots[0];
            let (f, l, c) = (s.file.clone(), s.line as usize, s.col as usize);
            self.open_file(&f, Some((l, c)));
            return;
        }
        self.found_title = title;
        self.found = spots
            .iter()
            .map(|s| {
                let text = std::fs::read_to_string(&s.file)
                    .ok()
                    .and_then(|t| t.lines().nth(s.line as usize).map(|l| l.trim().to_string()))
                    .unwrap_or_default();
                Row { file: s.file.clone(), line: s.line as usize, col: s.col as usize, text, warn: false }
            })
            .collect();
        if self.found.is_empty() {
            self.found_title.push_str(": none found");
        }
        self.bottom = Bottom::Found;
    }

    pub(super) fn nav_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::ALT, Key::ArrowLeft) {
            self.step_history(true);
        }
        if kc(Modifiers::ALT, Key::ArrowRight) {
            self.step_history(false);
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::O) {
            self.nav.picker = Some(Picker::default());
        }
        if kc(Modifiers::COMMAND, Key::T) {
            self.nav.picker = Some(Picker { project: true, ..Default::default() });
        }
        if kc(Modifiers::COMMAND, Key::F12) {
            self.go_implementations();
        }
        if kc(Modifiers::ALT, Key::F12) {
            self.peek_definition();
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::H) {
            self.go_callers();
        }
        if self.nav.peek.is_some() && kc(Modifiers::NONE, Key::Escape) {
            self.nav.peek = None;
        }
    }

    pub(super) fn editor_menu(&mut self, ui: &mut egui::Ui) {
        let cs = self.cs_here().is_some();
        let mut pick: Option<&str> = None;
        let mut item = |ui: &mut egui::Ui, id: &'static str, label: &str, keys: &str, on: bool| {
            if ui.add_enabled(on, egui::Button::new(label).shortcut_text(keys)).clicked() {
                pick = Some(id);
                ui.close();
            }
        };
        item(ui, "def", "Go to definition", "F12", cs);
        item(ui, "peek", "Peek definition", "Alt+F12", cs);
        item(ui, "impl", "Go to where it is implemented", "Ctrl+F12", cs);
        item(ui, "refs", "Find where it is used", "Shift+F12", cs);
        item(ui, "calls", "What calls this", "Ctrl+Shift+H", cs);
        item(ui, "base", "What this is based on", "", cs);
        item(ui, "derived", "Types based on this", "", cs);
        ui.separator();
        item(ui, "rename", "Rename", "F2", cs);
        item(ui, "fixes", "Quick fixes", "Ctrl+.", cs);
        item(ui, "format", "Format", "Alt+Shift+F", cs);
        ui.separator();
        item(ui, "symbols", "Symbols in this file", "Ctrl+Shift+O", true);
        item(ui, "runto", "Run to here", "Ctrl+F10", self.dbg.session.is_some());
        item(ui, "bp", "Breakpoint", "F9", true);
        let Some(id) = pick else { return };
        let cursor = self.docs.get(self.cur).map(|d| d.cursor).unwrap_or(0);
        match id {
            "def" => {
                self.record_jump();
                self.go_definition(cursor);
            }
            "peek" => self.peek_definition(),
            "impl" => self.go_implementations(),
            "refs" => self.find_references(),
            "calls" => self.go_callers(),
            "base" => self.go_types(false),
            "derived" => self.go_types(true),
            "rename" => self.start_rename(),
            "fixes" => self.quick_fixes(),
            "format" => self.format(),
            "symbols" => self.nav.picker = Some(Picker::default()),
            "runto" => self.run_to_cursor(),
            "bp" => {
                if let Some(d) = self.docs.get(self.cur) {
                    let (l, _) = line_col(&d.text, d.cursor);
                    self.toggled_breakpoint(l as u32);
                }
            }
            _ => {}
        }
    }

    pub(super) fn nav_popups(&mut self, ctx: &egui::Context, caret: Option<egui::Pos2>) {
        if let (Some(p), Some(at)) = (self.nav.peek.clone(), caret) {
            let mut open = false;
            egui::Area::new(egui::Id::new("code_peek")).order(egui::Order::Foreground).fixed_pos(at + vec2(0.0, 4.0)).show(ctx, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_max_width(640.0);
                    ui.horizontal(|ui| {
                        let name = p.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.label(RichText::new(format!("{name}:{}", p.line + 1)).color(theme::BONE2));
                        if theme::quiet_button(ui, "Open", "Open the file there").clicked() {
                            open = true;
                        }
                    });
                    for (i, l) in p.lines.iter().enumerate() {
                        let here = p.first + i == p.line;
                        ui.label(RichText::new(l).monospace().size(12.0).color(if here { theme::BONE } else { theme::BONE3 }));
                    }
                });
            });
            if open {
                self.nav.peek = None;
                self.record_jump();
                self.open_file(&p.file, Some((p.line, 0)));
            }
        }
        if let Some(mut pk) = self.nav.picker.clone() {
            let items: Vec<(String, String, PathBuf, usize)> = if pk.project {
                if pk.asked.as_deref() != Some(pk.query.as_str()) && !pk.query.trim().is_empty() {
                    let q = pk.query.clone();
                    if let Some(s) = self.cs_ready() {
                        s.symbols(&q);
                    }
                    pk.asked = Some(q);
                }
                self.nav.project_syms.iter().map(|(n, d, s)| (n.clone(), d.clone(), s.file.clone(), s.line as usize)).collect()
            } else {
                self.file_symbols()
                    .into_iter()
                    .filter(|(n, _)| super::tree::fuzzy(&pk.query, n).is_some())
                    .map(|(n, l)| (n, String::new(), PathBuf::new(), l))
                    .collect()
            };
            let mut go: Option<(PathBuf, usize)> = None;
            let mut close = false;
            let title = if pk.project { "Symbols in the project" } else { "Symbols in this file" };
            egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0)).show(
                ctx,
                |ui| {
                    theme::dialog_look(ui);
                    let r = ui.add(egui::TextEdit::singleline(&mut pk.query).desired_width(480.0));
                    r.request_focus();
                    if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                        pk.sel = (pk.sel + 1).min(items.len().saturating_sub(1));
                    }
                    if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                        pk.sel = pk.sel.saturating_sub(1);
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for (i, (name, detail, file, line)) in items.iter().take(80).enumerate() {
                            let text = if detail.is_empty() { name.clone() } else { format!("{name}   {detail}") };
                            if ui.selectable_label(i == pk.sel, text).clicked() || (enter && i == pk.sel) {
                                go = Some((file.clone(), *line));
                            }
                        }
                    });
                },
            );
            if let Some((file, line)) = go {
                self.record_jump();
                if file.as_os_str().is_empty() {
                    if let Some(d) = self.docs.get_mut(self.cur) {
                        d.goto = Some((line, 0));
                    }
                } else {
                    self.open_file(&file, Some((line, 0)));
                }
                close = true;
            }
            self.nav.picker = if close { None } else { Some(pk) };
        }
        if let Some(edits) = self.nav.rename_preview.clone() {
            let mut apply = false;
            let mut close = false;
            let root = self.root.clone().unwrap_or_default();
            egui::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0)).show(
                ctx,
                |ui| {
                    theme::dialog_look(ui);
                    let n: usize = edits.iter().map(|(_, e)| e.len()).sum();
                    ui.label(RichText::new(format!("{n} changes in {} files", edits.len())).color(theme::BONE));
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for (file, list) in &edits {
                            let text = self
                                .docs
                                .iter()
                                .find(|d| &d.path == file)
                                .map(|d| d.text.clone())
                                .or_else(|| std::fs::read_to_string(file).ok())
                                .unwrap_or_default();
                            let lines: Vec<&str> = text.lines().collect();
                            ui.label(RichText::new(super::tree::relative(&root, file)).strong().color(theme::BONE2));
                            for e in list.iter().take(30) {
                                let l = lines.get(e.from.0 as usize).map(|l| l.trim()).unwrap_or("");
                                ui.label(RichText::new(format!("{:>5}  {l}", e.from.0 + 1)).monospace().size(12.0).color(theme::BONE3));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new("Apply").fill(theme::ACTION_FILL)).clicked() {
                            apply = true;
                        }
                        if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            close = true;
                        }
                    });
                },
            );
            if apply {
                let n = self.apply_edits(edits);
                self.output.push(format!("Renamed in {n} file(s)"));
                close = true;
            }
            if close {
                self.nav.rename_preview = None;
            }
        }
    }

    pub(super) fn file_symbols(&self) -> Vec<(String, usize)> {
        let Some(d) = self.docs.get(self.cur) else { return Vec::new() };
        let lang = d.lang();
        if !matches!(lang, Lang::Cs | Lang::Gd | Lang::Kn) {
            return Vec::new();
        }
        let syms = crate::ui::code::outline::symbols_of(&d.text, lang.style(&d.text), lang == Lang::Cs);
        crate::ui::code::outline::marks_from(&syms).into_iter().map(|m| (m.name, m.line)).collect()
    }

    pub(super) fn add_editorconfig(&mut self) {
        let Some(root) = self.root.clone() else { return };
        match write_editorconfig(&root) {
            Ok(true) => {
                self.output.push("Added modern C# suggestions to .editorconfig".into());
                self.refresh_tree();
                if let Some(s) = self.servers.get_mut("csharp") {
                    s.recheck();
                }
            }
            Ok(false) => self.output.push(".editorconfig already has the modern C# suggestions".into()),
            Err(e) => self.output.push(format!("Could not write .editorconfig: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/code/nav_tests.rs"]
mod tests;
