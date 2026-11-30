use super::forge::{self, Station};
use super::kind_glyphs;
use super::kinds::Glyph;
use super::newgame::{self, TEMPLATES};
use super::*;
use eframe::egui::{Align2, Color32, FontId, Rect, RichText, Stroke, StrokeKind, vec2};

pub struct Wizard {
    pub open: bool,
    pub chosen: bool,
    pub template: usize,
    pub name: String,
    pub folder: String,
    pub git: bool,
    pub error: String,
}

impl Default for Wizard {
    fn default() -> Self {
        let home: PathBuf =
            std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        Wizard {
            open: false,
            chosen: false,
            template: 0,
            name: "My game".into(),
            folder: home.join("Projects").to_string_lossy().into_owned(),
            git: true,
            error: String::new(),
        }
    }
}

impl Engine {
    pub(super) fn open_game(&mut self, path: PathBuf) {
        self.xf.x.gate.picked = true;
        if !self.projects.contains(&path) {
            self.projects.insert(0, path.clone());
        }
        super::newgame::ensure_default_icon(&path);
        if self.proj.as_ref() != Some(&path) {
            if self.host.is_some() {
                self.stop();
            }
            self.crash = Crash::default();
            self.flush_embedded();
            self.emb.clear();
            self.proj = Some(path);
            self.scene = None;
            self.xf.heat = Default::default();
        }
        self.purge_old_trash();
        self.xf.x.start_open = false;
        self.xf.station = Station::Forge;
    }

    fn modified_secs(path: &Path) -> u64 {
        std::fs::metadata(path.join("project.godot")).and_then(|meta| meta.modified()).map(forge::secs).unwrap_or(0)
    }

    pub(super) fn template_tile(ui: &mut egui::Ui, index: usize, selected: bool, width: f32) -> bool {
        let template: &newgame::Template = &TEMPLATES[index];
        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(width, 88.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, template.title));
        let painter: egui::Painter = ui.painter().clone();
        painter.rect_filled(rect, 10.0, if response.hovered() { theme::INK3 } else { theme::INK2 });
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    theme::EMBER
                } else if response.hovered() {
                    theme::EMBER_DIM
                } else {
                    theme::INK3
                },
            ),
            StrokeKind::Inside,
        );
        kind_glyphs::paint(&painter, rect.left_top() + vec2(28.0, 28.0), template.glyph, theme::EMBER_HI);
        painter.text(rect.left_top() + vec2(16.0, 54.0), Align2::LEFT_CENTER, template.title, FontId::proportional(15.0), theme::BONE);
        painter.text(rect.left_top() + vec2(16.0, 73.0), Align2::LEFT_CENTER, template.short, FontId::proportional(11.0), theme::BONE3);
        response.clicked()
    }

    fn hidden_file() -> Option<PathBuf> {
        crate::tabs::projects::net::dir().map(|dir| dir.join("hidden_games.txt"))
    }

    fn hidden_games(&mut self) -> &mut Vec<PathBuf> {
        if self.xf.x.start_hidden.is_none() {
            let list: Vec<PathBuf> = Self::hidden_file()
                .and_then(|file| std::fs::read_to_string(file).ok())
                .map(|text| text.lines().filter(|line| !line.trim().is_empty()).map(PathBuf::from).collect())
                .unwrap_or_default();
            self.xf.x.start_hidden = Some(list);
        }
        self.xf.x.start_hidden.as_mut().unwrap()
    }

    fn save_hidden(&self) {
        let (Some(file), Some(list)) = (Self::hidden_file(), self.xf.x.start_hidden.as_ref()) else { return };
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(file, list.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"));
    }

    fn kind_of(&mut self, path: &Path) -> &'static str {
        if let Some(kind) = self.xf.x.start_kinds.get(path) {
            return kind;
        }
        let kind: &'static str = project_kind(path);
        self.xf.x.start_kinds.insert(path.to_path_buf(), kind);
        kind
    }

    pub(super) fn wizard_window(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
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
        let enter: bool = theme::enter_ctx(ctx);
        if theme::esc_pressed(ctx) {
            open = false;
        }
        egui::Window::new("New project")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(560.0)
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                theme::row(ui, |ui| {
                    ui.add_sized([80.0, theme::ROW_H], egui::Label::new("Name"));
                    let name_box = ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.name).desired_width(f32::INFINITY));
                    theme::autofocus(&name_box);
                });
                theme::row(ui, |ui| {
                    ui.add_sized([80.0, theme::ROW_H], egui::Label::new("Location"));
                    ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.folder).desired_width(ui.available_width() - 100.0));
                    if ui.button("Browse...").clicked() {
                        want_folder = true;
                    }
                });
                ui.add_space(6.0);
                if self.xf.x.wizard.chosen {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(TEMPLATES[self.xf.x.wizard.template.min(TEMPLATES.len() - 1)].title).strong().color(theme::BONE),
                        );
                        if ui
                            .add(
                                egui::Label::new(RichText::new("Pick a different one").color(theme::EMBER_HI).underline())
                                    .sense(egui::Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.xf.x.wizard.chosen = false;
                        }
                    });
                } else {
                    let width: f32 = (ui.available_width() - 20.0) / 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for index in 0..TEMPLATES.len() {
                            if Self::template_tile(ui, index, self.xf.x.wizard.template == index, width) {
                                self.xf.x.wizard.template = index;
                            }
                        }
                    });
                }
                let index: usize = self.xf.x.wizard.template.min(TEMPLATES.len() - 1);
                let template: &newgame::Template = &TEMPLATES[index];
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(theme::INK0)
                    .stroke(Stroke::new(1.0, theme::INK3))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(template.blurb).color(theme::BONE2));
                        for line in template.gets {
                            ui.label(RichText::new(format!("+  {line}")).size(12.0).color(theme::BONE3));
                        }
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Creates {}",
                        Path::new(&self.xf.x.wizard.folder).join(newgame::clean_name(&self.xf.x.wizard.name)).display()
                    ))
                    .size(11.5)
                    .color(theme::BONE3),
                );
                if !self.xf.x.wizard.error.is_empty() {
                    ui.label(RichText::new(&self.xf.x.wizard.error).color(crate::theme::DANGER));
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "", "Create and open", "Create the folder and open it (Enter)").clicked() || enter {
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
            fd::pick_folder("newgame_folder", || crate::tabs::fd::Dialog::new().outside_projects());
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

    fn first_run(&mut self, ui: &mut egui::Ui, chosen_template: &mut Option<usize>, want_pick: &mut bool) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(30.0));
            ui.label(RichText::new("Make your first game").size(28.0).strong().color(theme::BONE));
            ui.add_space(6.0);
            ui.add_space(22.0);
            let total: f32 = ui.available_width().min(720.0);
            let width: f32 = (total - 20.0) / 3.0;
            ui.allocate_ui_with_layout(vec2(total, 90.0), egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for index in 0..TEMPLATES.len() {
                    if Self::template_tile(ui, index, false, width) {
                        *chosen_template = Some(index);
                    }
                }
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - 250.0) * 0.5).max(0.0));
                ui.label(RichText::new("Already have a project?").color(theme::BONE3));
                if ui
                    .add(egui::Label::new(RichText::new("Open a folder").color(theme::EMBER_HI).underline()).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    *want_pick = true;
                }
            });
        });
    }

    pub(super) fn refresh_git(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.xf.x.git_rx {
            if let Ok(list) = rx.try_recv() {
                for project in list {
                    self.xf.x.git.insert(project.path.clone(), project);
                }
                self.xf.x.git_rx = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
        if self.xf.x.git_rx.is_none() && self.xf.x.git_at.elapsed() > Duration::from_secs(30) {
            self.xf.x.git_at = Instant::now();
            let paths: Vec<PathBuf> = self.projects.clone();
            let (tx, rx) = mpsc::channel();
            self.xf.x.git_rx = Some(rx);
            let c = ctx.clone();
            std::thread::spawn(move || {
                let list: Vec<crate::tabs::projects::core::Project> = paths
                    .into_iter()
                    .map(|path| {
                        let mut project = crate::tabs::projects::core::Project {
                            path,
                            kind: crate::tabs::projects::core::Kind::Godot,
                            detail: String::new(),
                            branch: String::new(),
                            dirty: 0,
                            ahead: 0,
                            behind: 0,
                            remote: String::new(),
                            is_git: false,
                        };
                        crate::tabs::projects::core::fill_git(&mut project);
                        project
                    })
                    .collect();
                let _ = tx.send(list);
                c.request_repaint();
            });
        }
    }

    pub(super) fn start_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut open_path: Option<PathBuf> = None;
        let mut want_pick: bool = false;
        let mut want_refresh: bool = false;
        let mut play_after: bool = false;
        let mut remove_path: Option<PathBuf> = None;
        let mut reveal_path: Option<PathBuf> = None;
        let current: Option<PathBuf> = self.proj.clone();
        let now: u64 = forge::secs(std::time::SystemTime::now());
        self.refresh_git(ctx);
        let mut git_job: Option<(PathBuf, bool)> = None;
        let hidden: Vec<PathBuf> = self.hidden_games().clone();
        let query: String = self.xf.x.start_q.trim().to_lowercase();
        let mut games: Vec<(PathBuf, u64)> = self
            .projects
            .iter()
            .filter(|path| !hidden.contains(path))
            .filter(|path| query.is_empty() || path.to_string_lossy().to_lowercase().contains(&query))
            .map(|path| (path.clone(), Self::modified_secs(path)))
            .collect();
        games.sort_by(|a, b| b.1.cmp(&a.1));
        let any_projects: bool = self.projects.iter().any(|path| !hidden.contains(path));
        if self.xf.x.start_sel.as_ref().is_none_or(|sel| !games.iter().any(|g| &g.0 == sel)) {
            self.xf.x.start_sel = games.first().map(|g| g.0.clone());
        }
        let dialog_open: bool = self.xf.x.wizard.open;
        let mut want_new: bool = false;
        let mut chosen_template: Option<usize> = None;
        if !dialog_open {
            if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::N)) {
                want_new = true;
            }
            let typing: bool = ctx.egui_wants_keyboard_input();
            let step: i32 =
                ctx.input(|input| (input.key_pressed(egui::Key::ArrowDown) as i32) - (input.key_pressed(egui::Key::ArrowUp) as i32));
            if step != 0 && !typing {
                let at: usize = self.xf.x.start_sel.as_ref().and_then(|sel| games.iter().position(|g| &g.0 == sel)).unwrap_or(0);
                let next: usize = (at as i32 + step).clamp(0, games.len().saturating_sub(1) as i32) as usize;
                self.xf.x.start_sel = games.get(next).map(|g| g.0.clone());
            }
            if !typing && ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
                open_path = self.xf.x.start_sel.clone();
            }
        }
        egui::Panel::top("start_bar").frame(egui::Frame::NONE.fill(theme::INK2).inner_margin(egui::Margin::symmetric(16, 10))).show_inside(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    if any_projects {
                        ui.add(egui::TextEdit::singleline(&mut self.xf.x.start_q).hint_text("Search projects").desired_width(240.0));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary_button(ui, "", "+ New project", "Make a new project (Ctrl+N)").clicked() {
                            want_new = true;
                        }
                        if ui.button("Scan for projects").on_hover_text("Look for projects again").clicked() {
                            want_refresh = true;
                        }
                        if ui.button("Open folder...").on_hover_text("Open a project that lives somewhere else").clicked() {
                            want_pick = true;
                        }
                    });
                });
            },
        );
        if any_projects {
            egui::Panel::right("start_side")
                .default_size(260.0)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16)))
                .show_inside(ui, |ui| {
                    let Some(path) = self.xf.x.start_sel.clone() else { return };
                    let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let (thumb, _): (Rect, egui::Response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ui.available_width() * 0.5625), egui::Sense::hover());
                    ui.painter().rect_filled(thumb, 8.0, theme::INK2);
                    ui.painter().rect_stroke(thumb, 8.0, Stroke::new(1.0, theme::INK3), StrokeKind::Inside);
                    kind_glyphs::paint(ui.painter(), thumb.center(), Glyph::Scene, theme::EMBER_DIM);
                    ui.add_space(8.0);
                    ui.label(RichText::new(&name).size(17.0).strong().color(theme::BONE));
                    ui.label(RichText::new(path.to_string_lossy()).size(10.5).color(theme::BONE3));
                    if let Some(git) = self.xf.x.git.get(&path) {
                        let line: String =
                            if git.is_git { format!("{} · {}", git.branch, git.status()) } else { "no history yet".to_string() };
                        ui.label(RichText::new(line).size(11.5).color(theme::BONE2));
                    }
                    ui.add_space(10.0);
                    let wide: egui::Vec2 = vec2(ui.available_width(), 34.0);
                    if ui
                        .add_sized(wide, egui::Button::new(RichText::new("Open project").color(Color32::WHITE)).fill(theme::EMBER))
                        .on_hover_text("Open this project (Enter)")
                        .clicked()
                    {
                        open_path = Some(path.clone());
                    }
                    if ui
                        .add_sized(wide, egui::Button::new("Play the main scene"))
                        .on_hover_text("Open the project and press Play")
                        .clicked()
                    {
                        open_path = Some(path.clone());
                        play_after = true;
                    }
                    if ui
                        .add_sized(wide, egui::Button::new("Open in a new tab"))
                        .on_hover_text("Keep the current project open and open this one beside it")
                        .clicked()
                    {
                        crate::tabs::request_new_tab("engine", &path);
                    }
                    if ui.add_sized(wide, egui::Button::new("Show in file manager")).clicked() {
                        reveal_path = Some(path.clone());
                    }
                    if let Some(git) = self.xf.x.git.get(&path) {
                        if git.is_git && !git.remote.is_empty() {
                            ui.horizontal(|ui| {
                                let half: egui::Vec2 = vec2((ui.available_width() - 6.0) * 0.5, 30.0);
                                if ui.add_sized(half, egui::Button::new("Pull")).clicked() {
                                    git_job = Some((path.clone(), false));
                                }
                                if ui.add_sized(half, egui::Button::new("Push")).clicked() {
                                    git_job = Some((path.clone(), true));
                                }
                            });
                        }
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_sized(wide, egui::Button::new(RichText::new("Remove from the list").color(crate::theme::DANGER)))
                        .on_hover_text("Only hides it here. The folder is not touched")
                        .clicked()
                    {
                        remove_path = Some(path.clone());
                    }
                });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1)).show_inside(ui, |ui| {
            theme::heat_lines(ui, ui.max_rect(), 0.5);
            crate::wallpaper::draw(ui, ui.max_rect(), "engine_start");
            if !any_projects {
                self.first_run(ui, &mut chosen_template, &mut want_pick);
                return;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(8.0);
                let (header, _): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::hover());
                let text_w: f32 = (header.width() - 330.0).max(80.0);
                for (label, offset) in [("PROJECT", 0.0), ("TYPE", text_w), ("CHANGED", text_w + 60.0), ("HISTORY", text_w + 160.0)] {
                    ui.painter().text(
                        header.left_center() + vec2(16.0 + offset, 0.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(10.5),
                        theme::BONE3,
                    );
                }
                if games.is_empty() {
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        crate::forge_ui::empty(ui, "select", "No project matches the search", "");
                    });
                }
                for (path, modified) in &games {
                    let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let parent: String = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    let width: f32 = ui.available_width();
                    let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(width, 58.0), egui::Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone()));
                    let selected: bool = self.xf.x.start_sel.as_ref() == Some(path);
                    let is_current: bool = current.as_ref() == Some(path);
                    let painter: egui::Painter = ui.painter().clone();
                    if selected || response.hovered() {
                        painter.rect_filled(rect, 0.0, theme::INK2);
                    }
                    if selected {
                        painter.rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, rect.height())), 0.0, theme::EMBER);
                    }
                    let text_w: f32 = (width - 330.0).max(80.0);
                    painter.text(
                        rect.left_center() + vec2(16.0, -9.0),
                        Align2::LEFT_CENTER,
                        &name,
                        FontId::proportional(14.5),
                        theme::BONE,
                    );
                    painter.text(
                        rect.left_center() + vec2(16.0, 11.0),
                        Align2::LEFT_CENTER,
                        theme::elide(&painter, &parent, &FontId::monospace(10.5), text_w - 8.0, true),
                        FontId::monospace(10.5),
                        theme::BONE3,
                    );
                    let kind: &'static str = self.kind_of(path);
                    painter.text(
                        rect.left_center() + vec2(16.0 + text_w, 0.0),
                        Align2::LEFT_CENTER,
                        if kind.is_empty() { "-" } else { kind },
                        FontId::monospace(12.0),
                        theme::BONE2,
                    );
                    let ago: String = if is_current {
                        "open now".to_string()
                    } else if *modified == 0 {
                        String::new()
                    } else {
                        forge::ago(now, *modified)
                    };
                    painter.text(
                        rect.left_center() + vec2(16.0 + text_w + 60.0, 0.0),
                        Align2::LEFT_CENTER,
                        ago,
                        FontId::proportional(12.5),
                        if is_current { theme::EMBER_HI } else { theme::BONE2 },
                    );
                    if let Some(git) = self.xf.x.git.get(path) {
                        let tone: Color32 = if !git.is_git {
                            theme::BONE3
                        } else if git.dirty > 0 {
                            Color32::from_rgb(232, 180, 80)
                        } else if git.ahead > 0 {
                            theme::EMBER_HI
                        } else {
                            theme::BONE2
                        };
                        let line: String =
                            if git.is_git { format!("{} · {}", git.branch, git.status()) } else { "no history".to_string() };
                        painter.text(
                            rect.left_center() + vec2(16.0 + text_w + 160.0, 0.0),
                            Align2::LEFT_CENTER,
                            line,
                            FontId::monospace(11.0),
                            tone,
                        );
                    }
                    if response.clicked() {
                        self.xf.x.start_sel = Some(path.clone());
                    }
                    if response.double_clicked() {
                        open_path = Some(path.clone());
                    }
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(format!(
                            "{} project{}   Double-click or press Enter to open one",
                            games.len(),
                            if games.len() == 1 { "" } else { "s" }
                        ))
                        .size(11.5)
                        .color(theme::BONE3),
                    );
                });
            });
        });
        if let Some((path, push)) = git_job {
            let token: String = crate::tabs::projects::net::load().token;
            let c = ctx.clone();
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            notify(Level::Info, format!("{} {name}…", if push { "Pushing" } else { "Pulling" }));
            self.xf.x.git_at = Instant::now() - Duration::from_secs(600);
            std::thread::spawn(move || {
                let r =
                    if push { crate::tabs::projects::net::push(&path, &token) } else { crate::tabs::projects::net::pull(&path, &token) };
                match r {
                    Ok(m) => notify(Level::Success, format!("{name}: {m}")),
                    Err(e) => notify(Level::Error, format!("{name}: {e}")),
                }
                c.request_repaint();
            });
        }
        if let Some(path) = reveal_path {
            reveal(&path);
        }
        if let Some(path) = remove_path {
            self.hidden_games().push(path);
            self.save_hidden();
            self.xf.x.start_sel = None;
        }
        let from_card = chosen_template.is_some() && !want_new;
        if want_new {
            chosen_template = Some(self.xf.x.wizard.template.min(TEMPLATES.len() - 1));
        }
        if let Some(index) = chosen_template {
            self.xf.x.wizard.chosen = from_card;
            if let Some(folder) = crate::workspace::current_folder() {
                self.xf.x.wizard.folder = folder.to_string_lossy().into_owned();
            }
            self.xf.x.wizard.template = index;
            self.xf.x.wizard.open = true;
            self.xf.x.wizard.error.clear();
        }
        if let Some(path) = self.wizard_window(ctx) {
            notify(Level::Success, format!("Made {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            open_path = Some(path);
        }
        if want_pick {
            fd::pick_folder("engine_pick", || crate::tabs::fd::Dialog::new().outside_projects());
        }
        if want_refresh {
            let mut found: Vec<PathBuf> = crate::tabs::projects::godot_projects();
            for known in &self.projects {
                if !found.contains(known) {
                    found.push(known.clone());
                }
            }
            self.projects = found;
            self.xf.x.start_kinds.clear();
        }
        if let Some(path) = open_path {
            if self.hidden_games().contains(&path) {
                self.hidden_games().retain(|hidden| hidden != &path);
                self.save_hidden();
            }
            self.xf.x.autoplay = play_after;
            self.open_game(path);
        }
    }
}

pub(super) fn project_kind(path: &Path) -> &'static str {
    let Ok(config) = std::fs::read_to_string(path.join("project.godot")) else { return "" };
    let Some(main) = config.lines().find_map(|line| line.trim().strip_prefix("run/main_scene=")) else { return "" };
    let relative: String = main.trim().trim_matches('"').trim_start_matches("res://").to_string();
    let Ok(scene) = std::fs::read_to_string(path.join(relative)) else { return "" };
    for line in scene.lines() {
        if line.starts_with("[node ") && !line.contains("parent=") {
            let class: &str = line.split("type=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or("");
            return if class.ends_with("3D") {
                "3D"
            } else if class.ends_with("2D") || class == "Control" || class.ends_with("Container") {
                "2D"
            } else {
                ""
            };
        }
    }
    ""
}

fn reveal(path: &Path) {
    let program: &str = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = crate::engine_command::engine_command(program).arg(path).spawn();
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/start/tests.rs"]
mod tests;
