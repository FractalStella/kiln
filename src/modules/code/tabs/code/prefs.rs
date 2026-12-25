use super::Code;
use crate::ui::code::external;
use crate::ui::code::highlight::CODE_THEMES;
use crate::ui::code::text::hash_of;
use crate::ui::code::widget::{CodeDoc, ViewPrefs};
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Auto save waits for a pause this long.
const AUTO_SAVE_AFTER: Duration = Duration::from_millis(1200);

/// What Cancel in Editor settings puts back: the settings and the external editor.
pub(super) type Before = (Settings, external::External);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub font_size: f32,
    pub tab_size: u8,
    pub line_numbers: bool,
    pub auto_indent: bool,
    pub wrap: bool,
    pub theme: u8,
    pub format_on_save: bool,
    pub trim_on_save: bool,
    pub spell_check: bool,
    /// Seconds without typing before the next letters are a new undo step.
    pub undo_pause: f32,
    pub auto_save: bool,
    pub minimap: bool,
    pub guides: bool,
    pub whitespace: bool,
    pub jetbrains_keys: bool,
    pub recent: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            font_size: 13.5,
            tab_size: 4,
            line_numbers: true,
            auto_indent: true,
            wrap: false,
            theme: 0,
            format_on_save: false,
            trim_on_save: false,
            spell_check: true,
            undo_pause: 1.0,
            auto_save: false,
            minimap: true,
            guides: true,
            whitespace: false,
            jetbrains_keys: false,
            recent: Vec::new(),
        }
    }
}

impl Settings {
    pub fn view(&self) -> ViewPrefs {
        ViewPrefs {
            font_size: self.font_size.clamp(8.0, 32.0),
            tab_size: self.tab_size.clamp(1, 8),
            line_numbers: self.line_numbers,
            auto_indent: self.auto_indent,
            wrap: self.wrap,
            theme: self.theme,
            minimap: self.minimap,
            guides: self.guides,
            whitespace: self.whitespace,
        }
    }
}

fn file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::shell::data_dir(false).map(|d| d.join("code").join("settings.json"))
}

pub fn load() -> Settings {
    file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(s: &Settings) {
    if let Some(f) = file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new(".")));
        if let Ok(t) = serde_json::to_string_pretty(s) {
            let _ = std::fs::write(f, t);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Leave {
    /// Close these tabs.
    Close(Vec<PathBuf>),
    /// Open this folder, and then this file in it.
    Folder(PathBuf, Option<PathBuf>),
}

pub struct Palette {
    pub query: String,
    pub sel: usize,
}

impl Code {
    pub(super) fn open_settings(&mut self) {
        if self.settings_before.is_none() {
            self.settings_before = Some((self.settings.clone(), external::choice()));
        }
    }

    /// Editor settings. A change shows at once, and Cancel puts back what there was.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(before) = self.settings_before.clone() else { return };
        let mut s = self.settings.clone();
        let answer = Dialog::new("Editor settings").main("Done").show(ctx, |ui, _| {
            egui::Grid::new("code_settings").num_columns(2).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
                ui.label("Font size");
                ui.add(crate::theme::kit::Slider::new(&mut s.font_size, 9.0..=24.0).step_by(0.5));
                ui.end_row();
                ui.label("Tab size");
                ui.add(crate::theme::kit::Slider::new(&mut s.tab_size, 1..=8));
                ui.end_row();
                ui.label("Undo step").on_hover_text("How long a pause in typing starts a new undo step");
                ui.add(crate::theme::kit::Slider::new(&mut s.undo_pause, 0.2..=5.0).suffix(" s"));
                ui.end_row();
                ui.label("Colours");
                crate::theme::kit::ComboBox::from_id_salt("code_theme")
                    .selected_text(CODE_THEMES[(s.theme as usize).min(CODE_THEMES.len() - 1)])
                    .show_ui(ui, |ui| {
                        for (i, t) in CODE_THEMES.iter().enumerate() {
                            crate::theme::kit::selectable_value(ui, &mut s.theme, i as u8, *t);
                        }
                    });
                ui.end_row();
                ui.label("Keys");
                crate::theme::kit::ComboBox::from_id_salt("code_keys")
                    .selected_text(if s.jetbrains_keys { "JetBrains" } else { "VS Code" })
                    .show_ui(ui, |ui| {
                        crate::theme::kit::selectable_value(ui, &mut s.jetbrains_keys, false, "VS Code");
                        crate::theme::kit::selectable_value(ui, &mut s.jetbrains_keys, true, "JetBrains");
                    });
                ui.end_row();
                for (label, v) in [
                    ("Line numbers", &mut s.line_numbers),
                    ("Indent new lines", &mut s.auto_indent),
                    ("Wrap long lines", &mut s.wrap),
                    ("Minimap", &mut s.minimap),
                    ("Indent guides", &mut s.guides),
                    ("Show spaces and tabs", &mut s.whitespace),
                    ("Check spelling in comments", &mut s.spell_check),
                    ("Format on save", &mut s.format_on_save),
                    ("Trim spaces at line ends on save", &mut s.trim_on_save),
                    ("Save by itself", &mut s.auto_save),
                ] {
                    ui.label(label);
                    crate::theme::kit::checkbox(ui, v, "");
                    ui.end_row();
                }
                ui.label("Open scripts in").on_hover_text("Where Forge opens a script when you double-click it");
                ui.vertical(|ui| self.external_picker(ui));
                ui.end_row();
            });
        });
        if answer == Answer::Cancel {
            s = before.0;
            self.choose_external(before.1);
        }
        if !answer.waiting() {
            self.settings_before = None;
        }
        if s != self.settings {
            self.settings = s;
            self.prefs = self.settings.view();
            save(&self.settings);
        }
    }

    fn external_picker(&mut self, ui: &mut egui::Ui) {
        let mut choice = external::choice();
        let before = choice.clone();
        external::picker(ui, &mut choice);
        if choice.on_open {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut choice.command).desired_width(230.0))
                .on_hover_text("The command, with {file} and {line} in it");
        }
        if choice != before {
            self.choose_external(choice);
        }
    }

    fn choose_external(&mut self, choice: external::External) {
        if choice != external::choice()
            && let Err(e) = external::choose(choice)
        {
            self.say(format!("The choice could not be saved: {e:#}"));
        }
    }

    pub(super) fn auto_save_tick(&mut self, ctx: &egui::Context) {
        if !self.settings.auto_save {
            return;
        }
        let waits = |c: &Code, d: &CodeDoc| d.dirty() && !c.conflicts.contains(&d.path) && !c.save_failed.contains(&d.path);
        let pending: Vec<usize> = (0..self.docs.len()).filter(|i| waits(self, &self.docs[*i])).collect();
        if pending.is_empty() {
            self.typed_at = None;
            return;
        }
        // Every change starts the wait again, so a save comes in a pause and not in the middle of a word.
        let now = hash_of(&pending.iter().map(|i| hash_of(&self.docs[*i].text).to_string()).collect::<String>());
        let since = match self.typed_at {
            Some((then, since)) if then == now => since,
            _ => Instant::now(),
        };
        self.typed_at = Some((now, since));
        if since.elapsed() <= AUTO_SAVE_AFTER {
            ctx.request_repaint_after(Duration::from_millis(300));
            return;
        }
        self.typed_at = None;
        for i in pending {
            if let Err(e) = self.save_as_typed(i, true) {
                let path = self.docs[i].path.clone();
                let words = format!("Auto save stopped for {}: {e}. Ctrl+S tries again", path.display());
                self.output.push(words.clone());
                self.say(words);
                self.save_failed.insert(path);
            }
        }
    }

    pub(super) fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.leave.clone() else { return };
        // The folder that is open already: nothing is left, so nothing closes.
        if matches!(&leave, Leave::Folder(dir, _) if self.root.as_ref() == Some(dir)) {
            self.leave = None;
            return;
        }
        let leaving = |d: &CodeDoc| match &leave {
            Leave::Close(paths) => paths.contains(&d.path),
            Leave::Folder(..) => true,
        };
        let changed: Vec<usize> = (0..self.docs.len()).filter(|i| self.docs[*i].dirty() && leaving(&self.docs[*i])).collect();
        let name = |i: &usize| self.docs[*i].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let names: Vec<String> = changed.iter().map(name).collect();
        // Another folder ends the running program: that is asked about too.
        let stops = matches!(leave, Leave::Folder(..)) && self.running();
        if names.is_empty() && stops {
            let question = "The program that is running will be stopped.";
            let answer = crate::ui::dialog::confirm(ctx, "Open another folder?", question, "Stop and open");
            if answer.waiting() {
                return;
            }
            self.leave = None;
            if answer == Answer::Main {
                self.finish_leave(leave);
            }
            return;
        }
        if names.is_empty() {
            self.leave = None;
            self.finish_leave(leave);
            return;
        }
        let form = Dialog::new("Save changes?").id("code_leave").main("Save").other("Don't save", "The changes are lost");
        let answer = form.show(ctx, |ui, _| {
            ui.label(RichText::new(format!("Not saved yet: {}", names.join(", "))).color(theme::TEXT));
        });
        match answer {
            Answer::Main => {
                for i in changed {
                    if let Err(e) = self.save(i) {
                        self.say(format!("Could not save: {e}"));
                        self.leave = None;
                        return;
                    }
                }
            }
            Answer::Other(_) => {
                for i in changed {
                    let d = &mut self.docs[i];
                    d.text = d.saved.clone();
                }
            }
            Answer::Cancel => {
                self.leave = None;
                return;
            }
            Answer::Waiting => return,
        }
        self.leave = None;
        self.finish_leave(leave);
    }

    fn finish_leave(&mut self, leave: Leave) {
        match leave {
            Leave::Close(paths) => {
                let here = self.current().map(|d| d.path.clone());
                for p in paths {
                    if let Some(i) = self.docs.iter().position(|d| d.path == p) {
                        self.close(i);
                    }
                }
                // Closing tabs before the open one moves it.
                if let Some(i) = here.and_then(|h| self.docs.iter().position(|d| d.path == h)) {
                    self.cur = i;
                }
            }
            Leave::Folder(dir, first) => {
                self.docs.clear();
                self.open_folder(dir);
                if let Some(f) = first {
                    self.open_file(&f, None);
                }
            }
        }
    }

    pub(super) fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.palette.take() else { return };
        let cmds: Vec<(String, String)> = super::Tab::commands(self)
            .into_iter()
            .chain(self.editor_commands())
            .chain(PALETTE_EXTRA.iter().map(|(a, b)| (a.to_string(), b.to_string())))
            .filter(|(_, label)| crate::util::text::fuzzy_score(&p.query, label).is_some())
            .collect();
        let rows: Vec<String> = cmds.iter().map(|(_, label)| label.clone()).collect();
        let words = super::pick::Words { title: "Commands", verb: "Run", hint: "Command", none: "No command has that name" };
        let answer = super::pick::window(ctx, words, &mut p.query, &mut p.sel, &rows);
        match answer {
            Answer::Waiting => self.palette = Some(p),
            Answer::Main => {
                if let Some((id, _)) = cmds.get(p.sel) {
                    super::Tab::run_command(self, id);
                }
            }
            _ => {}
        }
    }

    pub(super) fn jetbrains_keys(&mut self, ctx: &egui::Context) {
        if !self.settings.jetbrains_keys {
            return;
        }
        let kc = |m: Modifiers, k: Key| super::take_key(ctx, m, k);
        let cursor = self.current().map(|d| d.cursor).unwrap_or(0);
        if kc(Modifiers::COMMAND, Key::B) {
            self.go_definition(cursor);
        }
        if kc(Modifiers::COMMAND | Modifiers::ALT, Key::B) {
            self.go_implementations();
        }
        if kc(Modifiers::SHIFT, Key::F6) {
            self.start_rename();
        }
        if kc(Modifiers::COMMAND | Modifiers::ALT, Key::L) {
            self.format();
        }
        if kc(Modifiers::ALT, Key::F7) {
            self.find_references();
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::N) {
            self.quick = Some((String::new(), 0));
        }
        if kc(Modifiers::COMMAND, Key::F12) {
            self.ide.open_symbols(false);
        }
    }
}

/// Code's entries of the shell's File menu: command, icon, label.
pub(super) const FILE_ENTRIES: &[(&str, &str, &str)] = &[
    ("code_open_folder", "open", "Open folder…"),
    ("code_new_project", "plus", "New project…"),
    ("code_save_all", "save", "Save all"),
    ("code_settings", "gear", "Editor settings…"),
];

pub const PALETTE_EXTRA: &[(&str, &str)] = &[
    ("code_settings", "Editor settings"),
    ("code_terminal", "Show the terminal"),
    ("code_search", "Find in every file"),
    ("code_debug", "Start debugging"),
    ("code_run", "Run"),
    ("code_watch", "Run and reload on save (dotnet watch)"),
    ("code_check", "Check everything"),
    ("code_split", "Show the file beside another"),
    ("code_outline", "Show the outline of a file"),
    ("code_diff", "Compare with the last commit"),
    ("code_history", "Earlier versions of this file"),
];

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/prefs/tests.rs"]
mod tests;
