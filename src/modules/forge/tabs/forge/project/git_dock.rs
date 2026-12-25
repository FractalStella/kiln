use super::*;
use crate::modules::git::tabs::projects::commit::{BUSY, Commit};
use crate::project::repo::{net, vcs};
use crate::ui::background::{self, Pending};

const READ_EVERY: Duration = Duration::from_secs(3);

/// The repository that the game is in, as the bar of the dock shows it.
struct Tracked {
    /// The project that holds the game.
    root: PathBuf,
    branches: Vec<(String, bool)>,
    /// The checked-out branch, also before the first commit (the branch list is empty then). None: detached.
    current: Option<String>,
    /// Why the branch cannot be switched: the project is one folder of a larger repository.
    too_wide: Option<String>,
}

impl Tracked {
    /// `open` is the project open in Kiln. None when the game is not tracked.
    fn read(game: &Path, open: Option<PathBuf>) -> Option<Tracked> {
        use crate::platform::git;
        let root = tracked_project(game, open)?;
        Some(Tracked {
            branches: vcs::branches(&root),
            current: git::branch(&root),
            too_wide: git::larger(&root).map(|top| vcs::too_wide(&top)),
            root,
        })
    }
}

/// The lines of a file with who wrote each.
struct Blame {
    file: String,
    since: Instant,
    text: Option<String>,
    reading: Option<Pending<String>>,
    /// The file may have changed since it was read. What is on screen stays until it was read again.
    old: bool,
}

#[derive(Default)]
pub struct GitView {
    new_branch: String,
    /// The one that "Make and switch" was pressed for.
    asked_branch: Option<String>,
    /// The game that `tracked` is about.
    game: PathBuf,
    /// None before it was read, Some(None) for a game that is not tracked.
    tracked: Option<Option<Tracked>>,
    reading: Option<Pending<Option<Tracked>>>,
    read_at: Option<Instant>,
    page: Commit,
    blame: Option<Blame>,
    blame_on: bool,
}

impl GitView {
    /// Keeps `tracked` right for the game at `game`.
    fn follow(&mut self, game: &Path) {
        if self.game != game {
            // The commit form stays: the next game can be in the same project.
            let (page, blame_on) = (std::mem::take(&mut self.page), self.blame_on);
            *self = GitView { game: game.to_path_buf(), page, blame_on, ..Default::default() };
        }
        // After reading that broke off, what was read before stays.
        if let Some(Some(tracked)) = background::done(&mut self.reading) {
            // The branch that was asked for is there. A name that git refused stays, to correct it.
            if self.asked_branch.is_some() && tracked.as_ref().and_then(|t| t.current.as_ref()) == self.asked_branch.as_ref() {
                self.asked_branch = None;
                self.new_branch.clear();
            }
            self.tracked = Some(tracked);
        }
        if self.reading.is_none() && self.read_at.is_none_or(|at| at.elapsed() > READ_EVERY) {
            let (game, open) = (game.to_path_buf(), crate::workspace::current_folder());
            self.reading = Some(background::start(move || Tracked::read(&game, open)));
            self.read_at = Some(Instant::now());
        }
    }

    /// Who wrote each line of `file`; None while it is read for the first time.
    fn blamed(&mut self, root: &Path, file: &str) -> Option<&str> {
        let blame = match self.blame.take() {
            Some(blame) if blame.file == file => blame,
            _ => Blame { file: file.to_string(), since: Instant::now(), text: None, reading: None, old: true },
        };
        let blame = self.blame.insert(blame);
        if let Some(text) = background::done(&mut blame.reading) {
            blame.text = Some(text.unwrap_or_else(|| "This file could not be read".into()));
        }
        if blame.old && blame.reading.is_none() {
            blame.old = false;
            let (root, name) = (root.to_path_buf(), file.to_string());
            blame.reading = Some(background::start(move || blame_text(&root, &name).unwrap_or_else(|e| format!("{e:#}"))));
        }
        blame.text.as_deref()
    }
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
fn tracked_project(game: &Path, open: Option<PathBuf>) -> Option<PathBuf> {
    use crate::platform::git;
    let open = open.filter(|folder| folder == game || game.starts_with(folder) && git::toplevel(folder) == git::toplevel(game));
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
        let view = &mut self.xf.x.gitv;
        view.follow(&project);
        let Some(Tracked { root, branches, current, too_wide }) = view.tracked.as_ref().and_then(Option::as_ref) else {
            if view.tracked.is_none() {
                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
                return;
            }
            crate::theme::empty_note(
                ui,
                "empty",
                "This game is not tracked with git",
                "Open Git Tracker from the Kiln home to start tracking it.",
            );
            return;
        };
        let root = root.clone();
        let page = &mut view.page;
        page.follow(&root);
        if page.keep_up(ui.ctx()) {
            view.read_at = None;
            if let Some(blame) = &mut view.blame {
                blame.old = true;
            }
            acts.push(Act::RefreshFiles);
        }
        ui.horizontal(|ui| {
            // "HEAD" for a detached one, as Home says it.
            let shown = current.as_deref().unwrap_or("HEAD");
            crate::theme::kit::menu_button(ui, format!("{shown} ▾"), |ui| {
                let off = too_wide.as_deref().or(page.busy().then_some(BUSY));
                crate::theme::enabled_group(ui, off.is_none(), off.unwrap_or_default(), |ui| {
                    for (name, is_current) in branches {
                        if crate::ui::menu::choice(ui, *is_current, name).clicked() && !is_current {
                            let name = name.clone();
                            page.run("Switching", move |p| net::checkout(p, &name).map(|_| format!("Now on {name}")));
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut view.new_branch).hint_text("New branch name").desired_width(160.0));
                    if crate::ui::menu::item(ui, "plus", "Make and switch").clicked() && !view.new_branch.trim().is_empty() {
                        let name = view.new_branch.trim().to_string();
                        view.asked_branch = Some(name.clone());
                        page.run("Making a branch", move |p| net::new_branch(p, &name).map(|_| format!("Now on {name}")));
                        ui.close();
                    }
                });
            });
            if page.picked().is_some() {
                crate::theme::kit::selectable_value(ui, &mut view.blame_on, false, "Changes");
                crate::theme::kit::selectable_value(ui, &mut view.blame_on, true, "Who wrote each line");
            }
            if theme::quiet_button(ui, "Open Git Tracker", "History, branches, push and pull").clicked()
                && let Some(m) = crate::suite::module("projects")
            {
                crate::modules::mailbox::post("workspace", "module", m.id.to_string());
            }
        });
        page.branch = current.clone().unwrap_or_default();
        ui.add_space(4.0);
        if let Some(file) = page.picked().filter(|_| view.blame_on).map(String::from) {
            if view.blamed(&root, &file).is_none() {
                ui.ctx().request_repaint_after(background::SLOW);
                if view.blame.as_ref().is_some_and(|b| b.since.elapsed() >= background::SLOW) {
                    ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
                }
                return;
            }
            let text = view.blame.as_ref().and_then(|b| b.text.as_deref()).unwrap_or_default();
            crate::theme::bars_beside(ui);
            egui::ScrollArea::both().id_salt("eng_git_blame").auto_shrink([false, false]).show(ui, |ui| {
                let text = egui::RichText::new(text).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY);
                ui.add(egui::Label::new(text).extend());
            });
            return;
        }
        view.blame = None;
        view.page.ui(ui);
        view.page.confirm_window(ui.ctx());
    }
}
