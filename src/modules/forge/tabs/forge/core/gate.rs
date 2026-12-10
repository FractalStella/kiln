use super::newgame::TEMPLATES;
use super::*;
use crate::workspace;
use eframe::egui::RichText;

#[derive(Default)]
pub(crate) struct Gate {
    pub(super) seen: Option<Option<PathBuf>>,
    pub picked: bool,
    games: Option<(PathBuf, Instant, Vec<PathBuf>)>,
    pictures: std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>,
    // Pictures being read on a worker thread: a game folder can hold a big icon, and the page must not wait for it.
    loading: std::collections::HashMap<PathBuf, std::sync::mpsc::Receiver<Option<image::RgbaImage>>>,
}

pub(super) fn game_picture(game: &Path) -> Option<image::RgbaImage> {
    // The icon the game names in project.godot first, then the usual file names. Godot's stock robot never shows:
    // Kiln's logo stands in for it (the game's own file is left as it is).
    let named = std::fs::read_to_string(game.join("project.godot"))
        .ok()
        .and_then(|t| super::refs::ini_get(&t, "application", "config/icon"))
        .map(|v| v.trim().trim_matches('"').trim_start_matches("res://").to_string())
        .filter(|v| !v.is_empty());
    let candidates = named.into_iter().chain(["thumbnail.png", "icon.png", "icon.svg"].map(String::from));
    for name in candidates {
        let path = game.join(&name);
        if !path.is_file() {
            continue;
        }
        if name.ends_with(".svg") {
            let text = std::fs::read_to_string(&path).ok()?;
            let text = if crate::modules::forge::branding::is_stock_godot_icon(&text) { super::newgame::KILN_LOGO } else { &text };
            let (w, h, pixels) = crate::util::svg::rasterize(text, 96, 96)?;
            return image::RgbaImage::from_raw(w as u32, h as u32, pixels);
        }
        if let Ok(loaded) = image::open(&path) {
            return Some(loaded.thumbnail(96, 96).to_rgba8());
        }
    }
    None
}

// Where Forge notes that a game was opened: in the game's private .kiln folder (git-ignored), so the project's
// last-used game is known without a settings entry.
fn opened_mark(game: &Path) -> PathBuf {
    game.join(".kiln").join("last_opened")
}

pub(super) fn mark_opened(game: &Path) {
    let _ = std::fs::write(opened_mark(game), "");
}

/// The game opened last first; games never opened keep their name order after it.
pub(super) fn by_last_use(games: &mut [PathBuf]) {
    let when = |g: &PathBuf| std::fs::metadata(opened_mark(g)).and_then(|m| m.modified()).ok();
    games.sort_by(|a, b| when(b).cmp(&when(a)).then_with(|| a.cmp(b)));
}

// One game on the gate: its picture, its name and when it was last opened; the whole card opens it.
fn game_card(ui: &mut egui::Ui, game: &Path, picture: Option<&egui::TextureHandle>) -> egui::Response {
    const PIC: f32 = 56.0;
    let name = workspace::godot_name(game)
        .unwrap_or_else(|| game.file_name().map_or_else(|| game.display().to_string(), |n| n.to_string_lossy().into_owned()));
    let when = std::fs::metadata(opened_mark(game)).and_then(|m| m.modified()).ok();
    let size = egui::vec2(ui.available_width().min(420.0), PIC + 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, if resp.hovered() { theme::SURFACE_RAISED } else { theme::SURFACE });
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 8.0), egui::vec2(PIC, PIC));
    match picture {
        Some(t) => {
            egui::Image::new(t).corner_radius(6.0).paint_at(ui, pic);
        }
        None => {
            p.rect_filled(pic, 6.0, theme::SURFACE_SUNKEN);
        }
    }
    let x = pic.right() + 12.0;
    p.text(
        egui::pos2(x, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        &name,
        egui::FontId::new(theme::text::HEADING, theme::semibold()),
        theme::TEXT,
    );
    let sub = when.map_or_else(|| "Not opened in Kiln yet".to_string(), |t| format!("Opened {}", crate::util::time::ago_since(t)));
    p.text(egui::pos2(x, rect.center().y + 11.0), egui::Align2::LEFT_CENTER, sub, egui::FontId::proportional(theme::text::SMALL), theme::TEXT_SECONDARY);
    resp.on_hover_text(game.display().to_string()).on_hover_cursor(egui::CursorIcon::PointingHand)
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
    // The game's picture, read on a worker thread the first time; None until it arrives (or if the game has none).
    fn game_picture_texture(&mut self, ctx: &egui::Context, game: &Path) -> Option<egui::TextureHandle> {
        let gate = &mut self.xf.x.gate;
        if let Some(t) = gate.pictures.get(game) {
            return t.clone();
        }
        match gate.loading.get(game).map(|rx| rx.try_recv()) {
            None => {
                let (tx, rx) = std::sync::mpsc::channel();
                let (g, cx) = (game.to_path_buf(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(game_picture(&g));
                    cx.request_repaint();
                });
                gate.loading.insert(game.to_path_buf(), rx);
                None
            }
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => None,
            Some(got) => {
                gate.loading.remove(game);
                let tex = got.ok().flatten().map(|small| {
                    let size = [small.width() as usize, small.height() as usize];
                    ctx.load_texture(game.display().to_string(), egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw()), Default::default())
                });
                gate.pictures.insert(game.to_path_buf(), tex.clone());
                tex
            }
        }
    }

    fn gate_games(&mut self, folder: &Path) -> Vec<PathBuf> {
        if let Some((seen, at, list)) = &self.xf.x.gate.games
            && seen == folder
            && at.elapsed() < Duration::from_secs(2)
        {
            return list.clone();
        }
        let mut list = workspace::games_in(folder);
        by_last_use(&mut list);
        self.xf.x.gate.games = Some((folder.to_path_buf(), Instant::now(), list.clone()));
        list
    }

    pub(super) fn follow_kiln_project(&mut self) {
        let project = workspace::current_folder();
        if self.xf.x.gate.seen.as_ref() == Some(&project) {
            // A game that lands in the project after it was opened (a clone or a pull finished) opens by itself,
            // the same as one that was there already. Only while the project had none: a game the user closed stays closed.
            if self.proj.is_none()
                && self.projects.is_empty()
                && let Some(folder) = &project
            {
                let games = self.gate_games(folder);
                if let Some(game) = games.first().cloned() {
                    self.projects = games;
                    self.open_game(game);
                    self.apply_workspace(1);
                    self.xf.x.gate.picked = false;
                }
            }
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
                self.apply_workspace(1);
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(16))).show(
            ui,
            |ui| {
                let page = ui.max_rect();
                let lines = theme::heat_lines_later(ui);
                crate::wallpaper::draw(ui, page, "engine_start");
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.14).clamp(20.0, 120.0));
                        ui.set_max_width(720.0);
                        let title = |ui: &mut egui::Ui, head: &str, about: &str| {
                            ui.label(RichText::new(head).size(crate::theme::text::TITLE).strong().color(theme::TEXT));
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(RichText::new(about).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap(),
                            );
                            ui.add_space(18.0);
                        };
                        if project.is_none() {
                            title(
                                ui,
                                "Open a project first",
                                "Pick a project on the Kiln home, make a new one, or bring in a Godot game you have.",
                            );
                            if theme::primary_button(ui, "", "Go to the Kiln home", "Choose a project there").clicked() {
                                crate::modules::mailbox::post("workspace", "home", String::new());
                            }
                            ui.add_space(8.0);
                            if crate::theme::btn_wide(ui, "New project…", 230.0).clicked() {
                                crate::modules::mailbox::post("workspace", "new", String::new());
                            }
                            if crate::theme::btn_wide(ui, "Open a Godot game as a project…", 230.0).clicked() {
                                crate::modules::mailbox::post("workspace", "import", String::new());
                            }
                            if let Some(open_now) = self.proj.clone() {
                                ui.add_space(8.0);
                                if crate::theme::btn_wide(ui, "Back to the open game", 230.0).clicked() {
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
                            if crate::theme::btn(ui, "Open a Godot game as a project…")
                                .on_hover_text("It is added to the Kiln home as a project of its own")
                                .clicked()
                            {
                                crate::modules::mailbox::post("workspace", "import", String::new());
                            }
                        } else {
                            title(ui, "Games in this project", "Open one to work on it.");
                            for game in &games {
                                let picture = self.game_picture_texture(ui.ctx(), game);
                                if game_card(ui, game, picture.as_ref()).clicked() {
                                    open = Some(game.clone());
                                }
                                ui.add_space(8.0);
                            }
                            ui.add_space(12.0);
                            if crate::theme::btn(ui, "Add another game…").clicked() {
                                template = Some(0);
                            }
                        }
                    });
                });
                lines.fill(page, 0.5);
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/gate/tests.rs"]
mod tests;
