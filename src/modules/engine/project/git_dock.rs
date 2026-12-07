use super::*;
use crate::tabs::projects::{core, net};

#[derive(Default)]
pub struct GitView {
    pub new_branch: String,
    pub branches: Vec<(String, bool)>,
    pub branches_at: Option<Instant>,
    pub page: crate::tabs::projects::commit::Commit,
    pub blame: Option<(String, String)>,
    pub blame_on: bool,
}

fn blame_text(project: &Path, file: &str) -> Result<String, String> {
    let repository = git2::Repository::open(project).map_err(|error| error.message().to_string())?;
    let blame = repository.blame_file(Path::new(file), None).map_err(|_| "This file has no history yet".to_string())?;
    let current: Vec<u8> = std::fs::read(project.join(file)).map_err(|error| error.to_string())?;
    let blame = blame.blame_buffer(&current).map_err(|error| error.message().to_string())?;
    let team = crate::team::load();
    let mut out: String = String::new();
    for (number, line) in String::from_utf8_lossy(&current).lines().enumerate() {
        let who: String = match blame.get_line(number + 1) {
            Some(hunk) if !hunk.final_commit_id().is_zero() => {
                let sig = hunk.final_signature();
                let (name, email) = (sig.name().unwrap_or("").to_string(), sig.email().unwrap_or("").to_string());
                let shown = team
                    .who(&email)
                    .or_else(|| team.who(&name))
                    .map_or(name, |m| if m.name == team.me { "you".into() } else { m.name.clone() });
                format!("{:<14.14}", shown)
            }
            _ => format!("{:<14}", "not committed"),
        };
        out.push_str(&format!("{who} │ {line}\n"));
    }
    Ok(out)
}

impl Engine {
    pub(super) fn git_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        let repo_root = git2::Repository::discover(&project).ok().and_then(|r| r.workdir().map(Path::to_path_buf));
        let Some(root) = repo_root else {
            crate::forge_ui::empty(
                ui,
                "plus",
                "This game is not tracked with git",
                "Open Git Tracker from the Kiln home to start tracking it.",
            );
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
                if crate::theme::btn(ui, "Make and switch").clicked() && !self.xf.x.gitv.new_branch.trim().is_empty() {
                    match net::new_branch(&root, self.xf.x.gitv.new_branch.trim()) {
                        Ok(()) => self.xf.x.gitv.new_branch.clear(),
                        Err(error) => notify(Level::Error, error),
                    }
                    self.xf.x.gitv.branches_at = None;
                    ui.close();
                }
            });
            let picked = self.xf.x.gitv.page.picked().map(String::from);
            if picked.is_some() {
                ui.selectable_value(&mut self.xf.x.gitv.blame_on, false, "Changes");
                ui.selectable_value(&mut self.xf.x.gitv.blame_on, true, "Who wrote each line");
            }
            if theme::quiet_button(ui, "Open Git Tracker", "History, branches, push and pull").clicked()
                && let Some(m) = crate::suite::module("projects")
            {
                crate::tabs::mailbox::post("workspace", "module", m.id.to_string());
            }
        });
        ui.add_space(4.0);
        if self.xf.x.gitv.blame_on
            && let Some(file) = self.xf.x.gitv.page.picked().map(String::from)
        {
            if self.xf.x.gitv.blame.as_ref().is_none_or(|b| b.0 != file) {
                let text = blame_text(&root, &file).unwrap_or_else(|e| e);
                self.xf.x.gitv.blame = Some((file.clone(), text));
            }
            if let Some((_, text)) = &self.xf.x.gitv.blame {
                egui::ScrollArea::both().id_salt("eng_git_blame").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(text).monospace().size(12.0).color(theme::BONE2)).extend());
                });
            }
            return;
        }
        self.xf.x.gitv.blame = None;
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
