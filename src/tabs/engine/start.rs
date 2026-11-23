use super::forge::{self, Station};
use super::kind_glyphs;
use super::kinds::Glyph;
use super::newgame::{self, TEMPLATES};
use super::*;
use eframe::egui::{vec2, Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind};

pub struct Wizard {
    pub open: bool,
    pub template: usize,
    pub name: String,
    pub folder: String,
    pub git: bool,
    pub error: String,
}

impl Default for Wizard {
    fn default() -> Self {
        let home: PathBuf = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        Wizard { open: false, template: 0, name: "My game".into(), folder: home.join("Projects").to_string_lossy().into_owned(), git: true, error: String::new() }
    }
}

pub const WAY: [(Station, &str); 6] = [
    (Station::Cast, "Your characters: portraits, outfits, voices and numbers"),
    (Station::Moments, "The pieces of content: a picture, a scene, a cutscene"),
    (Station::Flow, "How the story moves from one thing to the next"),
    (Station::Ledger, "Kiln keeps track of what the player can unlock"),
    (Station::Fire, "One press builds your game for each store"),
    (Station::Anvil, "Play it live while you keep working"),
];

pub struct Step {
    pub station: Station,
    pub title: String,
    pub detail: String,
}

pub fn next_step(cast: usize, moments: usize, events: usize, lit: usize, crucibles: usize) -> Step {
    let make = |station: Station, title: &str, detail: &str| Step { station, title: title.to_string(), detail: detail.to_string() };
    if cast == 0 {
        make(Station::Cast, "Add your first character", "Characters are cards. Everything else in the game points at them.")
    } else if moments == 0 {
        make(Station::Moments, "Make your first moment", "A moment is one piece of content: a scene, a picture to unlock, a cutscene.")
    } else if events == 0 {
        make(Station::Flow, "Write the flow", "Link your moments with events so the story moves.")
    } else if lit < moments {
        make(Station::Ledger, "Some moments can never be unlocked", "Open the Ledger to see which ones and what unlocks them.")
    } else if crucibles == 0 {
        make(Station::Fire, "Set up your first build", "A crucible is a build for one store or one audience.")
    } else {
        make(Station::Anvil, "Play it", "Light the Anvil and try your game. Changes show up while it runs.")
    }
}

pub fn way_progress(cast: usize, moments: usize, events: usize, lit: usize, crucibles: usize) -> [bool; 6] {
    [cast > 0, moments > 0, events > 0, moments > 0 && lit >= moments, crucibles > 0, false]
}

pub fn next_step_card(ui: &mut egui::Ui, step: &Step, done: [bool; 6]) -> Option<Station> {
    let mut go: Option<Station> = None;
    egui::Frame::new().fill(theme::INK2).corner_radius(12.0).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("What to do next").size(11.5).color(theme::BONE3));
                ui.label(RichText::new(&step.title).size(20.0).strong().color(theme::BONE));
                ui.label(RichText::new(&step.detail).size(12.5).color(theme::BONE2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, "", "Go", "Open it").clicked() {
                    go = Some(step.station);
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            for (index, (station, _)) in WAY.iter().enumerate() {
                let name: &str = forge::STATIONS.iter().find(|entry| entry.0 == *station).map(|entry| entry.1).unwrap_or("");
                let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(112.0, 28.0), egui::Sense::click());
                let painter: egui::Painter = ui.painter().clone();
                painter.rect_filled(rect, 14.0, if response.hovered() { theme::INK3 } else { theme::INK1 });
                painter.rect_stroke(rect, 14.0, Stroke::new(1.0, if done[index] { theme::EMBER_DIM } else { theme::INK3 }), StrokeKind::Inside);
                forge::glyph(&painter, rect.left_center() + vec2(16.0, 0.0), *station, if done[index] { theme::EMBER_HI } else { theme::BONE3 });
                painter.text(rect.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.0), if done[index] { theme::BONE } else { theme::BONE2 });
                if done[index] {
                    painter.circle_filled(rect.right_center() + vec2(-12.0, 0.0), 3.5, theme::EMBER);
                }
                if response.on_hover_text(WAY[index].1).clicked() {
                    go = Some(*station);
                }
            }
        });
    });
    go
}

impl Engine {
    pub(super) fn open_game(&mut self, path: PathBuf) {
        if !self.projects.contains(&path) {
            self.projects.insert(0, path.clone());
        }
        if self.proj.as_ref() != Some(&path) {
            if self.host.is_some() {
                self.stop();
            }
            self.crash = Crash::default();
            self.proj = Some(path);
            self.scene = None;
            self.xf.heat = Default::default();
        }
        self.xf.x.start_open = false;
        self.xf.station = Station::Forge;
    }

    fn modified_secs(path: &Path) -> u64 {
        std::fs::metadata(path.join("project.godot")).and_then(|meta| meta.modified()).map(forge::secs).unwrap_or(0)
    }

    fn template_card(ui: &mut egui::Ui, index: usize) -> bool {
        let template: &newgame::Template = &TEMPLATES[index];
        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), egui::Sense::click());
        let painter: egui::Painter = ui.painter().clone();
        painter.rect_filled(rect, 10.0, if response.hovered() { theme::INK3 } else { theme::INK2 });
        painter.rect_stroke(rect, 10.0, Stroke::new(1.0, if response.hovered() { theme::EMBER_DIM } else { theme::INK3 }), StrokeKind::Inside);
        kind_glyphs::paint(&painter, rect.left_center() + vec2(30.0, 0.0), template.glyph, theme::EMBER_HI);
        painter.text(rect.left_center() + vec2(60.0, -10.0), Align2::LEFT_CENTER, template.title, FontId::proportional(15.0), theme::BONE);
        painter.text(rect.left_center() + vec2(60.0, 11.0), Align2::LEFT_CENTER, template.blurb, FontId::proportional(11.5), theme::BONE3);
        response.clicked()
    }

    fn wizard_window(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.xf.x.wizard.open {
            return None;
        }
        if let Some(mut picked) = fd::take_many("newgame_folder") {
            if let Some(folder) = picked.pop() {
                self.xf.x.wizard.folder = folder.to_string_lossy().into_owned();
            }
        }
        let mut created: Option<PathBuf> = None;
        let mut open: bool = true;
        let mut want_folder: bool = false;
        let index: usize = self.xf.x.wizard.template.min(TEMPLATES.len() - 1);
        egui::Window::new("Start a new game").open(&mut open).collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).default_width(520.0).show(ctx, |ui| {
            let template: &newgame::Template = &TEMPLATES[index];
            ui.label(RichText::new(template.title).size(18.0).strong().color(theme::BONE));
            ui.label(RichText::new(template.blurb).color(theme::BONE2));
            ui.add_space(4.0);
            for line in template.gets {
                ui.label(RichText::new(format!("•  {line}")).size(12.0).color(theme::BONE3));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 20.0], egui::Label::new("Name"));
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.name).desired_width(f32::INFINITY));
            });
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 20.0], egui::Label::new("Folder"));
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.folder).desired_width(ui.available_width() - 90.0));
                if ui.button("Choose...").clicked() {
                    want_folder = true;
                }
            });
            ui.label(RichText::new(format!("It will live in {}", Path::new(&self.xf.x.wizard.folder).join(newgame::clean_name(&self.xf.x.wizard.name)).display())).size(11.5).color(theme::BONE3));
            ui.checkbox(&mut self.xf.x.wizard.git, "Keep a history of changes (git)");
            if !self.xf.x.wizard.error.is_empty() {
                ui.label(RichText::new(&self.xf.x.wizard.error).color(Color32::from_rgb(230, 110, 90)));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "", "Make the game", "Create the folder and open it").clicked() {
                    match newgame::create(Path::new(&self.xf.x.wizard.folder), &self.xf.x.wizard.name, template, self.xf.x.wizard.git) {
                        Ok(path) => created = Some(path),
                        Err(error) => self.xf.x.wizard.error = error,
                    }
                }
                if ui.button("Cancel").clicked() {
                    self.xf.x.wizard.open = false;
                }
            });
        });
        if want_folder {
            fd::pick_folder("newgame_folder", || rfd::FileDialog::new());
        }
        if !open {
            self.xf.x.wizard.open = false;
        }
        if created.is_some() {
            self.xf.x.wizard.open = false;
            self.xf.x.wizard.error.clear();
        }
        created
    }

    pub(super) fn start_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut open_path: Option<PathBuf> = None;
        let mut want_pick: bool = false;
        let mut want_refresh: bool = false;
        let current: Option<PathBuf> = self.proj.clone();
        let now: u64 = forge::secs(std::time::SystemTime::now());
        let mut games: Vec<(PathBuf, u64)> = self.projects.iter().map(|path| (path.clone(), Self::modified_secs(path))).collect();
        games.sort_by(|a, b| b.1.cmp(&a.1));
        let mut chosen_template: Option<usize> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(28))).show_inside(ui, |ui| {
            theme::heat_lines(ui, ui.max_rect(), 0.5);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.label(RichText::new("Kiln Engine").size(32.0).strong().color(theme::BONE));
                ui.label(RichText::new("Make games from characters, moments and stories. Kiln builds the machinery around them.").size(14.0).color(theme::BONE2));
                ui.add_space(16.0);
                ui.label(RichText::new("How it works").size(13.0).strong().color(theme::EMBER_HI));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    for (index, (station, line)) in WAY.iter().enumerate() {
                        let name: &str = forge::STATIONS.iter().find(|entry| entry.0 == *station).map(|entry| entry.1).unwrap_or("");
                        let (rect, _): (Rect, egui::Response) = ui.allocate_exact_size(vec2(190.0, 92.0), egui::Sense::hover());
                        let painter: egui::Painter = ui.painter().clone();
                        painter.rect_filled(rect, 10.0, theme::INK2);
                        painter.rect_stroke(rect, 10.0, Stroke::new(1.0, theme::INK3), StrokeKind::Inside);
                        forge::glyph(&painter, rect.left_top() + vec2(26.0, 26.0), *station, theme::EMBER_HI);
                        painter.text(rect.left_top() + vec2(48.0, 26.0), Align2::LEFT_CENTER, format!("{}  {}", index + 1, name), FontId::proportional(14.0), theme::BONE);
                        let galley = painter.layout(line.to_string(), FontId::proportional(11.5), theme::BONE3, rect.width() - 24.0);
                        painter.galley(rect.left_top() + vec2(14.0, 46.0), galley, theme::BONE3);
                    }
                });
                ui.add_space(22.0);
                ui.columns(2, |columns| {
                    columns[0].label(RichText::new("Start a new game").size(16.0).strong().color(theme::BONE));
                    columns[0].add_space(6.0);
                    for index in 0..TEMPLATES.len() {
                        if Self::template_card(&mut columns[0], index) {
                            chosen_template = Some(index);
                        }
                        columns[0].add_space(6.0);
                    }
                    columns[1].horizontal(|ui| {
                        ui.label(RichText::new("Your games").size(16.0).strong().color(theme::BONE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::quiet_button(ui, "Refresh", "Look for games again").clicked() {
                                want_refresh = true;
                            }
                            if theme::quiet_button(ui, "Open a folder...", "Open a game that lives somewhere else").clicked() {
                                want_pick = true;
                            }
                        });
                    });
                    columns[1].add_space(6.0);
                    if games.is_empty() {
                        columns[1].label(RichText::new("No games yet. Start one on the left.").color(theme::BONE3));
                    }
                    for (path, modified) in &games {
                        let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let parent: String = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                        let (rect, response): (Rect, egui::Response) = columns[1].allocate_exact_size(vec2(columns[1].available_width(), 58.0), egui::Sense::click());
                        let painter: egui::Painter = columns[1].painter().clone();
                        let is_current: bool = current.as_ref() == Some(path);
                        painter.rect_filled(rect, 10.0, if response.hovered() { theme::INK3 } else { theme::INK2 });
                        painter.rect_stroke(rect, 10.0, Stroke::new(1.0, if is_current { theme::EMBER_DIM } else { theme::INK3 }), StrokeKind::Inside);
                        kind_glyphs::paint(&painter, rect.left_center() + vec2(26.0, 0.0), Glyph::Scene, if is_current { theme::EMBER_HI } else { theme::BONE2 });
                        painter.text(rect.left_center() + vec2(54.0, -9.0), Align2::LEFT_CENTER, &name, FontId::proportional(14.0), theme::BONE);
                        painter.text(rect.left_center() + vec2(54.0, 11.0), Align2::LEFT_CENTER, &parent, FontId::proportional(10.5), theme::BONE3);
                        let ago: String = if *modified == 0 { String::new() } else { forge::ago(now, *modified) };
                        painter.text(rect.right_center() + vec2(-14.0, -8.0), Align2::RIGHT_CENTER, if is_current { "open now".to_string() } else { ago }, FontId::proportional(11.0), if is_current { theme::EMBER_HI } else { theme::BONE3 });
                        if response.clicked() {
                            open_path = Some(path.clone());
                        }
                        columns[1].add_space(6.0);
                    }
                });
            });
        });
        if let Some(index) = chosen_template {
            self.xf.x.wizard.template = index;
            self.xf.x.wizard.open = true;
            self.xf.x.wizard.error.clear();
        }
        if let Some(path) = self.wizard_window(ctx) {
            notify(Level::Success, format!("Made {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            open_path = Some(path);
        }
        if want_pick {
            fd::pick_folder("engine_pick", || rfd::FileDialog::new());
        }
        if want_refresh {
            let mut found: Vec<PathBuf> = crate::tabs::projects::godot_projects();
            for known in &self.projects {
                if !found.contains(known) {
                    found.push(known.clone());
                }
            }
            self.projects = found;
        }
        if let Some(path) = open_path {
            self.open_game(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_step_follows_the_workflow() {
        assert!(next_step(0, 0, 0, 0, 0).station == Station::Cast);
        assert!(next_step(2, 0, 0, 0, 0).station == Station::Moments);
        assert!(next_step(2, 3, 0, 0, 0).station == Station::Flow);
        assert!(next_step(2, 3, 4, 1, 0).station == Station::Ledger);
        assert!(next_step(2, 3, 4, 3, 0).station == Station::Fire);
        assert!(next_step(2, 3, 4, 3, 1).station == Station::Anvil);
    }

    #[test]
    fn progress_marks_what_is_done() {
        assert_eq!(way_progress(0, 0, 0, 0, 0), [false; 6]);
        assert_eq!(way_progress(1, 2, 1, 2, 1), [true, true, true, true, true, false]);
        assert_eq!(way_progress(1, 2, 1, 1, 0), [true, true, true, false, false, false]);
    }

    #[test]
    fn the_way_covers_each_station_once() {
        for (index, (station, _)) in WAY.iter().enumerate() {
            assert!(WAY.iter().skip(index + 1).all(|other| other.0 != *station));
        }
    }
}
