//! The Release panel: builds of the project, where they go, and what is new in them.
use super::*;

impl Projects {
    pub(super) fn release_panel(&mut self, ui: &mut egui::Ui, p: &Project) {
        if !self.release_read {
            self.release_read = true;
            self.presets = core::godot_presets(&p.path);
            self.changelog = net::changelog(&p.path);
        }
        let mut pc = self.pcfg(&p.path);
        let before = serde_json::to_string(&pc).unwrap_or_default();
        let mut acts: Vec<Act> = vec![];
        let busy = self.job.is_some();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::section(ui, "Build with Godot");
            if self.presets.is_empty() {
                crate::theme::empty_note(ui, "star", "No export presets in this project yet", "Add them in Godot (Project > Export).");
            }
            for (i, pr) in self.presets.iter().enumerate() {
                let slug = release::slug(&pr.name);
                let built = pc.last_build.get(&slug).cloned();
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&pr.name).color(theme::TEXT));
                    ui.label(egui::RichText::new(&pr.platform).color(theme::TEXT_MUTED));
                    crate::theme::enabled_group(ui, !busy, "Another task is still running", |ui| {
                        if theme::quiet_button(ui, "Build", "Export this preset with Godot").clicked() {
                            acts.push(Act::Build(i));
                        }
                        let has = built.as_ref().is_some_and(|b| Path::new(b).exists());
                        crate::theme::enabled_group(ui, has, "Build it first", |ui| {
                            if theme::quiet_button(ui, "Push to itch", "Upload the last build with butler").clicked() {
                                acts.push(Act::Itch(i));
                            }
                            if theme::quiet_button(ui, "Zip", "Package the last build as a .zip (DLsite, Fanza, Patreon)").clicked() {
                                acts.push(Act::Zip(i));
                            }
                        });
                    });
                    if let Some(b) = built {
                        ui.label(egui::RichText::new(b).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("itch.io target");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.itch).hint_text("user/game").desired_width(200.0));
                if theme::quiet_button(ui, "Set itch.io API key…", "The key butler uploads with, kept on this computer only").clicked() {
                    acts.push(Act::Key);
                }
                ui.label(
                    egui::RichText::new("butler downloads itself on first push").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL),
                );
            });
            ui.add_space(10.0);
            theme::section(ui, "Steam");
            ui.horizontal_wrapped(|ui| {
                ui.label("App id");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.steam_app).desired_width(90.0));
                ui.label("Depot id");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut pc.steam_depot).desired_width(90.0));
                ui.label("Account");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.steam_user).desired_width(120.0));
            });
            ui.horizontal_wrapped(|ui| {
                crate::theme::enabled_group(ui, !busy, "Another task is still running", |ui| {
                    if theme::quiet_button(ui, "Write build files", "Make the SteamPipe .vdf files for the last build").clicked() {
                        acts.push(Act::SteamPrep);
                    }
                    if theme::quiet_button(ui, "Upload with steamcmd", "Needs steamcmd installed").clicked() {
                        acts.push(Act::SteamUp);
                    }
                });
            });
            ui.add_space(10.0);
            theme::section(ui, &format!("Changelog since {}", if self.changelog.0.is_empty() { "the start" } else { &self.changelog.0 }));
            for l in self.changelog.1.iter().take(20) {
                ui.label(egui::RichText::new(l).color(theme::TEXT_SECONDARY));
            }
            if self.changelog.1.is_empty() {
                crate::theme::empty_note(ui, "star", "No commits yet", "Tick files in Changes and commit them.");
            }
            let text = self.changelog.1.join("\n");
            ui.horizontal_wrapped(|ui| {
                if theme::quiet_button(ui, "Copy changelog", "").clicked() {
                    acts.push(Act::Copy(format!("{} {}\n\n{text}", p.name(), net::version(&p.path))));
                }
                if theme::quiet_button(ui, "Copy Patreon post", "A ready post: version, changes, download line").clicked() {
                    acts.push(Act::Copy(format!(
                        "{} {} is out!\n\nWhat's new:\n{text}\n\nDownload: (add your link)",
                        p.name(),
                        net::version(&p.path)
                    )));
                }
            });
        });
        if serde_json::to_string(&pc).unwrap_or_default() != before {
            self.cfg.projects.insert(Self::key(&p.path), pc);
            net::save(&self.cfg);
        }
        self.acts.extend(acts);
    }
}
