use super::{cloud, core, net::{self, Repo}, open_url, After, Projects, RED};
use crate::{forge_ui, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use std::path::PathBuf;

const GITHUB_ACCENT: Color32 = Color32::from_rgb(110, 190, 190);

impl Projects {
    pub(super) fn update_cloud(&mut self) {
        if self.rx.is_some() { return; }
        self.cloud = match &self.repos {
            Some(Ok(repos)) => cloud::not_cloned(repos, &self.list, &self.root),
            _ => vec![],
        };
    }

    pub(super) fn cloud_matches(&self) -> Vec<usize> {
        let lowercase_query: String = self.search.to_lowercase();
        self.cloud.iter().enumerate().filter(|(_, repo)| cloud::matches_search(repo, &lowercase_query)).map(|(index, _)| index).collect()
    }

    pub(super) fn cloud_section(&self, ui: &mut egui::Ui, with_header: bool) -> Option<String> {
        let matching: Vec<usize> = self.cloud_matches();
        let section_title = |count: Option<usize>| -> String {
            match count { Some(count) => format!("On GitHub, not cloned ({count})"), None => "On GitHub, not cloned".to_string() }
        };
        if self.cfg.token.is_empty() {
            if !with_header { ui.label(egui::RichText::new("Sign in to GitHub (More) to list repositories that are not on this computer.").color(theme::BONE3)); }
            return None;
        }
        match &self.repos {
            None => {
                if with_header { ui.add_space(10.0); theme::section(ui, &section_title(None)); }
                ui.label(egui::RichText::new("Loading GitHub repositories…").color(theme::BONE3));
                None
            }
            Some(Err(message)) => {
                if with_header { ui.add_space(10.0); theme::section(ui, &section_title(None)); }
                ui.label(egui::RichText::new(message).color(RED));
                None
            }
            Some(Ok(_)) => {
                if matching.is_empty() {
                    if !with_header {
                        let text: &str = if self.cloud.is_empty() { "Every GitHub repository is already on this computer." } else { "No matching repositories." };
                        ui.label(egui::RichText::new(text).color(theme::BONE3));
                    }
                    return None;
                }
                if with_header { ui.add_space(10.0); theme::section(ui, &section_title(Some(matching.len()))); }
                let mut picked: Option<String> = None;
                for index in matching { if self.cloud_row(ui, &self.cloud[index]) { picked = Some(self.cloud[index].full.clone()); } }
                picked
            }
        }
    }

    fn cloud_row(&self, ui: &mut egui::Ui, repo: &Repo) -> bool {
        let selected: bool = self.sel_cloud.as_deref() == Some(repo.full.as_str());
        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, repo.full.clone()));
        let painter: &egui::Painter = ui.painter();
        if selected || response.hovered() { painter.rect_filled(rect, 4.0, if selected { theme::INK3 } else { theme::INK2 }); }
        painter.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 6.0), vec2(3.0, 34.0)), 1.5, theme::BONE3);
        let text_width: f32 = rect.width() - 20.0;
        theme::text_fit(painter, rect.min + vec2(12.0, 14.0), egui::Align2::LEFT_CENTER, &repo.full, egui::FontId::proportional(14.0), theme::BONE, text_width, true);
        let subtitle: String = format!("Not cloned · {} · updated {}", cloud::visibility_label(repo), repo.updated);
        theme::text_fit(painter, rect.min + vec2(12.0, 32.0), egui::Align2::LEFT_CENTER, &subtitle, egui::FontId::proportional(11.5), theme::BONE3, text_width, false);
        if !repo.desc.is_empty() { response.clone().on_hover_text(repo.desc.clone()); }
        response.clicked()
    }

    pub(super) fn cloud_detail(&mut self, ui: &mut egui::Ui, repo: &Repo) {
        let folder_name: String = net::repo_name(&repo.url);
        let destination: PathBuf = self.root.join(&folder_name);
        let name_error: Option<String> = core::valid_name(&folder_name).err();
        let busy: bool = self.job.is_some();
        let mut want_clone: bool = false;
        let mut want_open: bool = false;
        egui::Frame::NONE.inner_margin(14.0).show(ui, |ui| { egui::ScrollArea::vertical().id_salt("cloud_detail").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(folder_name.clone());
                ui.label(egui::RichText::new("GitHub").color(GITHUB_ACCENT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!busy && name_error.is_none(), |ui| { if theme::primary_button(ui, "", "Clone", "Download the repository into the projects folder").clicked() { want_clone = true; } });
                    if !repo.html.is_empty() && theme::quiet_button(ui, "Open on GitHub", "Open the repository page in the browser").clicked() { want_open = true; }
                });
            });
            ui.label(egui::RichText::new(&repo.full).color(theme::BONE3).size(11.5));
            ui.label(egui::RichText::new(format!("Not cloned  ·  {}  ·  Updated {}", cloud::visibility_label(repo), repo.updated)).color(theme::BONE2));
            if !repo.desc.is_empty() { ui.add_space(6.0); ui.label(egui::RichText::new(&repo.desc).color(theme::BONE)); }
            ui.add_space(10.0);
            forge_ui::callout(ui, forge_ui::Tone::Teal, &format!("This repository is not on this computer. Clone downloads it into {}.", destination.display()));
            if let Some(error) = &name_error { ui.label(egui::RichText::new(format!("The folder name {folder_name} cannot be used. {error}")).color(RED)); }
        }); });
        if want_open { open_url(&repo.html); }
        if want_clone {
            let clone_url: String = repo.url.clone();
            let token: String = self.cfg.token.clone();
            let clone_target: PathBuf = destination.clone();
            self.spawn("Cloning…", After::Cloned(destination), move |_| net::clone(&clone_url, &clone_target, &token).map(|_| "Cloned".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_repo(full: &str, private: bool) -> Repo {
        Repo { full: full.into(), desc: "A sample repository".into(), private, url: format!("https://github.com/{full}.git"), html: format!("https://github.com/{full}"), updated: "2026-11-20".into() }
    }

    fn signed_in_projects(folder: &std::path::Path) -> Projects {
        let mut projects: Projects = super::super::with_root(folder.to_path_buf());
        projects.cfg.token = "token".into();
        projects.repos = Some(Ok(vec![sample_repo("Me/alpha", false), sample_repo("Me/beta", true), sample_repo("Org/a-very-long-repository-name-that-must-be-clipped-in-the-row", false)]));
        projects.update_cloud();
        projects
    }

    fn temp_folder(label: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-cloudui-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder); std::fs::create_dir_all(&folder).unwrap(); folder
    }

    #[test] fn list_section_and_detail_draw_in_every_state() {
        let folder: PathBuf = temp_folder("draw");
        let mut projects: Projects = signed_in_projects(&folder);
        assert_eq!(projects.cloud.len(), 3);
        let context: egui::Context = egui::Context::default();
        let first: Repo = projects.cloud[0].clone();
        for with_header in [true, false] {
            projects.sel_cloud = Some(first.full.clone());
            for _ in 0..2 { let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, with_header).is_none()); projects.cloud_detail(ui, &first); }); }
        }
        projects.cfg.token.clear();
        for with_header in [true, false] { let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, with_header).is_none()); }); }
        projects.cfg.token = "token".into(); projects.repos = None;
        for with_header in [true, false] { let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, with_header).is_none()); }); }
        projects.repos = Some(Err("GitHub rejected the token".into()));
        for with_header in [true, false] { let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, with_header).is_none()); }); }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn search_narrows_the_list_and_empty_states_draw() {
        let folder: PathBuf = temp_folder("search");
        let mut projects: Projects = signed_in_projects(&folder);
        projects.search = "BETA".into();
        assert_eq!(projects.cloud_matches().len(), 1);
        projects.search = "nothing-like-this".into();
        assert!(projects.cloud_matches().is_empty());
        let context: egui::Context = egui::Context::default();
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, false).is_none()); });
        projects.search.clear(); projects.repos = Some(Ok(vec![])); projects.update_cloud();
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { assert!(projects.cloud_section(ui, false).is_none()); });
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn a_cloned_repository_leaves_the_list_after_the_rescan() {
        let folder: PathBuf = temp_folder("cloned");
        let mut projects: Projects = signed_in_projects(&folder);
        std::fs::create_dir_all(folder.join("alpha")).unwrap();
        projects.update_cloud();
        let remaining: Vec<String> = projects.cloud.iter().map(|repo| repo.full.clone()).collect();
        assert!(!remaining.contains(&"Me/alpha".to_string()));
        assert_eq!(remaining.len(), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn list_is_not_rebuilt_while_a_scan_is_running() {
        let folder: PathBuf = temp_folder("scan");
        let mut projects: Projects = signed_in_projects(&folder);
        let (_sender, receiver) = std::sync::mpsc::channel::<Vec<core::Project>>();
        projects.rx = Some(receiver);
        projects.repos = Some(Ok(vec![sample_repo("Me/only", false)]));
        projects.update_cloud();
        assert_eq!(projects.cloud.len(), 3);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test] fn an_unusable_folder_name_is_reported_and_clone_does_not_start() {
        let folder: PathBuf = temp_folder("name");
        let mut projects: Projects = signed_in_projects(&folder);
        let hidden: Repo = sample_repo("Me/.github", false);
        let context: egui::Context = egui::Context::default();
        let _ = crate::theme::run_headless(&context, egui::RawInput::default(), |ui| { projects.cloud_detail(ui, &hidden); });
        assert!(projects.job.is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
