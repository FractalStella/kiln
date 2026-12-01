use super::*;
use crate::tabs::projects::{core, net};

#[derive(Default)]
pub struct GitView {
    pub new_branch: String,
    pub branches: Vec<(String, bool)>,
    pub branches_at: Option<Instant>,
    pub page: crate::tabs::projects::commit::Commit,
}

impl Engine {
    pub(super) fn git_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        let repo_root = git2::Repository::discover(&project).ok().and_then(|r| r.workdir().map(Path::to_path_buf));
        let Some(root) = repo_root else {
            crate::forge_ui::empty(ui, "plus", "This game is not tracked with git", "Open Git Tracker from the Kiln home to start tracking it.");
            return;
        };
        if self.xf.x.gitv.branches_at.is_none_or(|at| at.elapsed() > Duration::from_secs(3)) {
            self.xf.x.gitv.branches = net::branches(&root);
            self.xf.x.gitv.branches_at = Some(Instant::now());
        }
        let branches = self.xf.x.gitv.branches.clone();
        ui.horizontal(|ui| {
            let current: String = branches.iter().find(|b| b.1).map(|b| b.0.clone()).unwrap_or_else(|| "no branch".into());
            ui.menu_button(format!("⎇ {current} ▾"), |ui| {
                for (name, is_current) in &branches {
                    if ui.selectable_label(*is_current, name).clicked() && !is_current {
                        match net::checkout(&root, name) {
                            Ok(()) => {
                                notify(Level::Success, format!("Now on {name}"));
                                acts.push(Act::RefreshFiles);
                            }
                            Err(error) => notify(Level::Error, error),
                        }
                        self.xf.x.gitv.branches_at = None;
                        ui.close();
                    }
                }
                ui.separator();
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.gitv.new_branch).hint_text("New branch name").desired_width(160.0));
                if ui.button("Make and switch").clicked() && !self.xf.x.gitv.new_branch.trim().is_empty() {
                    match net::new_branch(&root, self.xf.x.gitv.new_branch.trim()) {
                        Ok(()) => self.xf.x.gitv.new_branch.clear(),
                        Err(error) => notify(Level::Error, error),
                    }
                    self.xf.x.gitv.branches_at = None;
                    ui.close();
                }
            });
            if theme::quiet_button(ui, "Open Git Tracker", "History, branches, push and pull").clicked()
                && let Some(m) = crate::suite::module("projects")
            {
                crate::tabs::mailbox::post("workspace", "module", m.id.to_string());
            }
        });
        ui.add_space(4.0);
        let page = &mut self.xf.x.gitv.page;
        page.follow(&root);
        page.branch = branches.iter().find(|b| b.1).map(|b| b.0.clone()).unwrap_or_default();
        let mut suggest = false;
        if page.ui(ui, &mut suggest) {
            acts.push(Act::RefreshFiles);
        }
        if suggest {
            page.summary = core::suggest_message(&root);
        }
        if page.confirm_window(ui.ctx()) {
            acts.push(Act::RefreshFiles);
        }
    }
}
