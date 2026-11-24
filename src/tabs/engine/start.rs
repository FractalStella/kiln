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
            self.emb.clear();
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
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, template.title));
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
        let enter: bool = theme::enter_ctx(ctx);
        if theme::esc_pressed(ctx) { open = false; }
        egui::Window::new("New project").open(&mut open).collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).default_width(520.0).show(ctx, |ui| {
            let template: &newgame::Template = &TEMPLATES[index];
            ui.label(RichText::new(template.title).size(18.0).strong().color(theme::BONE));
            ui.label(RichText::new(template.blurb).color(theme::BONE2));
            ui.add_space(4.0);
            for line in template.gets {
                ui.label(RichText::new(format!("•  {line}")).size(12.0).color(theme::BONE3));
            }
            ui.add_space(8.0);
            theme::row(ui, |ui| {
                ui.add_sized([70.0, theme::ROW_H], egui::Label::new("Name"));
                let name_box = ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.name).desired_width(f32::INFINITY));
                theme::autofocus(&name_box);
            });
            theme::row(ui, |ui| {
                ui.add_sized([70.0, theme::ROW_H], egui::Label::new("Folder"));
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.wizard.folder).desired_width(ui.available_width() - 90.0));
                if ui.button("Choose...").clicked() {
                    want_folder = true;
                }
            });
            ui.label(RichText::new(format!("Location: {}", Path::new(&self.xf.x.wizard.folder).join(newgame::clean_name(&self.xf.x.wizard.name)).display())).size(11.5).color(theme::BONE3));
            ui.checkbox(&mut self.xf.x.wizard.git, "Keep a history of changes (git)");
            if !self.xf.x.wizard.error.is_empty() {
                ui.label(RichText::new(&self.xf.x.wizard.error).color(Color32::from_rgb(230, 110, 90)));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "", "Create the project", "Create the folder and open it (Enter)").clicked() || enter {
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
        if let Some(rx) = &self.xf.x.git_rx { if let Ok(list) = rx.try_recv() { for project in list { self.xf.x.git.insert(project.path.clone(), project); } self.xf.x.git_rx = None; } else { ctx.request_repaint_after(Duration::from_millis(300)); } }
        if self.xf.x.git_rx.is_none() && self.xf.x.git_at.elapsed() > Duration::from_secs(30) {
            self.xf.x.git_at = Instant::now(); let paths: Vec<PathBuf> = self.projects.clone(); let (tx, rx) = mpsc::channel(); self.xf.x.git_rx = Some(rx); let c = ctx.clone();
            std::thread::spawn(move || { let list: Vec<crate::tabs::projects::core::Project> = paths.into_iter().map(|path| { let mut project = crate::tabs::projects::core::Project { path, kind: crate::tabs::projects::core::Kind::Godot, detail: String::new(), branch: String::new(), dirty: 0, ahead: 0, behind: 0, remote: String::new(), is_git: false }; crate::tabs::projects::core::fill_git(&mut project); project }).collect(); let _ = tx.send(list); c.request_repaint(); });
        }
        let mut git_job: Option<(PathBuf, bool)> = None;
        let mut games: Vec<(PathBuf, u64)> = self.projects.iter().map(|path| (path.clone(), Self::modified_secs(path))).collect();
        games.sort_by(|a, b| b.1.cmp(&a.1));
        let mut chosen_template: Option<usize> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(28))).show_inside(ui, |ui| {
            theme::heat_lines(ui, ui.max_rect(), 0.5);
            { let full = ui.max_rect(); if full.width() > 1000.0 { crate::mascot::scene(ui, egui::Rect::from_min_max(egui::pos2(full.right() - full.width() * 0.34, full.top() + full.height() * 0.22), full.right_bottom()), "start_page", "", None); } }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.label(RichText::new("Kiln Engine").size(32.0).strong().color(theme::BONE));
                ui.label(RichText::new(if crate::mascot::config().talk { crate::mascot::say("start", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400)) } else { "A game engine for 2D and 3D.".to_string() }).size(14.0).color(theme::BONE2));
                ui.add_space(22.0);
                ui.add_space(22.0);
                ui.columns(2, |columns| {
                    columns[0].label(RichText::new("New project").size(16.0).strong().color(theme::BONE));
                    columns[0].add_space(6.0);
                    for index in 0..TEMPLATES.len() {
                        if Self::template_card(&mut columns[0], index) {
                            chosen_template = Some(index);
                        }
                        columns[0].add_space(6.0);
                    }
                    columns[1].horizontal(|ui| {
                        ui.label(RichText::new("Projects").size(16.0).strong().color(theme::BONE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::quiet_button(ui, "Refresh", "Look for projects again").clicked() {
                                want_refresh = true;
                            }
                            if theme::quiet_button(ui, "Open a folder...", "Open a project that lives somewhere else").clicked() {
                                want_pick = true;
                            }
                        });
                    });
                    columns[1].add_space(6.0);
                    if games.is_empty() {
                        columns[1].label(RichText::new("No projects. Create one on the left.").color(theme::BONE3));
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
                        let mut over_button: bool = false;
                        if let Some(git) = self.xf.x.git.get(path) {
                            let tone: Color32 = if !git.is_git { theme::BONE3 } else if git.dirty > 0 { Color32::from_rgb(232, 180, 80) } else if git.ahead > 0 { theme::EMBER_HI } else { theme::BONE2 };
                            let line: String = if git.is_git { format!("{} · {}", git.branch, git.status()) } else { "not a git repo".to_string() };
                            painter.text(rect.right_center() + vec2(-14.0, 10.0), Align2::RIGHT_CENTER, &line, FontId::proportional(10.5), tone);
                            if git.is_git && !git.remote.is_empty() {
                                let push_rect: Rect = Rect::from_min_size(rect.right_top() + vec2(-62.0, 6.0), vec2(48.0, 20.0)); let pull_rect: Rect = Rect::from_min_size(push_rect.left_top() - vec2(54.0, 0.0), vec2(48.0, 20.0));
                                for (r, label, is_push) in [(pull_rect, "Pull", false), (push_rect, "Push", true)] {
                                    let resp = columns[1].interact(r, egui::Id::new(("proj_git", path, label)), egui::Sense::click()); over_button |= resp.hovered();
                                    painter.rect_filled(r, 6.0, if resp.hovered() { theme::INK3 } else { theme::INK1 }); painter.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.5), theme::BONE);
                                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{label} {name}")));
                                    if resp.clicked() { git_job = Some((path.clone(), is_push)); }
                                }
                            }
                        }
                        if response.clicked() && !over_button && git_job.is_none() {
                            open_path = Some(path.clone());
                        }
                        columns[1].add_space(6.0);
                    }
                });
            });
        });
        if let Some((path, push)) = git_job {
            let token: String = crate::tabs::projects::net::load().token; let c = ctx.clone(); let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            notify(Level::Info, format!("{} {name}…", if push { "Pushing" } else { "Pulling" })); self.xf.x.git_at = Instant::now() - Duration::from_secs(600);
            std::thread::spawn(move || { let r = if push { crate::tabs::projects::net::push(&path, &token) } else { crate::tabs::projects::net::pull(&path, &token) }; match r { Ok(m) => notify(Level::Success, format!("{name}: {m}")), Err(e) => notify(Level::Error, format!("{name}: {e}")) } c.request_repaint(); });
        }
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
