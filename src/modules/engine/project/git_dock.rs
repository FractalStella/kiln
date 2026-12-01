use super::*;
use crate::tabs::projects::{core, net, vcs};
use eframe::egui::{Color32, RichText};

#[derive(Clone, Default)]
pub struct GitView {
    pub file: String,
    pub staged: bool,
    pub blame: bool,
    pub text: String,
    pub new_branch: String,
    pub states: Vec<vcs::FileState>,
    pub states_at: Option<Instant>,
    pub branches: Vec<(String, bool)>,
    reading: Option<std::sync::Arc<std::sync::Mutex<Option<(Vec<vcs::FileState>, Vec<(String, bool)>)>>>>,
}

fn state_color(letter: char) -> Color32 {
    match letter {
        'A' => Color32::from_rgb(130, 196, 100),
        'D' => Color32::from_rgb(220, 90, 80),
        _ => Color32::from_rgb(232, 180, 80),
    }
}

fn blame_text(project: &Path, file: &str) -> Result<String, String> {
    let repository = git2::Repository::open(project).map_err(|error| error.message().to_string())?;
    let blame = repository.blame_file(Path::new(file), None).map_err(|_| "This file has no history yet".to_string())?;
    let current: Vec<u8> = std::fs::read(project.join(file)).map_err(|error| error.to_string())?;
    let blame = blame.blame_buffer(&current).map_err(|error| error.message().to_string())?;
    let mut out: String = String::new();
    for (number, line) in String::from_utf8_lossy(&current).lines().enumerate() {
        let who: String = match blame.get_line(number + 1) {
            Some(hunk) if !hunk.final_commit_id().is_zero() => {
                let id: String = hunk.final_commit_id().to_string();
                let author: String = repository
                    .find_commit(hunk.final_commit_id())
                    .ok()
                    .and_then(|commit| commit.author().name().map(String::from))
                    .unwrap_or_default();
                format!("{} {:<12.12}", &id[..7], author)
            }
            _ => format!("{:<20}", "not committed"),
        };
        out.push_str(&format!("{who} │ {line}\n"));
    }
    Ok(out)
}

impl Engine {
    fn git_show(&mut self, project: &Path) {
        let view: &mut GitView = &mut self.xf.x.gitv;
        if view.file.is_empty() {
            view.text.clear();
            return;
        }
        let result: Result<String, String> =
            if view.blame { blame_text(project, &view.file) } else { vcs::diff(project, &view.file, view.staged) };
        view.text = result.unwrap_or_else(|error| error);
    }

    fn git_reload(&mut self, project: &Path) {
        self.xf.x.gitv.states_at = Some(Instant::now());
        let slot: std::sync::Arc<std::sync::Mutex<Option<(Vec<vcs::FileState>, Vec<(String, bool)>)>>> = Default::default();
        self.xf.x.gitv.reading = Some(slot.clone());
        let folder = project.to_path_buf();
        let ctx = crate::tabs::fd::ctx();
        std::thread::spawn(move || {
            let found = (vcs::file_states(&folder), net::branches(&folder));
            if let Ok(mut s) = slot.lock() {
                *s = Some(found);
            }
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.git_at = Instant::now() - Duration::from_secs(10);
        self.git_show(project);
    }

    pub(super) fn git_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(project) = self.project() else { return };
        if self.xf.x.gitv.states_at.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
            self.git_reload(&project);
        }
        let arrived = self.xf.x.gitv.reading.as_ref().and_then(|r| r.lock().ok().and_then(|mut s| s.take()));
        if let Some((states, branches)) = arrived {
            self.xf.x.gitv.states = states;
            self.xf.x.gitv.branches = branches;
            self.xf.x.gitv.reading = None;
        }
        let states: Vec<vcs::FileState> = self.xf.x.gitv.states.clone();
        let branches: Vec<(String, bool)> = self.xf.x.gitv.branches.clone();
        let mut reload: bool = false;
        ui.columns(3, |columns| {
            let left: &mut egui::Ui = &mut columns[0];
            left.horizontal(|ui| {
                ui.set_min_height(theme::ROW_H);
                let current: String =
                    branches.iter().find(|branch| branch.1).map(|branch| branch.0.clone()).unwrap_or_else(|| "no branch".into());
                ui.menu_button(format!("⎇ {current} ▾"), |ui| {
                    for (name, is_current) in &branches {
                        if ui.selectable_label(*is_current, name).clicked() && !is_current {
                            match net::checkout(&project, name) {
                                Ok(()) => {
                                    notify(Level::Success, format!("Now on {name}"));
                                    acts.push(Act::RefreshFiles);
                                }
                                Err(error) => notify(Level::Error, error),
                            }
                            reload = true;
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(egui::TextEdit::singleline(&mut self.xf.x.gitv.new_branch).hint_text("New branch name").desired_width(160.0));
                    if ui.button("Make and switch").clicked() && !self.xf.x.gitv.new_branch.trim().is_empty() {
                        match net::new_branch(&project, self.xf.x.gitv.new_branch.trim()) {
                            Ok(()) => self.xf.x.gitv.new_branch.clear(),
                            Err(error) => notify(Level::Error, error),
                        }
                        reload = true;
                        ui.close();
                    }
                });
                if crate::theme::small(ui, "Stage all").clicked() {
                    if let Err(error) = vcs::stage_all(&project) {
                        notify(Level::Error, error);
                    }
                    reload = true;
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("eng_git_changes")
                .max_height((left.available_height() - 2.0 * theme::ROW_H - 4.0 * left.spacing().item_spacing.y - 12.0).max(20.0))
                .auto_shrink([false, false])
                .show(left, |ui| {
                    if states.is_empty() {
                        ui.label(RichText::new("Nothing has changed").color(theme::BONE3));
                    }
                    for state in &states {
                        ui.horizontal(|ui| {
                            let mut staged: bool = state.staged.is_some() && state.unstaged.is_none();
                            if ui.checkbox(&mut staged, "").on_hover_text("Include in the next commit").changed() {
                                let result: Result<(), String> =
                                    if staged { vcs::stage(&project, &state.path) } else { vcs::unstage(&project, &state.path) };
                                if let Err(error) = result {
                                    notify(Level::Error, error);
                                }
                                reload = true;
                            }
                            let letter: char = state.unstaged.or(state.staged).unwrap_or('M');
                            ui.label(RichText::new(letter.to_string()).monospace().color(state_color(letter)));
                            let picked: bool = self.xf.x.gitv.file == state.path;
                            if ui
                                .selectable_label(picked, RichText::new(&state.path).size(12.0))
                                .on_hover_text("Show what changed. Double-click opens the file.")
                                .clicked()
                            {
                                self.xf.x.gitv.file = state.path.clone();
                                self.xf.x.gitv.staged = state.unstaged.is_none();
                                reload = true;
                            }
                        });
                    }
                });
            left.add(egui::TextEdit::singleline(&mut self.git_msg).hint_text("Commit message").desired_width(f32::INFINITY));
            left.horizontal(|ui| {
                if theme::quiet_button(ui, "Suggest", "Write a message from the changes").clicked() {
                    self.git_msg = core::suggest_message(&project);
                }
                let has_staged: bool = states.iter().any(|state| state.staged.is_some());
                crate::theme::enabled_group(
                    ui,
                    !self.git_msg.trim().is_empty() && !states.is_empty(),
                    "Write a commit message; there must be changes",
                    |ui| {
                        let label: &str = if has_staged { "Commit ticked" } else { "Commit all" };
                        if theme::primary_button(ui, "", label, "Commit the ticked files, or everything when none is ticked").clicked() {
                            let result: Result<String, String> = if has_staged {
                                vcs::commit_staged(&project, self.git_msg.trim(), false)
                            } else {
                                core::commit_all(&project, self.git_msg.trim())
                            };
                            match result {
                                Ok(hash) => {
                                    notify(Level::Success, format!("Committed {hash}"));
                                    self.git_msg.clear();
                                }
                                Err(error) => notify(Level::Error, error),
                            }
                            reload = true;
                        }
                    },
                );
            });
            let middle: &mut egui::Ui = &mut columns[1];
            middle.horizontal(|ui| {
                ui.set_min_height(theme::ROW_H);
                ui.label(
                    RichText::new(if self.xf.x.gitv.file.is_empty() { "Pick a file".to_string() } else { self.xf.x.gitv.file.clone() })
                        .color(theme::BONE2),
                );
                if !self.xf.x.gitv.file.is_empty() {
                    for (label, blame) in [("Changes", false), ("Who wrote it", true)] {
                        if ui.selectable_label(self.xf.x.gitv.blame == blame, label).clicked() {
                            self.xf.x.gitv.blame = blame;
                            reload = true;
                        }
                    }
                    if crate::theme::small(ui, "Open").clicked() {
                        let file: PathBuf = project.join(&self.xf.x.gitv.file);
                        if file.is_file() {
                            acts.push(Act::OpenFile(file));
                        }
                    }
                }
            });
            egui::ScrollArea::both().id_salt("eng_git_diff").auto_shrink([false, false]).show(middle, |ui| {
                let lines: Vec<&str> = self.xf.x.gitv.text.lines().take(4000).collect();
                for line in lines {
                    let color: Color32 = match line.chars().next() {
                        Some('+') if !self.xf.x.gitv.blame => state_color('A'),
                        Some('-') if !self.xf.x.gitv.blame => state_color('D'),
                        Some('@') if !self.xf.x.gitv.blame => theme::EMBER_HI,
                        _ => theme::BONE2,
                    };
                    ui.add(egui::Label::new(RichText::new(line).monospace().size(12.0).color(color)).extend());
                }
            });
            let right: &mut egui::Ui = &mut columns[2];
            right.horizontal(|ui| {
                ui.set_min_height(theme::ROW_H);
                ui.label(RichText::new("History").color(theme::BONE2));
            });
            egui::ScrollArea::vertical().id_salt("eng_git_log").auto_shrink([false, false]).show(right, |ui| {
                for row in &self.git_rows {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&row.hash).monospace().color(theme::EMBER_HI).size(12.0));
                        for name in &row.refs {
                            ui.label(RichText::new(name).size(11.0).color(theme::BONE3));
                        }
                        ui.label(RichText::new(&row.subject).size(12.0));
                        ui.label(RichText::new(format!("{} · {}", row.author, row.when)).size(11.0).color(theme::BONE3));
                    });
                }
            });
        });
        if reload {
            self.git_reload(&project);
        }
    }
}
