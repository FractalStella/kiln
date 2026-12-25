//! The questions before something that throws work away, and the note for changes stored for later.
use super::Commit;
use crate::modules::git::tabs::projects::vcs;
use crate::modules::{Level, notify};
use crate::theme;
use crate::ui::dialog::{self, Answer, Dialog};
use eframe::egui::{self, RichText};

#[derive(Clone)]
pub(in crate::modules::git::tabs::projects) enum Danger {
    Discard(String),
    ResetAll,
    Side(String, &'static str),
    AbortMerge,
    ResetTo { hash: String, subject: String },
    Revert { hash: String, subject: String },
}

impl Commit {
    pub(in crate::modules::git::tabs::projects) fn ask(&mut self, danger: Danger) {
        self.ask = Some(danger);
    }

    /// The open question, if any. True once something was done, so the project has to be read again.
    pub(crate) fn confirm_window(&mut self, ctx: &egui::Context) -> bool {
        if self.store_window(ctx) {
            return true;
        }
        let Some(danger) = self.ask.clone() else { return false };
        let (title, warning, button) = match &danger {
            Danger::Discard(file) => ("Discard changes?".to_string(), format!("{file} goes back to how it was in the last commit. New files are deleted. Kiln keeps a copy in .git/kiln-rescue."), "Discard"),
            Danger::ResetAll => ("Discard all changes?".to_string(), "Every changed file goes back to the last commit, and new files are deleted. Kiln keeps a copy of them in .git/kiln-rescue.".to_string(), "Discard everything"),
            Danger::Side(file, side) => {
                let whose = match (self.look.merging, *side == "ours") {
                    (true, true) => "your",
                    (true, false) => "their",
                    (false, true) => "the newer",
                    (false, false) => "the stored",
                };
                (
                    format!("Keep {whose} version?"),
                    format!("Where both changed the same spot, {file} takes {whose} version. Everything else from both is kept, and both versions are saved in .git/kiln-rescue."),
                    "Keep this version",
                )
            }
            Danger::AbortMerge => ("Cancel the merge?".to_string(), "Your files go back to how they were before it, with the work you had not committed. Anything you fixed during the merge is copied to .git/kiln-rescue.".to_string(), "Cancel the merge"),
            Danger::ResetTo { hash, subject } => (format!("Reset to {hash}?"), format!("The branch moves back to “{subject}” and the files match it (git reset --hard). Later commits leave this branch and uncommitted changes are lost."), "Reset hard"),
            Danger::Revert { hash, subject } => (format!("Revert {hash}?"), format!("A new commit is made that undoes “{subject}”. History is kept."), "Revert"),
        };
        let answer = if matches!(danger, Danger::Revert { .. }) {
            // It adds a commit and loses nothing.
            Dialog::new(title).main(button).show(ctx, |ui, _| drop(ui.label(warning)))
        } else {
            dialog::confirm(ctx, &title, warning, button)
        };
        if answer == Answer::Main && self.free() {
            let project = self.project.clone();
            let result = match &danger {
                Danger::Discard(file) => vcs::discard(&project, file).map(|_| "Discarded".to_string()),
                Danger::ResetAll => vcs::discard_all(&project).map(|_| "All changes discarded. Copies are in .git/kiln-rescue".to_string()),
                Danger::Side(file, side) => vcs::resolve(&project, file, side).map(|_| format!("Solved {file}")),
                Danger::AbortMerge => vcs::merge_abort(&project).map(|_| "Merge cancelled".to_string()),
                Danger::ResetTo { hash, .. } => vcs::reset_hard(&project, hash).map(|_| format!("Reset to {hash}")),
                Danger::Revert { hash, .. } => vcs::revert_commit(&project, hash).map(|new| format!("Reverted in {new}")),
            };
            match result {
                Ok(message) => notify(Level::Success, message),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.ask = None;
            self.open(&project);
            return true;
        }
        if answer == Answer::Cancel {
            self.ask = None;
        }
        false
    }

    /// Asks for a note, then sets every changed file aside (git stash).
    fn store_window(&mut self, ctx: &egui::Context) -> bool {
        let Some(note) = &mut self.store else { return false };
        let answer = Dialog::new("Store changes for later").main("Store changes").tip("Set them aside (git stash)").show(ctx, |ui, _| {
            let what = "Every changed file goes back to the last commit. Get the changes back under Stored for later in Branches.";
            ui.label(RichText::new(what).color(theme::TEXT_SECONDARY));
            ui.add(theme::kit::TextEdit::singleline(note).hint_text("Note (optional)").desired_width(f32::INFINITY));
        });
        if answer.waiting() {
            return false;
        }
        if answer == Answer::Main && !self.free() {
            return false;
        }
        let note = self.store.take().unwrap_or_default();
        if answer != Answer::Main {
            return false;
        }
        let project = self.project.clone();
        match vcs::stash_save(&project, &note) {
            Ok(()) => notify(Level::Success, "Stored for later"),
            Err(e) => notify(Level::Error, format!("{e:#}")),
        }
        self.open(&project);
        true
    }
}
