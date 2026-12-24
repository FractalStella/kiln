//! The files both sides changed, and the ways to settle each one.
use super::Commit;
use super::ask::Danger;
use crate::modules::git::tabs::projects::vcs;
use crate::modules::{Level, notify};
use crate::theme;
use eframe::egui::{self, RichText};

/// A clashing file while it is fixed by hand.
pub(super) struct Draft {
    /// The file as it was read, to see that nothing else wrote it meanwhile.
    pub was: String,
    pub text: String,
}

impl Commit {
    pub(super) fn conflict_panel(&mut self, ui: &mut egui::Ui) {
        let clashing: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
        let (mut fixed, mut fix) = (None, None);
        egui::Frame::new().stroke(egui::Stroke::new(1.5, theme::WARNING)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if clashing.is_empty() {
                ui.label(RichText::new("All conflicts are solved. Finish the merge below.").color(theme::SUCCESS));
            } else {
                ui.label(RichText::new("You and a teammate changed the same files").strong().color(theme::WARNING));
                ui.label(
                    RichText::new("Pick whose version wins where you both changed the same spot (everything else from both of you is kept), or fix it by hand. Both versions are saved in .git/kiln-rescue.")
                        .color(theme::TEXT_SECONDARY),
                );
                egui::ScrollArea::vertical().id_salt("commit_conflicts").max_height(150.0).show(ui, |ui| {
                    for file in &clashing {
                        ui.add(egui::Label::new(RichText::new(file).color(theme::TEXT)).truncate()).on_hover_text(file);
                        // Text with conflict markers can be fixed in Code; art and other binary files only by picking a side.
                        let text = std::fs::read(self.project.join(file)).ok().filter(|b| vcs::is_text(b)).map(|b| String::from_utf8_lossy(&b).into_owned());
                        ui.horizontal_wrapped(|ui| {
                            if crate::theme::btn(ui, "Keep mine").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "ours"));
                            }
                            if crate::theme::btn(ui, "Use theirs").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "theirs"));
                            }
                            if let Some(text) = &text {
                                let marked = vcs::has_markers(text);
                                if crate::theme::btn(ui, "Fix by hand").on_hover_text("Edit the file here, beside the list").clicked() {
                                    fix = Some((file.clone(), text.clone()));
                                }
                                if crate::theme::enabled_group(
                                    ui,
                                    !marked,
                                    "The file still has conflict markers (<<<<<<<, =======, >>>>>>>)",
                                    |ui| crate::theme::btn(ui, "Mark as fixed"),
                                )
                                .inner
                                .clicked()
                                {
                                    fixed = Some(file.clone());
                                }
                            }
                        });
                    }
                });
            }
            if crate::theme::btn_any(ui, theme::danger("Cancel the merge")).on_hover_text("Go back to how things were before the pull").clicked() {
                self.ask = Some(Danger::AbortMerge);
            }
        });
        if let Some((file, text)) = fix {
            // What was typed before is kept.
            self.drafts.entry(file.clone()).or_insert_with(|| Draft { was: text.clone(), text });
            self.picked = Some(file);
        }
        if let Some(file) = fixed {
            match vcs::mark_resolved(&self.project, &file) {
                Ok(()) => notify(Level::Success, format!("Solved {file}")),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.open(&self.project.clone());
        }
    }

    /// The text of a clashing file, to fix by hand, with the buttons that end it above.
    pub(super) fn fix_editor(&mut self, ui: &mut egui::Ui, file: &str) {
        let Some(draft) = self.drafts.get_mut(file) else { return };
        let marked = vcs::has_markers(&draft.text);
        let in_code = crate::suite::reachable("code");
        let (mut save, mut elsewhere, mut leave) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            let why = "Delete the marker lines first (<<<<<<<, =======, >>>>>>>)";
            let tip = "Write the file and settle this conflict";
            let button = |ui: &mut egui::Ui| theme::primary_button(ui, "save", "Save and mark as fixed", tip);
            save = theme::enabled_group(ui, !marked, why, button).inner.clicked();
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
            ui.add(theme::kit::TextEdit::multiline(&mut draft.text).code_editor().desired_width(f32::INFINITY).desired_rows(20));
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
        if save {
            match self.save_fix(file) {
                Ok(()) => {
                    notify(Level::Success, format!("Solved {file}"));
                    self.preview = None;
                    self.open(&self.project.clone());
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        if leave {
            self.drafts.remove(file);
            self.preview = None;
        }
    }

    /// Writes what was typed for `file` and marks it as fixed. A failure leaves both the conflict and the text.
    pub(super) fn save_fix(&mut self, file: &str) -> anyhow::Result<()> {
        let Some(draft) = self.drafts.get(file) else { return Ok(()) };
        if vcs::conflict_text(&self.project, file) != draft.was {
            anyhow::bail!("Another program changed {file}. Press Cancel, then Fix by hand, to start from its new text");
        }
        crate::util::files::save_file(self.project.join(file), draft.text.as_bytes())
            .map_err(|e| anyhow::anyhow!("{file} could not be saved, so it is still marked as a conflict: {e}"))?;
        vcs::mark_resolved(&self.project, file)?;
        self.drafts.remove(file);
        Ok(())
    }
}
