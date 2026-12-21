//! Renaming a name in a script: only in its function, in its script, or in every script and scene of the game.

use super::super::Code;
use crate::ember::ide;
use crate::ember::project::{self, res_path, runs_as};
use crate::modules::mailbox;
use crate::modules::scripting::{Renamed, ToForge};
use crate::project::refs;
use crate::ui::code::text::line_col;
use crate::ui::theme;
use eframe::egui::{self, Key, RichText};
use std::path::{Path, PathBuf};

/// The rename window lists this many files by name.
const SHOWN_FILES: usize = 8;

pub struct RenameAsk {
    file: PathBuf,
    old: String,
    new: String,
    /// The line it was asked on when the name is a local of the function there.
    local: Option<u32>,
    everywhere: bool,
    /// The other files a rename everywhere changes.
    others: Vec<PathBuf>,
}

/// `text` with every use of `old` renamed, or only the ones in a range of lines.
fn renamed(path: &Path, text: &str, old: &str, new: &str, range: Option<(u32, u32)>) -> String {
    let mut places = ide::references(text, project::style_of(path, text), old, range);
    places.sort_by_key(|p| std::cmp::Reverse((p.0, p.1)));
    let mut lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
    for (line, col, len) in places {
        let (from, to) = (col as usize, (col + len) as usize);
        if let Some(line) = lines.get_mut(line as usize).filter(|l| to <= l.len()) {
            line.splice(from..to, new.chars());
        }
    }
    lines.into_iter().map(String::from_iter).collect::<Vec<_>>().join("\n")
}

impl Code {
    pub(in super::super) fn start_script_rename(&mut self) {
        let (Some(old), Some(d)) = (self.name_here(), self.current()) else { return };
        let (line, _) = line_col(&d.text, d.cursor);
        let local = project::is_local(&d.path, &d.text, &old, line).then_some(line as u32);
        self.godot.rename = Some(RenameAsk { file: d.path.clone(), new: old.clone(), old, local, everywhere: false, others: vec![] });
    }

    pub(in super::super) fn rename_window(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.godot.rename.take() else { return };
        let (mut go, mut close) = (false, false);
        egui::Window::new(format!("Rename {}", ask.old))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                let field = ui.add(theme::kit::TextEdit::singleline(&mut ask.new).hint_text("New name"));
                theme::autofocus(&field);
                if ask.local.is_none() {
                    let everywhere = theme::kit::checkbox(ui, &mut ask.everywhere, "In every script and scene of the game")
                        .on_hover_text("Changes every use of this exact name, also where it belongs to something else");
                    if everywhere.changed() {
                        ask.others = if ask.everywhere { self.others_with(&ask.file, &ask.old) } else { vec![] };
                    }
                }
                if ask.everywhere {
                    self.affected(ui, &ask.others);
                }
                let valid = is_name(&ask.new) && ask.new != ask.old;
                ui.horizontal(|ui| {
                    go = theme::btn_if(ui, valid, "Rename").on_disabled_hover_text("Type a new name: letters, digits and _").clicked()
                        || (valid && ui.input(|i| i.key_pressed(Key::Enter)));
                    close = theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape));
                });
            });
        if go {
            self.rename_name(&ask);
        } else if !close {
            self.godot.rename = Some(ask);
        }
    }

    fn others_with(&self, file: &Path, name: &str) -> Vec<PathBuf> {
        let (Some(root), Some(d)) = (&self.root, self.docs.iter().find(|d| d.path == file)) else { return vec![] };
        let mut files: Vec<PathBuf> = project::references_in_project(root, file, &d.text, name).into_iter().map(|r| r.0).collect();
        files.retain(|f| f != file);
        files.sort();
        files.dedup();
        files
    }

    /// Says what a rename everywhere changes, because Ctrl+Z here undoes one open script at a time.
    fn affected(&self, ui: &mut egui::Ui, others: &[PathBuf]) {
        let root = self.root.clone().unwrap_or_default();
        let muted = |text: String| RichText::new(text).size(theme::text::BODY).color(theme::TEXT_MUTED);
        for file in others.iter().take(SHOWN_FILES) {
            ui.label(muted(super::super::tree::relative(&root, file)));
        }
        if others.len() > SHOWN_FILES {
            ui.label(muted(format!("and {} more scripts", others.len() - SHOWN_FILES)));
        }
        ui.label(muted("Changes these scripts and the scenes at once. To undo it, rename it back".into()));
    }

    fn rename_name(&mut self, ask: &RenameAsk) {
        let Some(i) = self.docs.iter().position(|d| d.path == ask.file) else { return };
        let (old, new) = (ask.old.as_str(), ask.new.as_str());
        let text = self.docs[i].text.clone();
        if let Some(line) = ask.local {
            let range = ide::function_range(&text, project::style_of(&ask.file, &text), line);
            self.docs[i].text = renamed(&ask.file, &text, old, new, range);
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let mut files = vec![ask.file.clone()];
        if ask.everywhere {
            files.extend(self.others_with(&ask.file, old));
        }
        let mut exported_by = vec![];
        for file in files {
            let Some(before) =
                self.docs.iter().find(|d| d.path == file).map(|d| d.text.clone()).or_else(|| std::fs::read_to_string(&file).ok())
            else {
                continue;
            };
            if refs::exports_var(&before, old) {
                exported_by.push(res_path(&root, &runs_as(&file)));
            }
            if let Err(e) = self.write_renamed(&file, renamed(&file, &before, old, new, None)) {
                self.output.push(format!("{} was not renamed: {e:#}", file.display()));
                self.bottom = super::super::Bottom::Output;
            }
        }
        let script = (!ask.everywhere).then(|| res_path(&root, &runs_as(&ask.file)));
        let values = if exported_by.is_empty() { 0 } else { refs::rename_property_in_scenes(&root, &exported_by, old, new) };
        let connections = match &script {
            Some(script) => refs::rename_method_for_script(&root, script, old, new),
            None => refs::rename_method_in_scenes(&root, old, new),
        };
        if self.engine_ready() {
            mailbox::send(ToForge::Renamed(Renamed { old: old.into(), new: new.into(), script, exported_by }));
        }
        let scenes = values.max(connections);
        let also = if scenes > 0 { format!(", and in {scenes} scene(s)") } else { String::new() };
        self.say(format!("Renamed {old} to {new}{also}"));
    }

    /// Through the open document when there is one, so its undo and history keep the old text.
    fn write_renamed(&mut self, file: &Path, text: String) -> anyhow::Result<()> {
        if !self.docs.iter().any(|d| d.path == file) {
            let before = std::fs::read_to_string(file)?;
            super::super::history::keep(file, &before);
            crate::util::files::save_file(file, &text)?;
            if file.extension().is_some_and(|e| e == "kn") {
                project::compile_to_disk(file, &text).map_err(|e| anyhow::anyhow!("line {}: {}", e.line + 1, e.msg))?;
            }
            self.classes_changed();
            if self.engine_ready() {
                mailbox::send(ToForge::Saved { file: file.to_path_buf(), before, after: text });
            }
            return Ok(());
        }
        let Some(i) = self.docs.iter().position(|d| d.path == file) else { return Ok(()) };
        self.docs[i].text = text;
        self.save(i)
    }
}

fn is_name(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit()) && !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/code/tabs/code/godot/rename_tests.rs"]
mod tests;
