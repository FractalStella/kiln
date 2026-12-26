//! A change to several files at once, such as a rename: every file is saved, with or without a tab, and one Undo takes all of
//! them back.

use super::{Code, CodeDoc, disk, history};
use eframe::egui;
use std::path::{Path, PathBuf};

pub struct Changed {
    pub file: PathBuf,
    pub before: String,
    pub after: String,
}

/// The last change to several files, until one of them changes again.
#[derive(Default)]
pub struct LastChange {
    files: Vec<Changed>,
    /// The file that was open and its text, when the change left it alone.
    beside: Option<(PathBuf, String)>,
    /// It was undone: the next step is Redo.
    undone: bool,
}

impl Code {
    /// Writes a whole file and gives what changed. Through its tab when it has one, so its undo and history keep the old text.
    pub(super) fn change_file(&mut self, file: &Path, text: String) -> anyhow::Result<Changed> {
        let Some(i) = self.docs.iter().position(|d| d.path == file) else { return self.change_closed(file, text) };
        let before = self.docs[i].text.clone();
        self.give_text(i, text)?;
        self.save(i)?;
        Ok(Changed { file: file.to_path_buf(), before, after: self.docs[i].text.clone() })
    }

    /// Changes a file that has no tab: its old text is kept, and Forge hears of it.
    pub(super) fn change_closed(&mut self, file: &Path, text: String) -> anyhow::Result<Changed> {
        if let Some(why) = self.locked_because(file) {
            anyhow::bail!(why);
        }
        let (before, form) = disk::read(file)?;
        anyhow::ensure!(!form.lossy, disk::NOT_UTF8);
        history::keep(file, &before);
        let after = text.replace("\r\n", "\n");
        crate::util::files::save_file(file, disk::encode(&after, form))?;
        self.script_written(file.to_path_buf(), before.clone(), after.clone());
        Ok(Changed { file: file.to_path_buf(), before, after })
    }

    /// These files changed together: one Undo takes them back.
    pub(super) fn changed_together(&mut self, files: Vec<Changed>) {
        let open = self.current().filter(|d| files.iter().all(|f| f.file != d.path));
        let beside = open.map(|d| (d.path.clone(), d.text.clone()));
        self.last_change = LastChange { files, beside, undone: false };
    }

    /// Nothing was written in the open file since the last change to several, so Undo (or Redo) here means that change.
    fn steps_together(&self, redo: bool) -> bool {
        let last = &self.last_change;
        let as_left = |d: &CodeDoc| match last.files.iter().find(|f| f.file == d.path) {
            Some(f) => *if redo { &f.before } else { &f.after } == d.text,
            None => last.beside.as_ref().is_some_and(|(file, text)| *file == d.path && *text == d.text),
        };
        !last.files.is_empty() && last.undone == redo && self.current().is_none_or(as_left)
    }

    /// Undo and Redo in the editor, or with nothing being written in. A search box keeps them for its own text.
    pub(super) fn change_keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() && !self.is_editing(ctx) {
            return;
        }
        if let Some(redo) = crate::ui::keymap::take_undo(ctx, |redo| self.steps_together(redo)) {
            self.step_together(redo);
        }
    }

    /// Takes the last change to several files back, or makes it again. False when Undo here is about something else.
    pub(super) fn step_together(&mut self, redo: bool) -> bool {
        if !self.steps_together(redo) {
            return false;
        }
        let last = std::mem::take(&mut self.last_change);
        let mut left = vec![];
        let mut done = 0;
        for f in &last.files {
            let (from, to) = if redo { (&f.before, &f.after) } else { (&f.after, &f.before) };
            // A file that has changed since then keeps its text.
            let same = self.text_now(&f.file).is_some_and(|text| text.replace("\r\n", "\n") == *from);
            match if same { self.change_file(&f.file, to.clone()) } else { Err(anyhow::anyhow!("it has changed since then")) } {
                Ok(_) => done += 1,
                Err(why) => left.push(format!("{} was left as it is: {why:#}", f.file.display())),
            }
        }
        self.last_change = LastChange { undone: !redo, ..last };
        let what = if redo { "Changed again" } else { "Taken back" };
        let but = if left.is_empty() { "" } else { ", others were left as they are (see Output)" };
        self.output.extend(left);
        self.say(crate::util::text::pl(format!("{what} in {done} file(s){but}")));
        true
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/changes/tests.rs"]
mod tests;
