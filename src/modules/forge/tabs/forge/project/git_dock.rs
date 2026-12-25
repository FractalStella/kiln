use super::*;
use crate::modules::git::tabs::projects::net;

#[derive(Default)]
pub struct GitView {
    pub new_branch: String,
    pub branches: Vec<(String, bool)>,
    /// The checked-out branch, also before the first commit (the branch list is empty then). None: detached.
    pub current: Option<String>,
    pub branches_at: Option<Instant>,
    /// The project the panel is about, and the game it was found for. None when it is not tracked.
    pub root: Option<PathBuf>,
    pub root_of: PathBuf,
    /// Why the branch cannot be switched: the project is one folder of a larger repository.
    pub too_wide: Option<String>,
    pub page: crate::modules::git::tabs::projects::commit::Commit,
    pub blame: Option<(String, String)>,
    pub blame_on: bool,
}

fn blame_text(project: &Path, file: &str) -> anyhow::Result<String> {
    let lines = crate::platform::git::blame(project, file).map_err(|_| anyhow::anyhow!("This file has no history yet"))?;
    let current: Vec<u8> = std::fs::read(project.join(file))?;
    let team = crate::team::load();
    let mut out: String = String::new();
    for (text, line) in String::from_utf8_lossy(&current).lines().zip(lines) {
        let who: String = match line.id {
            Some(_) => {
                let shown = team
                    .who(&line.email)
                    .or_else(|| team.who(&line.author))
                    .map_or(line.author, |m| if m.name == team.me { "you".into() } else { m.name.clone() });
                format!("{:<14.14}", shown)
            }
            None => format!("{:<14}", "not committed"),
        };
        out.push_str(&format!("{who} │ {text}\n"));
    }
    Ok(out)
}

/// The project that holds the game, where git tracks it: the one open in Kiln, or the game's own folder when that is in
/// a repository of its own.
fn tracked_project(game: &Path) -> Option<PathBuf> {
    use crate::platform::git;
    let open = crate::workspace::current_folder()
        .filter(|folder| folder == game || game.starts_with(folder) && git::toplevel(folder) == git::toplevel(game));
    let project = open.unwrap_or_else(|| game.to_path_buf());
    git::tracked(&project).then_some(project)
}

impl Engine {
    pub(super) fn git_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        // Without git every lookup fails, which would read as "not tracked".
        if !crate::theme::git_missing(ui) {
            return;
        }
        let old = self.xf.x.gitv.branches_at.is_none_or(|at| at.elapsed() > Duration::from_secs(3));
        if old || self.xf.x.gitv.root_of != project {
            self.xf.x.gitv.root = tracked_project(&project);
            self.xf.x.gitv.root_of = project;
            self.xf.x.gitv.branches_at = Some(Instant::now());
            if let Some(root) = self.xf.x.gitv.root.clone() {
                self.xf.x.gitv.branches = crate::modules::git::tabs::projects::vcs::branches(&root);
                self.xf.x.gitv.current = crate::platform::git::branch(&root);
                self.xf.x.gitv.too_wide =
                    crate::platform::git::larger(&root).map(|top| crate::modules::git::tabs::projects::vcs::too_wide(&top));
            }
        }
        let Some(root) = self.xf.x.gitv.root.clone() else {
            crate::theme::empty_note(
                ui,
                "empty",
                "This game is not tracked with git",
                "Open Git Tracker from the Kiln home to start tracking it.",
            );
            return;
        };
        let branches = self.xf.x.gitv.branches.clone();
        ui.horizontal(|ui| {
            // "HEAD" for a detached one, as Home says it.
            let current: String = self.xf.x.gitv.current.clone().unwrap_or_else(|| "HEAD".into());
            crate::theme::kit::menu_button(ui, format!("{current} ▾"), |ui| {
                let off = self.xf.x.gitv.too_wide.clone();
                crate::theme::enabled_group(ui, off.is_none(), off.as_deref().unwrap_or_default(), |ui| {
                    for (name, is_current) in &branches {
                        if crate::ui::menu::choice(ui, *is_current, &name).clicked() && !is_current {
                            match net::checkout(&root, name) {
                                Ok(()) => {
                                    notify(Level::Success, format!("Now on {name}"));
                                    acts.push(Act::RefreshFiles);
                                }
                                Err(error) => notify(Level::Error, format!("{error:#}")),
                            }
                            self.xf.x.gitv.branches_at = None;
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.xf.x.gitv.new_branch)
                            .hint_text("New branch name")
                            .desired_width(160.0),
                    );
                    if crate::ui::menu::item(ui, "plus", "Make and switch").clicked() && !self.xf.x.gitv.new_branch.trim().is_empty() {
                        match net::new_branch(&root, self.xf.x.gitv.new_branch.trim()) {
                            Ok(()) => self.xf.x.gitv.new_branch.clear(),
                            Err(error) => notify(Level::Error, format!("{error:#}")),
                        }
                        self.xf.x.gitv.branches_at = None;
                        ui.close();
                    }
                });
            });
            let picked = self.xf.x.gitv.page.picked().map(String::from);
            if picked.is_some() {
                crate::theme::kit::selectable_value(ui, &mut self.xf.x.gitv.blame_on, false, "Changes");
                crate::theme::kit::selectable_value(ui, &mut self.xf.x.gitv.blame_on, true, "Who wrote each line");
            }
            if theme::quiet_button(ui, "Open Git Tracker", "History, branches, push and pull").clicked()
                && let Some(m) = crate::suite::module("projects")
            {
                crate::modules::mailbox::post("workspace", "module", m.id.to_string());
            }
        });
        ui.add_space(4.0);
        if self.xf.x.gitv.blame_on
            && let Some(file) = self.xf.x.gitv.page.picked().map(String::from)
        {
            if self.xf.x.gitv.blame.as_ref().is_none_or(|b| b.0 != file) {
                let text = blame_text(&root, &file).unwrap_or_else(|e| format!("{e:#}"));
                self.xf.x.gitv.blame = Some((file.clone(), text));
            }
            if let Some((_, text)) = &self.xf.x.gitv.blame {
                crate::theme::bars_beside(ui);
                egui::ScrollArea::both().id_salt("eng_git_blame").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                            .extend(),
                    );
                });
            }
            return;
        }
        self.xf.x.gitv.blame = None;
        let page = &mut self.xf.x.gitv.page;
        page.follow(&root);
        page.branch = self.xf.x.gitv.current.clone().unwrap_or_default();
        if page.ui(ui) {
            acts.push(Act::RefreshFiles);
        }
        if page.confirm_window(ui.ctx()) {
            acts.push(Act::RefreshFiles);
        }
    }
}
