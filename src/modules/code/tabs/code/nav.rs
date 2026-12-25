use super::Code;
use crate::ember::ide::Syms;
use crate::modules::Tab;
use crate::ui::code::external;
use crate::ui::code::text::{hash_of, line_col};
use crate::ui::code::widget::Lang;
use crate::ui::menu;
use eframe::egui::{self, Key, Modifiers};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A file, the hash of the text that was read, and what was found in it.
pub(super) type Symbols = ((PathBuf, u64), Arc<Syms>);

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
        crate::util::files::save_file(&path, format!("{}\n\n{extra}", old.trim_end()))?;
    } else {
        crate::util::files::save_file(&path, MODERN_CSHARP)?;
    }
    Ok(true)
}

/// An entry of Code's menus; `Code::editor_action` or `Tab::run_command` does it.
#[derive(Clone, Copy)]
pub(super) struct Entry {
    id: &'static str,
    label: &'static str,
    keys: &'static str,
}

const fn entry(id: &'static str, label: &'static str, keys: &'static str) -> Entry {
    Entry { id, label, keys }
}

const MENU_W: f32 = 280.0;

/// What the right-click menu says about the name under the caret.
const NAMES: [Entry; 4] = [
    entry("def", "Go to definition", "F12"),
    entry("refs", "Find references", "Shift+F12"),
    entry("rename", "Rename…", "F2"),
    entry("fixes", "Quick actions…", "Ctrl+."),
];
const CLIPBOARD: [Entry; 3] = [entry("cut", "Cut", "Ctrl+X"), entry("copy", "Copy", "Ctrl+C"), entry("paste", "Paste", "Ctrl+V")];
const GO_TO: [Entry; 9] = [
    entry("impl", "Implementation", "Ctrl+F12"),
    entry("peek", "Definition, shown here", "Alt+F12"),
    entry("base", "Base type", ""),
    entry("derived", "Derived types", ""),
    entry("calls", "Callers", "Ctrl+Shift+H"),
    entry("docs", "Documentation", "Shift+F1"),
    entry("symbols", "Part of this file…", "Ctrl+Shift+O"),
    entry("mark_next", "Next bookmark", "Ctrl+B"),
    entry("mark_back", "Previous bookmark", "Ctrl+Shift+B"),
];
/// The Edit menu's groups: the whole file, its line starts and ends, what is folded away, and bookmarks.
const EDIT: [&[Entry]; 4] = [
    &[
        entry("format", "Format the file", "Alt+Shift+F"),
        entry("usings", "Remove and sort usings", ""),
        entry("outside", "Open in the external editor", ""),
    ],
    &[entry("tabs", "Indent with tabs", ""), entry("spaces", "Indent with spaces", ""), entry("trim", "Trim spaces at line ends", "")],
    &[
        entry("fold_toggle", "Fold or unfold here", ""),
        entry("fold_all", "Fold everything", ""),
        entry("unfold_all", "Unfold everything", ""),
    ],
    &[entry("mark", "Bookmark this line", "Ctrl+Alt+B")],
];
const DEBUG: [Entry; 4] = [
    entry("bp", "Breakpoint on this line", "F9"),
    entry("bp_if", "Breakpoint conditions…", ""),
    entry("runto", "Run to the caret", "Ctrl+F10"),
    entry("starts", "Stop when this function starts", ""),
];
const GIT: [Entry; 3] = [
    entry("code_diff", "Compare with the last commit", ""),
    entry("code_blame", "Show who changed each line", ""),
    entry("code_history", "Earlier versions of this file", ""),
];

/// Kiln's search has these from the key list, by its names and with the user's keys.
const IN_KEY_LIST: [&str; 12] = ["def", "refs", "rename", "fixes", "impl", "peek", "calls", "docs", "symbols", "format", "bp", "runto"];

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
        let kc = |m: Modifiers, k: Key| super::take_key(ctx, m, k);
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

    /// The right-click menu: the few things done all the time, and the places a name leads to. Everything else about
    /// the text is in the shell's menu (`shell_menus`) and Kiln's search.
    pub(super) fn editor_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(MENU_W);
        self.entries(ui, &NAMES);
        ui.separator();
        self.entries(ui, &CLIPBOARD);
        ui.separator();
        menu::sub(ui, "open", "Go to", |ui| self.entries(ui, &GO_TO));
    }

    /// Code's rows in the shell's Edit menu (`Tab::edit_items`).
    pub(super) fn edit_rows(&mut self, ui: &mut egui::Ui) {
        if self.current().is_none() {
            return;
        }
        for group in &EDIT {
            ui.separator();
            self.entries(ui, group);
        }
    }

    /// Code's menus in the shell's one menu (`Tab::menus`).
    pub(super) fn shell_menus(&mut self, ui: &mut egui::Ui) {
        if self.current().is_none() {
            return;
        }
        menu::named(ui, "bug", "Debug", |ui| self.entries(ui, &DEBUG));
        menu::named(ui, "git", "Git", |ui| self.entries(ui, &GIT));
        if self.script_here() {
            menu::named(ui, "script", "Script", |ui| self.script_submenu(ui));
        }
    }

    fn entries(&mut self, ui: &mut egui::Ui, list: &[Entry]) {
        for e in list {
            // No icons: most of these have none that says more than their name.
            if menu::item_if(ui, self.can(e.id), "", &format!("{}  {}", e.label, e.keys)).clicked() {
                match e.id {
                    "cut" | "copy" => self.copy_selection(ui.ctx(), e.id == "cut"),
                    "paste" => {
                        if let Some(d) = self.docs.get(self.cur) {
                            ui.ctx().memory_mut(|m| m.request_focus(d.id()));
                        }
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    }
                    id => self.run_command(id),
                }
                ui.close();
            }
        }
    }

    /// Whether the entry works on the open file, where the caret is.
    fn can(&self, id: &str) -> bool {
        let script = self.script_here();
        let served = self.cs_active();
        match id {
            "def" | "impl" | "refs" | "calls" | "rename" | "format" => served || script,
            "peek" | "base" | "derived" | "fixes" => served,
            "usings" => self.current().is_some_and(|d| d.lang() == Lang::Cs),
            "docs" | "starts" => script && self.name_here().is_some(),
            "runto" => self.dbg.session.is_some(),
            "outside" => !external::choice().command.trim().is_empty(),
            _ => true,
        }
    }

    /// The menu entries that neither `Tab::commands` nor the key list (`key_lists::CODE`) has.
    pub(super) fn editor_commands(&self) -> Vec<(String, String)> {
        let rest = [&NAMES[..], EDIT[0], EDIT[1], EDIT[2], EDIT[3], &DEBUG, &GIT].concat();
        let go_to = GO_TO.iter().map(|e| (*e, "Go to: "));
        rest.into_iter()
            .map(|e| (e, ""))
            .chain(go_to)
            .filter(|(e, _)| !e.id.starts_with("code_") && !IN_KEY_LIST.contains(&e.id) && self.can(e.id))
            .map(|(e, before)| {
                (e.id.into(), if e.keys.is_empty() { format!("{before}{}", e.label) } else { format!("{before}{} ({})", e.label, e.keys) })
            })
            .collect()
    }

    /// Does what a menu entry says to the open file.
    pub(super) fn editor_action(&mut self, id: &str) {
        let Some((cursor, line)) = self.current().map(|d| (d.cursor, line_col(&d.text, d.cursor).0 as u32)) else { return };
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
            "docs" => self.docs_for_caret(),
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
            "starts" => self.stop_when_it_starts(),
            "bp" => self.toggled_breakpoint(line),
            "bp_if" => self.edit_breakpoint(line, self.caret_at),
            "fold_toggle" => self.fold_toggle(),
            "fold_all" => self.fold_all(true),
            "unfold_all" => self.fold_all(false),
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

    /// The functions and variables of the open file; none for a language Kiln does not read. Read again only when the
    /// text changed, since the bar and the outline ask on every frame.
    pub(super) fn symbols(&self) -> Option<Arc<Syms>> {
        let d = self.current()?;
        let lang = d.lang();
        if !matches!(lang, Lang::Cs | Lang::Gd | Lang::Kn) {
            return None;
        }
        let key = (d.path.clone(), hash_of(&d.text));
        let mut kept = self.symbols.borrow_mut();
        if kept.as_ref().is_none_or(|(k, _)| *k != key) {
            *kept = Some((key, Arc::new(crate::ui::code::outline::symbols_of(&d.text, lang.style(&d.text), lang == Lang::Cs))));
        }
        kept.as_ref().map(|(_, found)| found.clone())
    }

    pub(super) fn file_symbols(&self) -> Vec<(String, usize)> {
        let Some(found) = self.symbols() else { return Vec::new() };
        crate::ui::code::outline::marks_from(&found).into_iter().map(|m| (m.name, m.line)).collect()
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
