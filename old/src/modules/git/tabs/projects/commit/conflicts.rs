//! The files both sides changed, and the ways to settle each one.
use super::ask::Danger;
use super::{BUSY, Commit};
use crate::modules::{Level, notify};
use crate::project::repo::vcs;
use crate::theme;
use anyhow::{Result, anyhow, bail};
use eframe::egui::{self, RichText};
use std::path::Path;

/// The task that writes what was typed.
const SAVING: &str = "Saving a fixed file";

/// A clashing file while it is fixed by hand.
pub(super) struct Draft {
    /// The file as it was read, to see that nothing else wrote it meanwhile.
    pub was: String,
    pub text: String,
}

/// Settles a file that was fixed in another program, which may have changed it since the list was read.
fn mark_fixed(p: &Path, file: &str) -> Result<String> {
    if vcs::has_markers(&vcs::conflict_text(p, file)) {
        bail!("{file} still has conflict markers");
    }
    vcs::mark_resolved(p, file).map(|_| format!("Solved {file}"))
}

/// Writes what was typed for `file` and marks it as fixed. A failure leaves both the conflict and the text.
pub(super) fn save_fix(p: &Path, file: &str, was: &str, text: &str) -> Result<String> {
    if vcs::conflict_text(p, file) != was {
        bail!("Another program changed {file}. Press Cancel, then Fix by hand, to start from its new text");
    }
    crate::util::files::save_file(p.join(file), text.as_bytes())
        .map_err(|e| anyhow!("{file} could not be saved, so it is still marked as a conflict: {e}"))?;
    vcs::mark_resolved(p, file).map(|_| format!("Solved {file}"))
}

impl Commit {
    pub(super) fn conflict_panel(&mut self, ui: &mut egui::Ui) {
        let clashing: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
        let (mut fixed, mut fix) = (None, None);
        let (merging, busy) = (self.look.merging, self.busy());
        if clashing.is_empty() {
            match self.look.larger.as_deref().filter(|_| merging) {
                Some(top) => theme::note(ui, theme::Tone::Gold, &vcs::merge_too_wide(top)),
                None => theme::note(ui, theme::Tone::Moss, "All conflicts are solved. Finish the merge below."),
            };
        } else {
            let who = if merging { "You and a teammate changed" } else { "Your stored changes and newer work changed" };
            theme::note(ui, theme::Tone::Gold, &format!("{who} the same files: keep one version, or fix it by hand."));
            theme::enabled_group(ui, !busy, BUSY, |ui| {
                for file in &clashing {
                    ui.add(egui::Label::new(RichText::new(file).color(theme::TEXT)).truncate()).on_hover_text(file);
                    // Text with conflict markers can be fixed in Code; art and other binary files only by picking a side.
                    let marked = self.look.marked.get(file).copied();
                    ui.horizontal_wrapped(|ui| {
                        for (version, side) in vcs::versions(merging).iter().zip(["ours", "theirs"]) {
                            if theme::btn(ui, version.button).clicked() {
                                self.ask = Some(Danger::Side(file.clone(), side));
                            }
                        }
                        let Some(marked) = marked else { return };
                        if theme::btn(ui, "Fix by hand").on_hover_text("Edit the file here, beside the list").clicked() {
                            fix = Some((file.clone(), vcs::conflict_text(&self.project, file)));
                        }
                        let why = "The file still has conflict markers (<<<<<<<, =======, >>>>>>>)";
                        let fix = theme::btn_if(ui, !marked, "Mark as fixed");
                        // Off with the whole group, the group says why.
                        if (if marked && ui.is_enabled() { fix.on_disabled_hover_text(why) } else { fix }).clicked() {
                            fixed = Some(file.clone());
                        }
                    });
                }
            });
        }
        let off = if busy { Some(BUSY.to_string()) } else { self.look.too_wide() };
        let cancel = |ui: &mut egui::Ui| theme::quiet_button(ui, "Cancel the merge…", "Go back to how things were before it");
        if merging && theme::enabled_group(ui, off.is_none(), &off.unwrap_or_default(), cancel).inner.clicked() {
            self.ask = Some(Danger::AbortMerge);
        }
        ui.add_space(theme::size::GAP_M);
        if let Some((file, text)) = fix {
            // What was typed before is kept.
            self.drafts.entry(file.clone()).or_insert_with(|| Draft { was: text.clone(), text });
            self.picked = Some(file);
        }
        if let Some(file) = fixed {
            self.run("Marking a file as fixed", move |p| mark_fixed(p, &file));
        }
    }

    /// The text of a clashing file, to fix by hand, with the buttons that end it above.
    pub(super) fn fix_editor(&mut self, ui: &mut egui::Ui, file: &str) {
        // What is typed while the file is being written would be lost.
        let (writing, busy) = (self.doing() == Some(SAVING), self.busy());
        let Some(draft) = self.drafts.get_mut(file) else { return };
        let marked = vcs::has_markers(&draft.text);
        let in_code = crate::suite::reachable("code");
        let (mut save, mut elsewhere, mut leave) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            let why = if busy { BUSY } else { "Delete the marker lines first (<<<<<<<, =======, >>>>>>>)" };
            let tip = "Write the file and settle this conflict";
            let button = |ui: &mut egui::Ui| theme::primary_button(ui, "save", "Save and mark as fixed", tip);
            save = theme::enabled_group(ui, !marked && !busy, why, button).inner.clicked();
            let (label, tip) = if in_code {
                ("Open in Code", "Fix it in the Code module, then press Mark as fixed")
            } else {
                ("Open in another program", "Fix it in your text editor, then press Mark as fixed")
            };
            elsewhere = theme::quiet_button(ui, label, tip).clicked();
            leave = theme::quiet_button(ui, "Cancel", "Forget what you typed here. The file stays as it is").clicked();
        });
        let say = format!("{file}: keep what you want between the <<<<<<< and >>>>>>> lines, and delete the marker lines.");
        ui.label(RichText::new(say).color(theme::TEXT_SECONDARY));
        crate::theme::bars_beside(ui);
        egui::ScrollArea::both().id_salt(("commit_fix", file)).auto_shrink([false, false]).show(ui, |ui| {
            let text = theme::kit::TextEdit::multiline(&mut draft.text).code_editor().desired_width(f32::INFINITY).desired_rows(20);
            ui.add(text.interactive(!writing));
        });
        if elsewhere {
            let (line, full) = (draft.was.lines().position(|l| l.starts_with("<<<<<<< ")).unwrap_or(0), self.project.join(file));
            // Nothing typed here: the other program has it now.
            leave = draft.text == draft.was;
            if in_code {
                crate::modules::scripting::open_in_code(&self.project, &full, Some((line, 0)));
            } else if let Err(e) = crate::open_target::open_target(&full.to_string_lossy()) {
                notify(Level::Error, format!("Could not open {file}: {e}"));
            }
        }
        if save && let Some(draft) = self.drafts.get(file) {
            let (file, was, text) = (file.to_string(), draft.was.clone(), draft.text.clone());
            self.run(SAVING, move |p| save_fix(p, &file, &was, &text));
        }
        if leave {
            self.drafts.remove(file);
        }
    }
}
