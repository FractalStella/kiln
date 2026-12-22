use super::Code;
use crate::ui::code::external;
use crate::ui::code::text::line_col;
use crate::ui::code::widget::Lang;
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct NavUi {
    pub back: Vec<(PathBuf, usize)>,
    pub fwd: Vec<(PathBuf, usize)>,
    pub replaying: bool,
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

pub fn write_editorconfig(root: &Path) -> anyhow::Result<bool> {
    let path = root.join(".editorconfig");
    if path.exists() {
        let old = std::fs::read_to_string(&path)?;
        if old.contains("IDE0090") {
            return Ok(false);
        }
        let extra = MODERN_CSHARP.trim_start_matches("root = true\n\n");
        std::fs::write(&path, format!("{}\n\n{extra}", old.trim_end()))?;
    } else {
        std::fs::write(&path, MODERN_CSHARP)?;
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

    pub(super) fn nav_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::ALT, Key::ArrowLeft) {
            self.step_history(true);
        }
        if kc(Modifiers::ALT, Key::ArrowRight) {
            self.step_history(false);
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::O) {
            self.ide.open_symbols(false);
        }
        if kc(Modifiers::COMMAND, Key::T) {
            self.ide.open_symbols(true);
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
    }

    pub(super) fn editor_menu(&mut self, ui: &mut egui::Ui) {
        fn entry(ui: &mut egui::Ui, pick: &mut Option<&'static str>, id: &'static str, label: &str, keys: &str, on: bool) {
            let glyph = match id {
                "def" | "peek" | "symbols" => "open",
                "impl" | "base" | "derived" => "layers",
                "refs" => "search",
                "calls" => "linked",
                "fixes" => "sparkle",
                "rename" => "pen",
                "usings" | "format" => "text",
                "bp" | "bp_if" => "stop",
                "mark" | "mark_next" | "mark_back" => "star",
                "tabs" | "spaces" | "trim" => "text",
                "runto" => "play",
                "cut" | "copy" | "paste" => "duplicate",
                "fold_toggle" | "fold_all" => "minus",
                "unfold_all" => "plus",
                "diff" | "blame" | "history" => "git",
                _ => "menu",
            };
            if crate::ui::menu::item_if(ui, on, glyph, &format!("{label}  {keys}")).clicked() {
                *pick = Some(id);
                ui.close();
            }
        }
        let script = self.script_here();
        let served = self.cs_active();
        let cs = served || script;
        let csharp = self.docs.get(self.cur).is_some_and(|d| d.lang() == Lang::Cs);
        let debugging = self.dbg.session.is_some();
        let has_bp = self.docs.get(self.cur).is_some_and(|d| {
            let (l, _) = line_col(&d.text, d.cursor);
            d.breakpoints.contains(&(l as u32))
        });
        let mut pick: Option<&'static str> = None;
        ui.set_min_width(280.0);
        entry(ui, &mut pick, "def", "Go To Definition", "F12", cs);
        entry(ui, &mut pick, "impl", "Go To Implementation", "Ctrl+F12", cs);
        entry(ui, &mut pick, "peek", "Peek Definition", "Alt+F12", served);
        entry(ui, &mut pick, "base", "Go To Base", "", served);
        entry(ui, &mut pick, "derived", "Go To Derived Types", "", served);
        entry(ui, &mut pick, "refs", "Find All References", "Shift+F12", cs);
        entry(ui, &mut pick, "calls", "View Call Hierarchy", "Ctrl+Shift+H", cs);
        ui.separator();
        entry(ui, &mut pick, "fixes", "Quick Actions and Refactorings...", "Ctrl+.", served);
        entry(ui, &mut pick, "rename", "Rename...", "F2", cs);
        entry(ui, &mut pick, "usings", "Remove and Sort Usings", "", csharp);
        entry(ui, &mut pick, "format", "Format Document", "Alt+Shift+F", cs);
        if script {
            self.script_menu(ui);
        }
        ui.separator();
        crate::ui::menu::sub(ui, "record", "Breakpoint", |ui| {
            entry(ui, &mut pick, "bp", if has_bp { "Delete Breakpoint" } else { "Insert Breakpoint" }, "F9", true);
            entry(ui, &mut pick, "bp_if", "Conditions...", "", true);
        });
        entry(ui, &mut pick, "runto", "Run To Cursor", "Ctrl+F10", debugging);
        ui.separator();
        entry(ui, &mut pick, "cut", "Cut", "Ctrl+X", true);
        entry(ui, &mut pick, "copy", "Copy", "Ctrl+C", true);
        entry(ui, &mut pick, "paste", "Paste", "Ctrl+V", true);
        ui.separator();
        crate::ui::menu::sub(ui, "rows", "Outlining", |ui| {
            entry(ui, &mut pick, "fold_toggle", "Toggle Outlining Expansion", "", true);
            entry(ui, &mut pick, "fold_all", "Collapse to Definitions", "", true);
            entry(ui, &mut pick, "unfold_all", "Expand All Outlining", "", true);
        });
        crate::ui::menu::sub(ui, "text", "Whitespace", |ui| {
            entry(ui, &mut pick, "tabs", "Indent with Tabs", "", true);
            entry(ui, &mut pick, "spaces", "Indent with Spaces", "", true);
            entry(ui, &mut pick, "trim", "Trim Spaces at Line Ends", "", true);
        });
        crate::ui::menu::sub(ui, "star", "Bookmarks", |ui| {
            entry(ui, &mut pick, "mark", "Mark This Line", "Ctrl+Alt+B", true);
            entry(ui, &mut pick, "mark_next", "Next Bookmark", "Ctrl+B", true);
            entry(ui, &mut pick, "mark_back", "Previous Bookmark", "Ctrl+Shift+B", true);
        });
        crate::ui::menu::sub(ui, "git", "Git", |ui| {
            entry(ui, &mut pick, "diff", "Compare with Last Commit", "", true);
            entry(ui, &mut pick, "blame", "Show Who Changed Each Line", "", true);
            entry(ui, &mut pick, "history", "Earlier Versions of This File", "", true);
        });
        entry(ui, &mut pick, "symbols", "Go To Symbol in File...", "Ctrl+Shift+O", true);
        let outside = !external::choice().command.trim().is_empty();
        entry(ui, &mut pick, "outside", "Open in the External Editor", "", outside);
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
            "usings" => self.organize_usings(),
            "format" => self.format(),
            "tabs" => self.indent_with(true),
            "spaces" => self.indent_with(false),
            "trim" => self.trim_line_ends(),
            "mark" => self.toggle_bookmark(),
            "mark_next" => self.go_bookmark(true),
            "mark_back" => self.go_bookmark(false),
            "outside" => self.open_outside(),
            "symbols" => self.ide.open_symbols(false),
            "runto" => self.run_to_cursor(),
            "bp" | "bp_if" => {
                if let Some(d) = self.docs.get(self.cur) {
                    let (l, _) = line_col(&d.text, d.cursor);
                    if id == "bp" {
                        self.toggled_breakpoint(l as u32);
                    } else {
                        self.edit_breakpoint(l as u32);
                    }
                }
            }
            "cut" | "copy" => self.copy_selection(ui.ctx(), id == "cut"),
            "paste" => {
                if let Some(d) = self.docs.get(self.cur) {
                    ui.ctx().memory_mut(|m| m.request_focus(d.id()));
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            "fold_toggle" => self.fold_toggle(),
            "fold_all" => self.fold_all(true),
            "unfold_all" => self.fold_all(false),
            "diff" => self.show_diff_head(),
            "blame" => self.checks.blame_on = !self.checks.blame_on,
            "history" => {
                self.views.history_for = self.current().map(|d| d.path.clone());
                self.views.history_sel = 0;
            }
            _ => {}
        }
    }

    fn open_outside(&mut self) {
        let Some((path, line)) = self.current().map(|d| (d.path.clone(), line_col(&d.text, d.cursor).0)) else { return };
        if let Err(e) = external::open(&path, line) {
            self.say(format!("{e:#}"));
        }
    }

    fn copy_selection(&mut self, ctx: &egui::Context, cut: bool) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let st = egui::text_edit::TextEditState::load(ctx, d.id()).unwrap_or_default();
        let Some(r) = st.cursor.char_range() else { return };
        let (a, b) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
        let (a, b) = if a == b {
            let (l, _) = line_col(&d.text, a);
            let (s, e) = crate::ui::code::text::line_range(&d.text, l);
            (s, (e + 1).min(d.text.chars().count()))
        } else {
            (a, b)
        };
        let text: String = d.text.chars().skip(a).take(b - a).collect();
        ctx.copy_text(text);
        if cut {
            crate::ui::code::text::splice(&mut d.text, a, b, "");
            d.cursor = a;
            d.select = Some((a, a));
        }
    }

    fn fold_all(&mut self, on: bool) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        if !on {
            d.folds.clear();
            return;
        }
        let lines: Vec<&str> = d.text.split('\n').collect();
        d.folds = (0..lines.len()).filter(|l| crate::ui::code::fold::block_end(&lines, *l).is_some()).collect();
    }

    fn fold_toggle(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let (line, _) = line_col(&d.text, d.cursor);
        let lines: Vec<&str> = d.text.split('\n').collect();
        let header = (0..=line.min(lines.len().saturating_sub(1)))
            .rev()
            .find(|l| crate::ui::code::fold::block_end(&lines, *l).is_some_and(|e| e >= line));
        if let Some(h) = header {
            if !d.folds.remove(&h) {
                d.folds.insert(h);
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
                if let Some(s) = self.ide.servers.get_mut("csharp") {
                    s.recheck();
                }
            }
            Ok(false) => self.output.push(".editorconfig already has the modern C# suggestions".into()),
            Err(e) => self.output.push(format!("Could not write .editorconfig: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/nav/tests.rs"]
mod tests;
