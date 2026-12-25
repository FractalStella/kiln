//! Renaming a name in a script: only in its function, in its script, or in every script and scene of the game.

use super::super::Code;
use crate::gdscript::ide;
use crate::gdscript::project::{self, res_path, runs_as};
use crate::modules::scripting::{Renamed, ToForge};
use crate::project::refs;
use crate::ui::code::text::line_col;
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, RichText};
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
        // For the scripts that "In every script" lists; a longer list scrolls.
        let room = if ask.local.is_none() { 4.0 * theme::ROW_H } else { 0.0 };
        let answer = Dialog::new(format!("Rename {}", ask.old)).main("Rename").room(room).show(ctx, |ui, buttons| {
            ui.add(theme::kit::TextEdit::singleline(&mut ask.new).hint_text("New name").desired_width(f32::INFINITY));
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
            buttons.off_when(!valid, "Type a new name: letters, digits and _");
        });
        if answer == Answer::Main {
            self.rename_name(&ask);
        } else if answer.waiting() {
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
            ui.label(muted(crate::util::text::pl(format!("and {} more script(s)", others.len() - SHOWN_FILES))));
        }
        ui.label(muted("Changes these scripts and the scenes at once. To undo it, rename it back".into()));
    }

    fn rename_name(&mut self, ask: &RenameAsk) {
        let Some(i) = self.docs.iter().position(|d| d.path == ask.file) else { return };
        let (old, new) = (ask.old.as_str(), ask.new.as_str());
        let text = self.docs[i].text.clone();
        if let Some(line) = ask.local {
            let range = ide::function_range(&text, project::style_of(&ask.file, &text), line);
            if let Err(e) = self.give_text(i, renamed(&ask.file, &text, old, new, range)) {
                self.say(format!("Nothing was renamed: {e}"));
            }
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let mut files = vec![ask.file.clone()];
        if ask.everywhere {
            files.extend(self.others_with(&ask.file, old));
        }
        let mut exported_by = vec![];
        let mut left = vec![];
        for file in files {
            let Some(before) =
                self.docs.iter().find(|d| d.path == file).map(|d| d.text.clone()).or_else(|| std::fs::read_to_string(&file).ok())
            else {
                continue;
            };
            if let Err(e) = self.write_renamed(&file, renamed(&file, &before, old, new, None)) {
                if file == ask.file {
                    // Its own script comes first: the others and the scenes keep the name it has.
                    self.say(format!("Nothing was renamed: {e:#}"));
                    return;
                }
                self.output.push(format!("{old} was not renamed in {}: {e:#}", file.display()));
                self.show_panel(super::super::docks::OUTPUT);
                left.push(super::super::tree::relative(&root, &file));
                continue;
            }
            if refs::exports_var(&before, old) {
                exported_by.push(res_path(&root, &runs_as(&file)));
            }
        }
        let script = (!ask.everywhere).then(|| res_path(&root, &runs_as(&ask.file)));
        let values = if exported_by.is_empty() { 0 } else { refs::rename_property_in_scenes(&root, &exported_by, old, new) };
        let connections = match &script {
            Some(script) => refs::rename_method_for_script(&root, script, old, new),
            None => refs::rename_method_in_scenes(&root, old, new),
        };
        self.tell_forge(ToForge::Renamed(Renamed { old: old.into(), new: new.into(), script, exported_by }));
        let scenes = values.max(connections);
        let also = if scenes > 0 { format!(", and in {scenes} scene(s)") } else { String::new() };
        let but = match left.as_slice() {
            [] => String::new(),
            [file] => format!(", but not in {file}"),
            files => crate::util::text::pl(format!(", but not in {} file(s) (see Output)", files.len())),
        };
        self.say(format!("Renamed {old} to {new}{also}{but}"));
    }

    /// Through the open document when there is one, so its undo and history keep the old text.
    fn write_renamed(&mut self, file: &Path, text: String) -> anyhow::Result<()> {
        let Some(i) = self.docs.iter().position(|d| d.path == file) else { return self.write_closed(file, text) };
        self.give_text(i, text)?;
        self.save(i)
    }

    /// Changes a file that has no tab: its old text is kept, and Forge hears of it.
    pub(in super::super) fn write_closed(&mut self, file: &Path, text: String) -> anyhow::Result<()> {
        if let Some(why) = self.locked_because(file) {
            anyhow::bail!(why);
        }
        let (before, form) = super::super::disk::read(file)?;
        anyhow::ensure!(!form.lossy, super::super::disk::NOT_UTF8);
        super::super::history::keep(file, &before);
        let text = text.replace("\r\n", "\n");
        crate::util::files::save_file(file, super::super::disk::encode(&text, form))?;
        self.script_written(file.to_path_buf(), before, text);
        Ok(())
    }
}

fn is_name(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit()) && !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/code/tabs/code/godot/rename_tests.rs"]
mod tests;
