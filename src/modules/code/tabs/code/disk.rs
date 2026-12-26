//! Code's files on disk: reading them, saving them back as they were, and noticing what other programs do to them.
use super::{Code, history, preview};
use crate::modules::scripting::{self, ToForge};
use crate::project::refs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Files larger than this are not opened as text.
const MOST_BYTES: usize = 8_000_000;

/// How a file is written, which the text in its tab does not show.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Form {
    /// Its lines end as Windows ends them.
    pub crlf: bool,
    /// It is not UTF-8: saving the text shown would lose letters.
    pub lossy: bool,
}

/// The autosave's entry with the text of the unsaved files.
pub(super) const UNSAVED: &str = "unsaved.json";

/// Why a file with letters that could not all be read is not written.
pub(super) const NOT_UTF8: &str = "this file is not UTF-8, so saving it would lose letters";

/// A file as text with plain line endings, and how to write it back.
pub fn read(path: &Path) -> std::io::Result<(String, Form)> {
    Ok(decode(std::fs::read(path)?))
}

pub fn decode(bytes: Vec<u8>) -> (String, Form) {
    let (text, lossy) = match String::from_utf8(bytes) {
        Ok(text) => (text, false),
        Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), true),
    };
    let windows = text.matches("\r\n").count();
    let crlf = windows > 0 && windows * 2 >= text.matches('\n').count();
    (text.replace("\r\n", "\n"), Form { crlf, lossy })
}

pub fn encode(text: &str, form: Form) -> Vec<u8> {
    if form.crlf { text.replace('\n', "\r\n").into_bytes() } else { text.as_bytes().to_vec() }
}

/// Trims spaces at line ends, but not on the line being typed on.
fn trim_but(text: &str, keep: usize) -> String {
    let lines = text.split('\n').enumerate();
    lines.map(|(i, l)| if i == keep { l } else { l.trim_end_matches([' ', '\t']) }).collect::<Vec<_>>().join("\n")
}

impl Code {
    /// Opens the files whose text was not saved when Kiln stopped, with that text still to be saved.
    pub(super) fn bring_back(&mut self, unsaved: Vec<(PathBuf, String)>) {
        for (path, text) in unsaved {
            if self.root.is_none()
                && let Some(folder) = path.parent()
            {
                self.open_folder(folder.to_path_buf());
            }
            // Its file may be gone since.
            if !self.open_file(&path, None) {
                self.docs.push(crate::ui::code::widget::CodeDoc::new(path, String::new()));
                self.cur = self.docs.len() - 1;
            }
            self.docs[self.cur].text = text;
        }
    }

    /// Opens a text file in a new tab; false when it is not one.
    pub(super) fn read_into_tab(&mut self, path: &Path) -> bool {
        let Ok(bytes) = std::fs::read(path) else { return false };
        if bytes.len() > MOST_BYTES || bytes.iter().take(4096).any(|b| *b == 0) {
            return false;
        }
        let (text, form) = decode(bytes);
        if form.lossy {
            self.say(format!("Read only: {NOT_UTF8}"));
        }
        self.forms.insert(path.to_path_buf(), form);
        self.docs.push(crate::ui::code::widget::CodeDoc::new(path.to_path_buf(), text));
        true
    }

    /// Why the file cannot be edited in its tab, to stand after "Read only: " or "Nothing was renamed: ".
    pub(super) fn locked_because(&self, path: &Path) -> Option<String> {
        self.forms.get(path).filter(|f| f.lossy).map(|_| NOT_UTF8.to_string())
    }
    pub(super) fn read_only(&self, path: &Path) -> bool {
        self.locked_because(path).is_some()
    }

    /// Puts a text Code worked out into an open tab. A tab that cannot be saved is left as it is.
    pub(super) fn give_text(&mut self, i: usize, text: String) -> anyhow::Result<()> {
        let Some(path) = self.docs.get(i).map(|d| d.path.clone()) else { return Ok(()) };
        if let Some(why) = self.locked_because(&path) {
            anyhow::bail!(why);
        }
        self.docs[i].text = text;
        Ok(())
    }

    pub fn save(&mut self, i: usize) -> anyhow::Result<()> {
        self.save_as_typed(i, false)
    }

    /// `by_itself`: a save nobody asked for, which leaves the line being typed on alone.
    pub(super) fn save_as_typed(&mut self, i: usize, by_itself: bool) -> anyhow::Result<()> {
        let Some(path) = self.docs.get(i).map(|d| d.path.clone()) else { return Ok(()) };
        // A picture or an archive has a tab with no text: writing it would empty the file.
        if preview::kind_of(&path).is_some() {
            return Ok(());
        }
        let form = self.forms.get(&path).copied().unwrap_or_default();
        let d = &mut self.docs[i];
        if form.lossy {
            anyhow::ensure!(!d.dirty(), NOT_UTF8);
            return Ok(());
        }
        if self.settings.trim_on_save && d.lang().is_code() {
            d.text = if by_itself {
                trim_but(&d.text, crate::ui::code::text::line_col(&d.text, d.cursor).0)
            } else {
                crate::ui::code::text::trim_lines(&d.text)
            };
        }
        if d.text == d.saved && path.exists() {
            self.conflicts.remove(&path);
            return Ok(());
        }
        // Another program changed the file since it was read: its version is kept too, so nothing is lost.
        let outside = read(&path).ok().map(|(t, _)| t).filter(|t| *t != d.saved && *t != d.text);
        if let Some(outside) = &outside {
            history::keep(&path, outside);
        }
        if d.saved != d.text {
            history::keep(&path, &d.saved);
        }
        crate::util::files::save_file(&path, encode(&d.text, form))?;
        let before = std::mem::replace(&mut d.saved, d.text.clone());
        self.conflicts.remove(&path);
        self.save_failed.remove(&path);
        if outside.is_some() {
            self.say("Another program had changed this file. Its version is under Git, Earlier versions of this file");
        }
        if let Ok(m) = std::fs::metadata(&path).and_then(|m| m.modified()) {
            self.stamps.insert(path.clone(), m);
        }
        if let Some(s) = self.ide.server_mut(&path) {
            s.saved(&path);
        }
        self.script_saved(i, before);
        self.git_saved(&path);
        if self.tree_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.refresh_tree_later();
        }
        Ok(())
    }

    pub fn watch_disk(&mut self) {
        if self.stamp_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.stamp_at = Some(Instant::now());
        for i in 0..self.docs.len() {
            let path = self.docs[i].path.clone();
            let picture = preview::kind_of(&path).is_some();
            let Ok(now) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                if self.stamps.remove(&path).is_some() && !path.exists() && !picture {
                    // Gone: the tab is the only copy left, so it counts as unsaved.
                    if !self.docs[i].dirty() {
                        self.gone_clean.insert(path.clone(), self.docs[i].text.clone());
                    }
                    self.docs[i].saved = String::new();
                    self.conflicts.insert(path);
                }
                continue;
            };
            let old = self.stamps.insert(path.clone(), now);
            // A file that came back after being deleted is read again.
            let back = old.is_none() && self.conflicts.contains(&path);
            if !back && old.is_none_or(|old| old == now) {
                continue;
            }
            if picture {
                self.previews.remove(&path);
                continue;
            }
            self.classes_changed();
            let Ok((text, form)) = read(&path) else { continue };
            self.forms.insert(path.clone(), form);
            let d = &mut self.docs[i];
            if self.gone_clean.remove(&path).is_some_and(|t| back && t == d.text) {
                d.cursor = d.cursor.min(text.chars().count());
                d.text = text.clone();
                d.saved = text;
                self.conflicts.remove(&path);
                continue;
            }
            if text == d.saved || text == d.text {
                d.saved = text;
                if !d.dirty() {
                    self.conflicts.remove(&path);
                }
                continue;
            }
            if d.dirty() {
                history::keep(&path, &text);
                d.saved = text;
                self.output.push(format!("{} changed outside Code; your edits here are kept", path.display()));
                self.conflicts.insert(path);
            } else {
                d.cursor = d.cursor.min(text.chars().count());
                d.text = text.clone();
                d.saved = text;
            }
        }
    }

    /// Over an open file that was changed or deleted outside while it had edits here: which one stays.
    pub(super) fn conflict_bar(&mut self, ui: &mut eframe::egui::Ui) {
        let Some(path) = self.current().map(|d| d.path.clone()).filter(|p| self.conflicts.contains(p)) else { return };
        let gone = !path.exists();
        let (mut mine, mut theirs, mut close) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            let words = if gone { "Deleted outside Code." } else { "Changed outside Code, and you have edits here." };
            ui.label(eframe::egui::RichText::new(words).color(crate::ui::theme::DANGER));
            if gone {
                mine = crate::ui::theme::quiet_button(ui, "Write it again", "Put the file back with the text here").clicked();
                close = crate::ui::theme::quiet_button(ui, "Close the tab", "Let it stay deleted").clicked();
            } else {
                mine = crate::ui::theme::quiet_button(ui, "Keep mine", "Write your text over the file").clicked();
                theirs = crate::ui::theme::quiet_button(ui, "Load the file", "Drop your edits; Ctrl+Z brings them back").clicked();
            }
        });
        if mine {
            self.save_or_tell(self.cur);
        }
        if let Some(d) = self.docs.get_mut(self.cur) {
            if theirs {
                d.text = d.saved.clone();
                d.cursor = d.cursor.min(d.text.chars().count());
                self.conflicts.remove(&path);
            } else if close {
                self.conflicts.remove(&path);
                self.close(self.cur);
            }
        }
    }

    /// Follows a file or folder that Code or Forge moved or deleted.
    pub(super) fn file_moved(&mut self, from: &Path, to: Option<&Path>) {
        let Some(to) = to else {
            // Text not saved yet stays open, so deleting a file never loses it.
            let gone = |d: &crate::ui::code::widget::CodeDoc| d.path.starts_with(from) && !d.dirty();
            while let Some(i) = self.docs.iter().position(gone) {
                self.close(i);
            }
            self.dbg.bps.retain(|p, _| !p.starts_with(from));
            self.pinned.retain(|p| !p.starts_with(from) || self.docs.iter().any(|d| d.path == *p));
            return;
        };
        let moved = |p: &Path| scripting::moved_path(p, from, to);
        let renamed = |p: &mut PathBuf| {
            if let Some(new) = moved(p) {
                *p = new;
            }
        };
        for d in self.docs.iter_mut().filter(|d| d.path.starts_with(from)) {
            // The language server hears of the new path when the text is next sent to it.
            if let Some(s) = self.ide.server_mut(&d.path) {
                s.close(&d.path);
            }
            renamed(&mut d.path);
        }
        self.pinned.iter_mut().for_each(renamed);
        self.views.split.iter_mut().for_each(renamed);
        let at = |p: PathBuf| moved(&p).unwrap_or(p);
        self.dbg.bps = std::mem::take(&mut self.dbg.bps).into_iter().map(|(p, b)| (at(p), b)).collect();
        self.forms = std::mem::take(&mut self.forms).into_iter().map(|(p, f)| (at(p), f)).collect();
        self.stamps = std::mem::take(&mut self.stamps).into_iter().map(|(p, s)| (at(p), s)).collect();
        self.conflicts = std::mem::take(&mut self.conflicts).into_iter().map(at).collect();
        self.save_failed = std::mem::take(&mut self.save_failed).into_iter().map(at).collect();
        self.gone_clean = std::mem::take(&mut self.gone_clean).into_iter().map(|(p, t)| (at(p), t)).collect();
        self.expanded = std::mem::take(&mut self.expanded).into_iter().map(at).collect();
        self.previews.retain(|p, _| !p.starts_with(from));
        self.refresh_tree();
    }

    /// After a rename in the file tree: the tabs, and in a game everything that points at the file.
    pub(super) fn renamed_on_disk(&mut self, from: &Path, to: &Path) {
        self.file_moved(from, Some(to));
        if let Some(root) = scripting::game_of(to) {
            // Forge has the game open, so it changes the scenes, and undoes it too. It asks for unsaved texts by path.
            self.tell_unsaved();
            scripting::tell_forge(&root, ToForge::Moved { from: from.to_path_buf(), to: Some(to.to_path_buf()) });
        } else if let Some(root) = crate::lint_worker::project_root(to) {
            refs::follow_move_later(&root, from, to);
        }
        self.classes_changed();
    }

    /// After a delete in the file tree.
    pub(super) fn deleted_on_disk(&mut self, path: &Path) {
        self.file_moved(path, None);
        for note in refs::notes_of(path) {
            // Most files have none.
            let _ = std::fs::remove_file(note);
        }
        if let Some(root) = scripting::game_of(path) {
            scripting::tell_forge(&root, ToForge::Moved { from: path.to_path_buf(), to: None });
        }
        self.classes_changed();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/disk/tests.rs"]
mod tests;
