//! The files both sides changed, and the ways to settle each one.
use super::Commit;
use super::ask::Danger;
use crate::modules::git::tabs::projects::vcs;
use crate::modules::{Level, notify};
use crate::theme;
use eframe::egui::{self, RichText};

impl Commit {
    pub(super) fn conflict_panel(&mut self, ui: &mut egui::Ui) {
        let clashing: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
        let mut fixed = None;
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
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "Keep mine").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "ours"));
                            }
                            if crate::theme::btn(ui, "Use theirs").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "theirs"));
                            }
                            if let Some(text) = &text {
                                let marked = vcs::has_markers(text);
                                if marked
                                    && crate::theme::btn(ui, "Fix by hand")
                                        .on_hover_text("Open it: keep what you want between the <<<<<<< and >>>>>>> lines, delete the marker lines, save")
                                        .clicked()
                                {
                                    let (line, full) = (text.lines().position(|l| l.starts_with("<<<<<<< ")).unwrap_or(0), self.project.join(file));
                                    if crate::suite::reachable("code") {
                                        crate::modules::scripting::open_in_code(&self.project, &full, Some((line, 0)));
                                    } else if let Err(e) = crate::open_target::open_target(&full.to_string_lossy()) {
                                        notify(Level::Error, format!("Could not open {file}: {e}"));
                                    }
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
        if let Some(file) = fixed {
            match vcs::mark_resolved(&self.project, &file) {
                Ok(()) => notify(Level::Success, format!("Solved {file}")),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.open(&self.project.clone());
        }
    }
}
