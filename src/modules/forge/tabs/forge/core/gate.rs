use super::newgame::TEMPLATES;
use super::*;
use crate::project::histories::{self, Choice};
use crate::ui::dialog::Answer;
use crate::ui::histories::Waiting;
use crate::workspace;
use eframe::egui::RichText;

/// The buttons of the page shown without a project, all one width (SX-38).
const WIDE: f32 = 230.0;

#[derive(Default)]
pub(crate) struct Gate {
    pub(super) seen: Option<Option<PathBuf>>,
    pub picked: bool,
    /// A game to import that waits for the answer about its old git history.
    history: Option<Waiting>,
    /// A Godot game inside the project, picked with its own button.
    stock_picked: Option<PathBuf>,
    pub(super) games: Option<(PathBuf, Instant, Vec<PathBuf>)>,
    stock_games: Option<(PathBuf, Instant, Vec<PathBuf>)>,
    pictures: std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>,
    // Pictures being read on a worker thread: a game folder can hold a big icon, and the page must not wait for it.
    loading: std::collections::HashMap<PathBuf, std::sync::mpsc::Receiver<Option<image::RgbaImage>>>,
}

pub(super) fn game_picture(game: &Path) -> Option<image::RgbaImage> {
    // The icon the game names in game.kgame first, then the usual file names. Godot's stock robot never shows:
    // Kiln's logo stands in for it (the game's own file is left as it is).
    let named = std::fs::read_to_string(game.join(crate::project::godot::GAME_FILE))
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

fn file_label(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned())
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

// The switcher's list has a fixed id, so a screenshot can show it open.
pub(crate) fn switcher_id() -> egui::Id {
    egui::Id::unique("forge_game_switcher")
}

pub(super) enum Pick {
    Game(PathBuf),
    New,
    BringIn,
}

// One game in the switcher: picture, name, and "Open now" or when it was last opened.
fn switcher_row(ui: &mut egui::Ui, game: &Path, picture: Option<&egui::TextureHandle>, here: bool) -> egui::Response {
    const PIC: f32 = 32.0;
    let name = workspace::godot_name(game)
        .unwrap_or_else(|| game.file_name().map_or_else(|| game.display().to_string(), |n| n.to_string_lossy().into_owned()));
    let (rect, resp) =
        crate::theme::kit::hand_drawn(ui, egui::vec2(ui.available_width().max(300.0), PIC + 12.0), egui::Sense::click(), "Switch project");
    let p = ui.painter();
    if here || resp.hovered() {
        p.rect_filled(rect, 6.0, theme::CONTROL);
    }
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(PIC, PIC));
    match picture {
        Some(t) => {
            egui::Image::new(t).corner_radius(5.0).paint_at(ui, pic);
        }
        None => {
            p.rect_filled(pic, 5.0, theme::BAR);
        }
    }
    let x = pic.right() + 10.0;
    p.text(
        egui::pos2(x, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        &name,
        egui::FontId::new(theme::text::BODY, theme::semibold()),
        theme::TEXT,
    );
    let when = std::fs::metadata(opened_mark(game)).and_then(|m| m.modified()).ok();
    let sub = if here {
        "Open now".to_string()
    } else {
        when.map_or_else(|| "Not opened in Kiln yet".to_string(), |t| format!("Opened {}", crate::util::time::ago_since(t)))
    };
    p.text(
        egui::pos2(x, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(theme::text::SMALL),
        theme::TEXT_SECONDARY,
    );
    if here {
        theme::glyph(p, "check", egui::pos2(rect.right() - 18.0, rect.center().y), theme::ACCENT);
    }
    resp.on_hover_text(game.display().to_string())
}

/// Moves a Godot game into the Kiln project's folder and returns where it now is. A game already inside stays put;
/// a name already taken gets a number ("Racer 2"). The move is a rename, or a full copy then delete across drives.
/// Its project.godot becomes game.kgame.
pub(super) fn bring_in(project: &Path, picked: &Path) -> anyhow::Result<PathBuf> {
    let game = workspace::godot_folder(picked)?;
    if game.starts_with(project) {
        crate::project::godot::adopt_godot_game(&game)?;
        return Ok(game);
    }
    anyhow::ensure!(!project.starts_with(&game), "{} holds this project: pick the game's own folder", game.display());
    let base = game.file_name().map_or_else(|| "Game".to_string(), |n| n.to_string_lossy().into_owned());
    let target = project.join(crate::util::text::numbered_name(&base, " ", |name| project.join(name).exists()));
    crate::util::files::move_folder(&game, &target)?;
    crate::project::godot::adopt_godot_game(&target)?;
    Ok(target)
}

fn bring_in_and_settle(project: &Path, picked: &Path, history: Option<Choice>) -> Option<PathBuf> {
    let game = bring_in(project, picked).map_err(|e| notify(Level::Error, format!("{e:#}"))).ok()?;
    if let Some(choice) = history
        && let Err(e) = histories::settle(&game, project, choice)
    {
        notify(Level::Error, format!("{e:#}"));
    }
    Some(game)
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

/// The list kept in `kept`, made again for another folder or when it is a few seconds old: the page asks on every frame.
fn looked_up(kept: &mut Option<(PathBuf, Instant, Vec<PathBuf>)>, folder: &Path, look: impl Fn(&Path) -> Vec<PathBuf>) -> Vec<PathBuf> {
    if let Some((seen, at, list)) = kept
        && seen == folder
        && at.elapsed() < Duration::from_secs(2)
    {
        return list.clone();
    }
    let list = look(folder);
    *kept = Some((folder.to_path_buf(), Instant::now(), list.clone()));
    list
}

fn bring_in_key(project: &Path) -> String {
    crate::ui::files::Asker::of(project).key("bring_in_game")
}

/// Asks for the folder of the Godot game to move into `project`.
pub(super) fn ask_for_a_game(project: &Path) {
    crate::ui::files::pick_folder(&bring_in_key(project), crate::ui::files::Dialog::new);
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
                    ctx.load_texture(
                        game.display().to_string(),
                        egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw()),
                        Default::default(),
                    )
                });
                gate.pictures.insert(game.to_path_buf(), tex.clone());
                tex
            }
        }
    }

    fn gate_games(&mut self, folder: &Path) -> Vec<PathBuf> {
        looked_up(&mut self.xf.x.gate.games, folder, |folder| {
            let mut list = workspace::games_in(folder);
            by_last_use(&mut list);
            list
        })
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

    pub(super) fn gate_page(&mut self, ui: &mut egui::Ui) {
        let project = workspace::current_folder();
        let games = project.as_deref().map(|f| self.gate_games(f)).unwrap_or_default();
        let mut open: Option<PathBuf> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            let page = ui.max_rect();
            crate::wallpaper::draw(ui, page, "engine_start");
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.14).clamp(20.0, 120.0));
                    ui.set_max_width(720.0);
                    let title = |ui: &mut egui::Ui, head: &str, about: &str| {
                        ui.label(RichText::new(head).size(crate::theme::text::TITLE).strong().color(theme::TEXT));
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(about).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap());
                        ui.add_space(18.0);
                    };
                    if project.is_none() {
                        title(
                            ui,
                            "Open a project first",
                            "Pick a project on the Kiln home, make a new one, or bring in a Godot game you have.",
                        );
                        if theme::primary_button_wide(ui, "Go to the Kiln home", "Choose a project there", WIDE).clicked() {
                            crate::modules::mailbox::post("workspace", "home", String::new());
                        }
                        ui.add_space(crate::theme::size::GAP_M);
                        if crate::theme::btn_icon_wide(ui, "plus", "New project…", WIDE).clicked() {
                            crate::modules::mailbox::post("workspace", "new", String::new());
                        }
                        if crate::theme::btn_icon_wide(ui, "open", "Open Godot game", WIDE)
                            .on_hover_text("Open a Godot game folder as a Kiln project")
                            .clicked()
                        {
                            crate::modules::mailbox::post("workspace", "import", String::new());
                        }
                        if let Some(open_now) = self.proj.clone() {
                            ui.add_space(crate::theme::size::GAP_M);
                            if crate::theme::btn_icon_wide(ui, "left", "Back to the open game", WIDE).clicked() {
                                open = Some(open_now);
                            }
                        }
                    } else if let Some(folder) = project.as_deref() {
                        if let Some(game) = games.first() {
                            // A project with games never stops here: it opens the one used last (the switcher on
                            // the game's page changes game).
                            open = Some(game.clone());
                        } else {
                            let stock = looked_up(&mut self.xf.x.gate.stock_games, folder, workspace::stock_games_in);
                            let offered = !stock.is_empty();
                            if !offered {
                                title(
                                    ui,
                                    "This project has no game yet",
                                    "Pick a starting point. The game is made inside the project's folder.",
                                );
                            } else {
                                title(
                                    ui,
                                    "A Godot game is in this project",
                                    "Opening it turns it from a Godot game into a Kiln game, for good.",
                                );
                                // One filled button on the page: the form below has its own once a starting point is chosen.
                                let main = stock.len() == 1 && !self.xf.x.wizard.chosen;
                                for game in stock {
                                    let name = workspace::godot_name(&game).unwrap_or_else(|| file_label(&game));
                                    let label = format!("Open {name}");
                                    let tip = format!("Make it a Kiln game and open it\n{}", game.display());
                                    let pressed = if main {
                                        theme::primary_button_wide(ui, &label, &tip, WIDE)
                                    } else {
                                        theme::btn_icon_wide(ui, "open", &label, WIDE).on_hover_text(tip)
                                    };
                                    if pressed.clicked() {
                                        self.xf.x.gate.stock_picked = Some(game);
                                    }
                                    ui.add_space(crate::theme::size::GAP_M);
                                }
                                ui.add_space(crate::theme::size::GAP_M);
                            }
                            self.xf.x.wizard.open = true;
                            if let Some(made) = self.new_game_form(ui, folder) {
                                open = Some(made);
                            }
                            ui.add_space(16.0);
                            self.bring_in_button(ui, folder, offered);
                        }
                    }
                });
            });
        });
        if let Some(folder) = project.as_deref()
            && let Some(game) = self.take_brought_in(ui.ctx(), folder)
        {
            open = Some(game);
        }
        if open.is_some() {
            self.xf.x.gate.games = None;
            self.xf.x.wizard = Default::default();
        }
        if let Some(path) = open {
            self.open_game(path);
        }
    }

    // Starting points and the name of a new game, in place on the page (no window). The game goes in `folder`
    // (the Kiln project's folder) unless a test set another one.
    pub(super) fn new_game_form(&mut self, ui: &mut egui::Ui, folder: &Path) -> Option<PathBuf> {
        let w = &mut self.xf.x.wizard;
        if w.folder.is_empty() {
            w.folder = folder.to_string_lossy().into_owned();
            if let Some(repo) = folder.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !newgame::clean_name(n).is_empty())
            {
                w.name = repo;
            }
        }
        let width: f32 = ((ui.available_width().min(720.0) - 20.0) / 3.0).max(120.0);
        ui.allocate_ui_with_layout(egui::vec2(width * 3.0 + 20.0, 90.0), egui::Layout::left_to_right(egui::Align::TOP), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for index in 0..TEMPLATES.len() {
                if Self::template_tile(ui, index, w.chosen && w.template == index, width) {
                    w.focus = !w.chosen;
                    w.template = index;
                    w.chosen = true;
                    w.error.clear();
                }
            }
        });
        if !w.chosen {
            return None;
        }
        let mut made = None;
        ui.add_space(10.0);
        egui::Frame::new().fill(theme::DOCK).corner_radius(8.0).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(width * 3.0 + 20.0 - 28.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new("Name").size(theme::text::SMALL).color(theme::TEXT_SECONDARY));
                let name = ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut w.name)
                        .id(egui::Id::unique("new_game_name"))
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(theme::text::HEADING)),
                );
                if std::mem::take(&mut w.focus) {
                    name.request_focus();
                }
                let place = Path::new(&w.folder);
                let shown = place.file_name().map_or_else(|| place.display().to_string(), |n| n.to_string_lossy().into_owned());
                ui.label(
                    RichText::new(format!("Goes in {shown}/{}", newgame::clean_name(&w.name)))
                        .size(theme::text::SMALL)
                        .color(theme::TEXT_MUTED),
                );
                if !w.error.is_empty() {
                    ui.label(RichText::new(&w.error).color(theme::DANGER));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enter = name.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            || name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if theme::primary_button(ui, "", "Create", "Make the game and open it (Enter)").clicked() || enter {
                            let template = &TEMPLATES[w.template.min(TEMPLATES.len() - 1)];
                            match newgame::create(Path::new(&w.folder), &w.name, template, w.git) {
                                Ok(path) => made = Some(path),
                                Err(error) => w.error = format!("{error:#}"),
                            }
                        }
                    });
                });
            });
        });
        if theme::esc(ui.ctx()) {
            *w = Default::default();
        }
        made
    }

    pub(super) fn bring_in_button(&mut self, ui: &mut egui::Ui, project: &Path, another: bool) {
        let label = if another { "Import another Godot game" } else { "Import from Godot" };
        if theme::btn(ui, label).on_hover_text("Moves a Godot game into this project").clicked() {
            ask_for_a_game(project);
        }
        let name = file_label(project);
        ui.label(RichText::new(format!("The game's folder will be moved to {name}")).size(theme::text::SMALL).color(theme::TEXT_MUTED))
            .on_hover_text(project.display().to_string());
    }

    // A folder picked with "Import from Godot": moved into the project, then opened.
    pub(super) fn take_brought_in(&mut self, ctx: &egui::Context, project: &Path) -> Option<PathBuf> {
        let stock = self.xf.x.gate.stock_picked.take();
        let history = &mut self.xf.x.gate.history;
        if let Some(picked) = stock.or_else(|| crate::ui::files::take_many(&bring_in_key(project)).and_then(|mut picked| picked.pop())) {
            *history = Waiting::about(&picked, Some(project));
            if history.is_none() {
                return bring_in_and_settle(project, &picked, None);
            }
        }
        let asking = history.as_mut()?;
        // One that is in the project already is only opened.
        let main = if asking.picked.starts_with(project) { "Open" } else { "Import" };
        let answer = asking.show(ctx, main);
        if answer.waiting() {
            return None;
        }
        let asked = history.take().filter(|_| answer == Answer::Main)?;
        bring_in_and_settle(project, &asked.picked, Some(asked.choice))
    }

    /// The game's name as a button: a list of the project's games to switch to, and the ways to add one.
    pub(super) fn game_switcher(&mut self, ui: &mut egui::Ui, name: &str) -> Option<Pick> {
        let button =
            crate::theme::kit::Button::new(RichText::new(format!("{name}  ▾")).size(theme::text::HEADING).strong().color(theme::TEXT))
                .frame_when_inactive(false);
        let r = ui.add(button).on_hover_text("Switch game, or add one to this project");
        let folder = workspace::current_folder()?;
        let games = self.gate_games(&folder);
        let mut pick = None;
        crate::ui::menu::of(&r).stays_open().id(switcher_id()).show(|ui| {
            ui.set_min_width(300.0);
            for game in &games {
                let here = self.proj.as_deref() == Some(game.as_path());
                let picture = self.game_picture_texture(ui.ctx(), game);
                if switcher_row(ui, game, picture.as_ref(), here).clicked() {
                    if !here {
                        pick = Some(Pick::Game(game.clone()));
                    }
                    ui.close();
                }
            }
            ui.separator();
            if crate::ui::menu::item(ui, "plus", "New game…").clicked() {
                pick = Some(Pick::New);
                ui.close();
            }
            if crate::ui::menu::item(ui, "import", "Import from Godot").on_hover_text("Moves a Godot game into this project").clicked() {
                pick = Some(Pick::BringIn);
                ui.close();
            }
        });
        pick
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/gate/tests.rs"]
mod tests;
