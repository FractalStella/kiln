//! The questions before something that throws work away, and the note for changes stored for later.
use super::Commit;
use crate::modules::git::tabs::projects::vcs;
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

    /// The open question, if any.
    pub(crate) fn confirm_window(&mut self, ctx: &egui::Context) {
        self.store_window(ctx);
        let Some(danger) = self.ask.clone() else { return };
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
        if answer.waiting() || answer == Answer::Main && !self.free() {
            return;
        }
        self.ask = None;
        if answer == Answer::Main {
            self.go(danger);
        }
    }

    /// Does what was asked about.
    fn go(&mut self, danger: Danger) {
        match danger {
            Danger::Discard(file) => self.run("Discarding", move |p| vcs::discard(p, &file).map(|_| "Discarded".into())),
            Danger::ResetAll => {
                self.run("Discarding", |p| vcs::discard_all(p).map(|_| "All changes discarded. Copies are in .git/kiln-rescue".into()))
            }
            Danger::Side(file, side) => {
                self.run("Solving a conflict", move |p| vcs::resolve(p, &file, side).map(|_| format!("Solved {file}")))
            }
            Danger::AbortMerge => self.run("Cancelling the merge", |p| vcs::merge_abort(p).map(|_| "Merge cancelled".into())),
            Danger::ResetTo { hash, .. } => self.run("Resetting", move |p| vcs::reset_hard(p, &hash).map(|_| format!("Reset to {hash}"))),
            Danger::Revert { hash, .. } => {
                self.run("Reverting", move |p| vcs::revert_commit(p, &hash).map(|new| format!("Reverted in {new}")))
            }
        }
    }

    /// Asks for a note, then sets every changed file aside (git stash).
    fn store_window(&mut self, ctx: &egui::Context) {
        let Some(note) = &mut self.store else { return };
        let answer = Dialog::new("Store changes for later").main("Store changes").tip("Set them aside (git stash)").show(ctx, |ui, _| {
            let what = "Every changed file goes back to the last commit. Get the changes back under Stored for later in Branches.";
            ui.label(RichText::new(what).color(theme::TEXT_SECONDARY));
            ui.add(theme::kit::TextEdit::singleline(note).hint_text("Note (optional)").desired_width(f32::INFINITY));
        });
        if answer.waiting() || answer == Answer::Main && !self.free() {
            return;
        }
        let note = self.store.take().unwrap_or_default();
        if answer == Answer::Main {
            self.run("Storing the changes", move |p| vcs::stash_save(p, &note).map(|_| "Stored for later".into()));
        }
    }
}
