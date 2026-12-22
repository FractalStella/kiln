use super::Code;
use crate::ui::code::external;
use crate::ui::code::highlight::CODE_THEMES;
use crate::ui::code::widget::ViewPrefs;
use crate::ui::theme;
use crate::ui::window;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
    Close(usize),
    Folder(PathBuf),
}

pub struct Palette {
    pub query: String,
    pub sel: usize,
}

impl Code {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut s = self.settings.clone();
        let mut open = true;
        window::Window::new("Code settings").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            theme::dialog_look(ui);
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
        if s != self.settings {
            self.settings = s;
            self.prefs = self.settings.view();
            save(&self.settings);
        }
        self.settings_open = open;
    }

    fn external_picker(&mut self, ui: &mut egui::Ui) {
        let mut choice = external::choice();
        let before = choice.clone();
        external::picker(ui, &mut choice);
        if choice.on_open {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut choice.command).desired_width(230.0))
                .on_hover_text("The command, with {file} and {line} in it");
        }
        if choice != before
            && let Err(e) = external::choose(choice)
        {
            self.say(format!("The choice could not be saved: {e:#}"));
        }
    }

    pub(super) fn auto_save_tick(&mut self, ctx: &egui::Context) {
        if !self.settings.auto_save {
            return;
        }
        let dirty = self.docs.iter().any(|d| d.dirty());
        if !dirty {
            self.typed_at = None;
            return;
        }
        let since = *self.typed_at.get_or_insert_with(Instant::now);
        if since.elapsed() > Duration::from_millis(1200) {
            self.typed_at = None;
            self.save_all();
        } else {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    pub(super) fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.leave.clone() else { return };
        let names: Vec<String> = match &leave {
            Leave::Close(i) => self
                .docs
                .get(*i)
                .filter(|d| d.dirty())
                .map(|d| d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                .into_iter()
                .collect(),
            Leave::Folder(_) => self
                .docs
                .iter()
                .filter(|d| d.dirty())
                .map(|d| d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                .collect(),
        };
        if names.is_empty() {
            self.leave = None;
            self.finish_leave(leave);
            return;
        }
        let mut choice: Option<u8> = None;
        window::Window::new("Unsaved changes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(
            ctx,
            |ui| {
                theme::dialog_look(ui);
                ui.label(RichText::new(names.join(", ")).color(theme::TEXT));
                ui.horizontal(|ui| {
                    if ui.add(crate::theme::kit::Button::new("Save").fill(theme::ACCENT_FILL)).clicked() {
                        choice = Some(0);
                    }
                    if crate::theme::btn_any(ui, theme::danger("Don't save")).clicked() {
                        choice = Some(1);
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        choice = Some(2);
                    }
                });
            },
        );
        match choice {
            Some(0) => {
                match &leave {
                    Leave::Close(i) => {
                        if let Err(e) = self.save(*i) {
                            self.output.push(format!("Could not save: {e}"));
                            self.leave = None;
                            return;
                        }
                    }
                    Leave::Folder(_) => self.save_all(),
                }
                self.leave = None;
                self.finish_leave(leave);
            }
            Some(1) => {
                if let Leave::Folder(_) = &leave {
                    for d in &mut self.docs {
                        d.text = d.saved.clone();
                    }
                }
                if let Leave::Close(i) = &leave {
                    if let Some(d) = self.docs.get_mut(*i) {
                        d.text = d.saved.clone();
                    }
                }
                self.leave = None;
                self.finish_leave(leave);
            }
            Some(_) => self.leave = None,
            None => {}
        }
    }

    fn finish_leave(&mut self, leave: Leave) {
        match leave {
            Leave::Close(i) => self.close(i),
            Leave::Folder(dir) => {
                self.docs.clear();
                self.open_folder(dir);
            }
        }
    }

    pub(super) fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.palette.take() else { return };
        let cmds: Vec<(String, String)> = super::Tab::commands(self)
            .into_iter()
            .chain(PALETTE_EXTRA.iter().map(|(a, b)| (a.to_string(), b.to_string())))
            .filter(|(_, label)| crate::util::text::fuzzy_score(&p.query, label).is_some())
            .collect();
        let mut run: Option<String> = None;
        let mut close = false;
        window::Window::new("Commands")
            .default_height(crate::theme::size::CARD_H)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut p.query).desired_width(480.0).hint_text("Command"));
                r.request_focus();
                if r.changed() {
                    p.sel = 0;
                }
                let before = if r.changed() { usize::MAX } else { p.sel };
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    p.sel = (p.sel + 1).min(cmds.len().saturating_sub(1));
                }
                if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                    p.sel = p.sel.saturating_sub(1);
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (i, (id, label)) in cmds.iter().enumerate() {
                        let row = crate::theme::kit::selectable_label(ui, i == p.sel, label);
                        if i == p.sel && p.sel != before {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() || (enter && i == p.sel) {
                            run = Some(id.clone());
                        }
                    }
                });
            });
        if let Some(id) = run {
            super::Tab::run_command(self, &id);
            close = true;
        }
        if !close {
            p.sel = p.sel.min(cmds.len().saturating_sub(1));
            self.palette = Some(p);
        }
    }

    pub(super) fn jetbrains_keys(&mut self, ctx: &egui::Context) {
        if !self.settings.jetbrains_keys {
            return;
        }
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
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

pub const PALETTE_EXTRA: &[(&str, &str)] = &[
    ("code_settings", "Code settings"),
    ("code_terminal", "Show the terminal"),
    ("code_search", "Find in folder"),
    ("code_debug", "Start debugging"),
    ("code_run", "Run"),
    ("code_watch", "Run and reload on save (dotnet watch)"),
    ("code_check", "Check everything"),
    ("code_split", "Show the file beside another"),
    ("code_outline", "Show or hide the outline of a script"),
    ("code_diff", "Compare with the last commit"),
    ("code_history", "Earlier versions of this file"),
];

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/prefs/tests.rs"]
mod tests;
