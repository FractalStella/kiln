//! The one row at the top: which project and branch this is, and what goes to and comes from the server.
use super::*;
use crate::ui::menu;
use crate::util::text::pl;

/// The longest project or branch name the row shows whole; the rest is in its tooltip.
const NAME_CHARS: usize = 28;

/// `name`, cut at the end when it is too long for the row.
fn short(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_string();
    }
    name.chars().take(NAME_CHARS - 1).chain(['…']).collect()
}

const OPEN_FOLDER: &str = "Open folder";
const FOLDER_TIP: &str = "Show the project folder in your file manager";

/// What opening the project does: the words of the row and its tip.
fn open_words(p: &Project, editor: &str) -> (&'static str, &'static str) {
    if !editor.trim().is_empty() {
        ("Open in editor", "Open the project in the editor chosen in ☰ > Project setup")
    } else if p.kind != Kind::Godot {
        (OPEN_FOLDER, FOLDER_TIP)
    } else if crate::project::godot::is_game(&p.path) {
        ("Open in Forge", "Open the game in Forge")
    } else {
        ("Open in Godot", "Open the project in the Godot editor")
    }
}

/// The menu under the project's name: its folder, its page and its people.
pub(super) fn project_menu(ui: &mut egui::Ui, p: &Project, editor: &str, acts: &mut Vec<Act>) {
    let mut row = |ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, act: Act| {
        if menu::item(ui, icon, label).on_hover_text(tip).clicked() {
            acts.push(act);
            ui.close();
        }
    };
    let (label, tip) = open_words(p, editor);
    row(ui, "open", label, tip, Act::Open);
    if label != OPEN_FOLDER {
        row(ui, "folder", OPEN_FOLDER, FOLDER_TIP, Act::Folder);
    }
    if let Some(url) = git_address::web_url(&p.remote) {
        row(ui, "link", "Open in browser", "Open the repository's web page", Act::Url(url));
    }
    row(ui, "text", "Open in terminal", "A shell in the project folder, for any other git command", Act::Terminal);
    let path = p.path.to_string_lossy().into_owned();
    row(ui, "copy", "Copy the folder's path", &path, Act::Copy(path.clone()));
    if github::github_slug(&p.remote).is_some() {
        ui.separator();
        row(ui, "team", "Add collaborator…", "Invite someone on GitHub to this repository", Act::Invite);
    }
}

impl Projects {
    pub(super) fn headline(&mut self, ui: &mut egui::Ui) {
        let project = self.open_project().cloned();
        let editor = project.as_ref().map(|p| self.pcfg(&p.path).editor).unwrap_or_default();
        let (in_project, everything, busy) = (self.local.is_some(), self.everything, self.commit.busy());
        if project.is_none() && !in_project {
            return;
        }
        let (mut left, mut right) = (vec![], vec![]);
        theme::module_bar(
            ui,
            "projects",
            |ui| {
                if in_project && everything {
                    if theme::icon_text_button(ui, "left", "This project only", false, "Back to the project you are working in").clicked() {
                        left.push(Act::Scope(false));
                    }
                } else if in_project && theme::quiet_button(ui, "All projects", "See every project on this computer").clicked() {
                    left.push(Act::Scope(true));
                }
                let Some(p) = &project else { return };
                let name = p.name();
                let mut tip = format!("{name}, in {}", p.path.display());
                if let Some(top) = &p.larger {
                    tip.push_str(&format!("\nOne folder of the repository in {}", top.display()));
                }
                let button = theme::icon_text_button(ui, "folder", &short(&name), false, &tip);
                menu::of(&button).show(|ui| project_menu(ui, p, &editor, &mut left));
                if !p.is_git || !p.read {
                    return;
                }
                let branch = if p.branch.is_empty() { "No branch" } else { p.branch.as_str() };
                if theme::icon_text_button(ui, "git", &short(branch), false, &format!("On {branch}. Show the branches")).clicked() {
                    left.push(Act::Show(docks::BRANCHES));
                }
            },
            |ui| {
                let Some(p) = project.as_ref().filter(|p| p.is_git && p.read) else { return };
                let mut button = |ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, act: Act, off: Option<&str>| {
                    let off = off.or(busy.then_some(commit::BUSY));
                    let add = |ui: &mut egui::Ui| {
                        if label.is_empty() { theme::icon_btn(ui, icon, tip) } else { theme::btn_icon(ui, icon, label) }
                    };
                    let resp = theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), add).inner;
                    let resp = if label.is_empty() { resp } else { resp.on_hover_text(tip) };
                    if resp.clicked() {
                        right.push(act);
                    }
                };
                if p.remote.is_empty() {
                    button(
                        ui,
                        "export",
                        "Publish to GitHub…",
                        "Create a GitHub repository and push. You are asked who can see it",
                        Act::AskPublish,
                        p.too_wide().as_deref(),
                    );
                    return;
                }
                let whole = vcs::whole(p.larger.as_deref());
                let no_pull = vcs::no_pull(p.larger.as_deref(), p.ahead, p.behind);
                button(ui, "up", &counted("Push", p.ahead), &format!("Share your commits{whole}"), Act::Push, None);
                button(ui, "down", &counted("Pull", p.behind), &format!("Get your teammates' work{whole}"), Act::Pull, no_pull.as_deref());
                button(ui, "sync", "", "Check for new work, without changing your files", Act::Fetch, None);
            },
        );
        self.acts.extend(left);
        self.acts.extend(right);
    }

    /// The bottom line: what runs now or where you are, and who and what GitHub sees. With none of these there is no bar.
    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let open = self.open_git();
        if self.job.is_none() && self.commit.doing().is_none() && open.is_none() && self.cfg.login.is_empty() {
            return;
        }
        theme::status_bar(
            ui,
            "projects",
            |ui| {
                if let Some(p) = open {
                    if !p.branch.is_empty() {
                        theme::fact(ui, "branch", p.branch.clone()).on_hover_text("The branch you are on");
                    }
                    if let Some(files) = self.commit.count() {
                        theme::fact(ui, "changes", changes(files));
                    }
                }
                // Last, so that the others keep their place when it comes and goes.
                if self.job.is_some() {
                    theme::fact(ui, "job", self.log.first().cloned().unwrap_or_default());
                } else if let Some(task) = self.commit.doing() {
                    theme::fact(ui, "job", format!("{task}…"));
                } else if let Some(task) = crate::modules::work_now().first().filter(|_| self.commit.busy()) {
                    // Started from Home, from Forge or for another project.
                    theme::fact(ui, "job", format!("{task}…"));
                } else if self.rx.is_some() {
                    theme::fact(ui, "scan", "Scanning…");
                }
            },
            |ui| {
                if let Some(slug) = self.open_project().and_then(|p| github::github_slug(&p.remote)) {
                    theme::fact(ui, "repository", slug);
                }
                if !self.cfg.login.is_empty() {
                    theme::fact(ui, "account", format!("Signed in as {}", self.cfg.login));
                }
            },
        );
    }
}

/// How many files differ from the last commit, in words.
fn changes(files: usize) -> String {
    if files == 0 { "No changes".into() } else { pl(format!("{files} change(s)")) }
}

/// "Push 2 commits", or just "Push" when git counts none: a branch that was never pushed counts none either.
fn counted(verb: &str, commits: usize) -> String {
    if commits == 0 { verb.to_string() } else { pl(format!("{verb} {commits} commit(s)")) }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/headline/tests.rs"]
mod tests;
