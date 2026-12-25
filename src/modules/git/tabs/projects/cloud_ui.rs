use super::{After, Projects, cloud, folder, list_ui, open_url};
use crate::modules::{Level, notify};
use crate::platform::{accounts, git_address, github::Repo};
use crate::theme;
use crate::ui::files;
use eframe::egui;
use std::path::PathBuf;

impl Projects {
    pub(super) fn update_cloud(&mut self) {
        if self.rx.is_some() {
            return;
        }
        self.cloud = match &self.repos {
            Some(Ok(repos)) => cloud::not_cloned(repos, &self.list, &self.root, &self.cfg.elsewhere),
            _ => vec![],
        };
    }

    pub(super) fn cloud_matches(&self) -> Vec<usize> {
        let lowercase_query: String = self.search.to_lowercase();
        self.cloud
            .iter()
            .enumerate()
            .filter(|(_, repo)| cloud::matches_search(repo, &lowercase_query))
            .filter(|(_, repo)| self.filter.takes(cloud::likely_kind(repo)))
            .map(|(index, _)| index)
            .collect()
    }

    pub(super) fn cloud_section(&self, ui: &mut egui::Ui, with_header: bool) -> Option<String> {
        let matching: Vec<usize> = self.cloud_matches();
        let section_title = |count: Option<usize>| -> String {
            match count {
                Some(count) => format!("On GitHub, not cloned ({count})"),
                None => "On GitHub, not cloned".to_string(),
            }
        };
        if self.cfg.token.is_empty() {
            if !with_header {
                crate::github_login::sign_in_note(ui, "Sign in to list your repositories that are not on this computer.");
            }
            return None;
        }
        match &self.repos {
            None => {
                if with_header {
                    ui.add_space(10.0);
                    theme::section(ui, &section_title(None));
                }
                ui.label(egui::RichText::new("Loading GitHub repositories…").color(theme::TEXT_MUTED));
                None
            }
            Some(Err(message)) => {
                if with_header {
                    ui.add_space(10.0);
                    theme::section(ui, &section_title(None));
                }
                ui.label(egui::RichText::new(format!("{message:#}")).color(crate::theme::DANGER));
                None
            }
            Some(Ok(_)) => {
                if matching.is_empty() {
                    if !with_header {
                        let text: &str = if self.cloud.is_empty() {
                            "Every GitHub repository is already on this computer."
                        } else {
                            "No matching repositories."
                        };
                        ui.label(egui::RichText::new(text).color(theme::TEXT_MUTED));
                    }
                    return None;
                }
                if with_header {
                    ui.add_space(10.0);
                    theme::section(ui, &section_title(Some(matching.len())));
                }
                let mut picked: Option<String> = None;
                for index in matching {
                    if self.cloud_row(ui, &self.cloud[index]) {
                        picked = Some(self.cloud[index].full.clone());
                    }
                }
                picked
            }
        }
    }

    fn cloud_row(&self, ui: &mut egui::Ui, repo: &Repo) -> bool {
        let selected: bool = self.sel_cloud.as_deref() == Some(repo.full.as_str());
        let about: String = format!("Not cloned, {}, updated {}", cloud::visibility_label(repo), repo.updated);
        let mut response: egui::Response = list_ui::two_line_row(ui, &repo.full, &about, selected, theme::TEXT_MUTED);
        if !repo.desc.is_empty() {
            response = response.on_hover_text(repo.desc.clone());
        }
        response.clicked()
    }

    pub(super) fn cloud_detail(&mut self, ui: &mut egui::Ui, repo: &Repo) {
        let folder_name: String = git_address::repo_name(&repo.url);
        let destination: PathBuf = self.root.join(&folder_name);
        let name_error: Option<String> = folder::valid_name(&folder_name).err().map(|e| e.to_string());
        let busy: bool = self.job.is_some();
        // The answer belongs to the repository it was asked for, whichever is selected when it comes.
        let (into_key, have_key): (String, String) = (format!("cloud_clone_into {}", repo.full), format!("cloud_have {}", repo.full));
        if let Some(parent) = files::take_many(&into_key).and_then(|mut picked| picked.pop()) {
            let target: PathBuf = parent.join(&folder_name);
            if target.exists() {
                notify(Level::Warn, format!("{} already exists", target.display()));
            } else {
                self.remember_elsewhere(&repo.full, target.clone());
                self.clone_into(repo, target);
            }
        }
        if let Some(folder) = files::take_many(&have_key).and_then(|mut picked| picked.pop()) {
            if cloud::folder_has_remote(&folder, &repo.full) {
                self.remember_elsewhere(&repo.full, folder.clone());
                self.go_to(folder);
                return;
            }
            notify(Level::Warn, format!("That folder is not a clone of {}", repo.full));
        }
        let mut want_clone: bool = false;
        let mut want_open: bool = false;
        egui::Frame::NONE.inner_margin(14.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("cloud_detail").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(folder_name.clone());
                    ui.label(egui::RichText::new("GitHub").color(theme::INFO));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::theme::enabled_group(
                            ui,
                            !busy && name_error.is_none(),
                            "Wait for the running task, or fix the folder name",
                            |ui| {
                                if theme::primary_button(ui, "", "Clone", "Download the repository into the projects folder").clicked() {
                                    want_clone = true;
                                }
                            },
                        );
                        crate::theme::enabled_group(
                            ui,
                            !busy && name_error.is_none(),
                            "Wait for the running task, or fix the folder name",
                            |ui| {
                                if theme::quiet_button(ui, "Clone into…", "Download it into another folder").clicked() {
                                    files::pick_folder(&into_key, || crate::ui::files::Dialog::new().outside_projects());
                                }
                            },
                        );
                        if theme::quiet_button(ui, "I already have it…", "Point to the folder where you cloned it").clicked() {
                            files::pick_folder(&have_key, || crate::ui::files::Dialog::new().outside_projects());
                        }
                        if !repo.html.is_empty()
                            && theme::quiet_button(ui, "Open on GitHub", "Open the repository page in the browser").clicked()
                        {
                            want_open = true;
                        }
                    });
                });
                ui.label(egui::RichText::new(&repo.full).color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
                ui.label(
                    egui::RichText::new(format!("Not cloned  ·  {}  ·  Updated {}", cloud::visibility_label(repo), repo.updated))
                        .color(theme::TEXT_SECONDARY),
                );
                if !repo.desc.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&repo.desc).color(theme::TEXT));
                }
                ui.add_space(10.0);
                theme::note(
                    ui,
                    theme::Tone::Teal,
                    &format!("This repository is not on this computer. Clone downloads it into {}.", destination.display()),
                );
                if let Some(error) = &name_error {
                    ui.label(
                        egui::RichText::new(format!("The folder name {folder_name} cannot be used. {error}")).color(crate::theme::DANGER),
                    );
                }
            });
        });
        if want_open {
            open_url(&repo.html);
        }
        if want_clone {
            self.clone_into(repo, destination);
        }
    }

    fn remember_elsewhere(&mut self, full: &str, folder: PathBuf) {
        self.cfg.elsewhere.insert(full.to_lowercase(), folder);
        accounts::save(&self.cfg);
    }

    fn clone_into(&mut self, repo: &Repo, target: PathBuf) {
        let clone_url: String = repo.url.clone();
        let clone_target: PathBuf = target.clone();
        self.spawn("Cloning…", After::Cloned(target), move |log| {
            git_address::clone_logged(&clone_url, &clone_target, log).map(|_| "Cloned".into())
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/cloud_ui/tests.rs"]
mod tests;
