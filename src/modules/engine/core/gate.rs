use super::newgame::TEMPLATES;
use super::*;
use crate::workspace;
use eframe::egui::RichText;

#[derive(Default)]
pub(crate) struct Gate {
    pub(super) seen: Option<Option<PathBuf>>,
    pub picked: bool,
    games: Option<(PathBuf, Instant, Vec<PathBuf>)>,
}

#[derive(Debug, PartialEq)]
pub(super) enum Follow {
    Keep,
    Open(PathBuf),
    Close,
}

pub(super) fn follow(first: bool, picked: bool, open: Option<&Path>, project: Option<&Path>, games: &[PathBuf]) -> Follow {
    match project {
        None => {
            if first && picked {
                Follow::Keep
            } else if open.is_some() {
                Follow::Close
            } else {
                Follow::Keep
            }
        }
        Some(folder) => {
            if open.is_some_and(|o| o.starts_with(folder) && games.iter().any(|g| g == o)) {
                Follow::Keep
            } else if let Some(game) = games.first() {
                Follow::Open(game.clone())
            } else if open.is_some() {
                Follow::Close
            } else {
                Follow::Keep
            }
        }
    }
}

impl Engine {
    fn gate_games(&mut self, folder: &Path) -> Vec<PathBuf> {
        if let Some((seen, at, list)) = &self.xf.x.gate.games
            && seen == folder
            && at.elapsed() < Duration::from_secs(2)
        {
            return list.clone();
        }
        let list = workspace::games_in(folder);
        self.xf.x.gate.games = Some((folder.to_path_buf(), Instant::now(), list.clone()));
        list
    }

    pub(super) fn follow_kiln_project(&mut self) {
        let project = workspace::current_folder();
        if self.xf.x.gate.seen.as_ref() == Some(&project) {
            return;
        }
        let first = self.xf.x.gate.seen.is_none();
        self.xf.x.gate.seen = Some(project.clone());
        self.xf.x.gate.games = None;
        let games = project.as_deref().map(|f| self.gate_games(f)).unwrap_or_default();
        match follow(first, self.xf.x.gate.picked, self.proj.as_deref(), project.as_deref(), &games) {
            Follow::Keep => {}
            Follow::Open(game) => {
                self.open_game(game);
                self.xf.x.gate.picked = false;
            }
            Follow::Close => {
                if self.host.is_some() || self.starting.is_some() {
                    self.stop();
                }
                self.crash = Crash::default();
                self.proj = None;
                self.scene = None;
                self.flush_embedded();
                self.emb.clear();
                self.xf.x.start_open = true;
            }
        }
        if let Some(folder) = &project {
            self.projects = games;
            if let Some(open) = &self.proj
                && !self.projects.contains(open)
                && open.starts_with(folder)
            {
                self.projects.push(open.clone());
            }
        }
    }

    pub(super) fn gate_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let project = workspace::current_folder();
        let games = project.as_deref().map(|f| self.gate_games(f)).unwrap_or_default();
        let mut open: Option<PathBuf> = None;
        let mut template: Option<usize> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show_inside(
            ui,
            |ui| {
                theme::heat_lines(ui, ui.max_rect(), 0.5);
                crate::wallpaper::draw(ui, ui.max_rect(), "engine_start");
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.14).clamp(20.0, 120.0));
                        ui.set_max_width(720.0);
                        let title = |ui: &mut egui::Ui, head: &str, about: &str| {
                            ui.label(RichText::new(head).size(24.0).strong().color(theme::BONE));
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(RichText::new(about).size(14.0).color(theme::BONE2)).wrap());
                            ui.add_space(18.0);
                        };
                        if project.is_none() {
                            title(
                                ui,
                                "Open a project first",
                                "Pick a project on the Kiln home, make a new one, or bring in a Godot game you have.",
                            );
                            if theme::primary_button(ui, "", "Go to the Kiln home", "Choose a project there").clicked() {
                                crate::tabs::mailbox::post("workspace", "home", String::new());
                            }
                            ui.add_space(8.0);
                            if ui.button("New project…").clicked() {
                                crate::tabs::mailbox::post("workspace", "new", String::new());
                            }
                            if ui.button("Import a Godot project…").clicked() {
                                crate::tabs::mailbox::post("workspace", "import", String::new());
                            }
                            if let Some(open_now) = self.proj.clone() {
                                ui.add_space(8.0);
                                if ui.button("Back to the open game").clicked() {
                                    open = Some(open_now);
                                }
                            }
                        } else if games.is_empty() {
                            title(
                                ui,
                                "This project has no game yet",
                                "Pick a starting point. The game is made inside the project's folder.",
                            );
                            let width: f32 = ((ui.available_width().min(720.0) - 20.0) / 3.0).max(120.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(width * 3.0 + 20.0, 90.0),
                                egui::Layout::left_to_right(egui::Align::TOP),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    for index in 0..TEMPLATES.len() {
                                        if Self::template_tile(ui, index, false, width) {
                                            template = Some(index);
                                        }
                                    }
                                },
                            );
                            ui.add_space(16.0);
                            if ui
                                .button("Import a Godot project…")
                                .on_hover_text("It is added to the Kiln home as a project of its own")
                                .clicked()
                            {
                                crate::tabs::mailbox::post("workspace", "import", String::new());
                            }
                        } else {
                            title(ui, "Games in this project", "Open one to work on it.");
                            for game in &games {
                                let name =
                                    game.file_name().map_or_else(|| game.display().to_string(), |n| n.to_string_lossy().into_owned());
                                if ui
                                    .add(egui::Button::new(RichText::new(name).size(15.0)).min_size(egui::vec2(320.0, 36.0)))
                                    .on_hover_text(game.display().to_string())
                                    .clicked()
                                {
                                    open = Some(game.clone());
                                }
                            }
                            ui.add_space(12.0);
                            if ui.button("Add another game…").clicked() {
                                template = Some(0);
                            }
                        }
                    });
                });
            },
        );
        if let Some(index) = template
            && let Some(folder) = project.clone()
        {
            self.xf.x.wizard.chosen = games.is_empty();
            self.xf.x.wizard.template = index;
            self.xf.x.wizard.open = true;
            self.xf.x.wizard.error.clear();
            self.xf.x.wizard.folder = folder.to_string_lossy().into_owned();
            self.xf.x.wizard.git = false;
            if let Some(name) = folder.file_name() {
                self.xf.x.wizard.name = name.to_string_lossy().into_owned();
            }
        }
        if let Some(path) = self.wizard_window(ctx) {
            self.xf.x.gate.games = None;
            open = Some(path);
        }
        if let Some(path) = open {
            self.open_game(path);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/gate/tests.rs"]
mod tests;
