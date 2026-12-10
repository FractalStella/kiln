use super::forge::Station;
use super::kind_glyphs;
use super::newgame::{self, TEMPLATES};
use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Stroke, StrokeKind, vec2};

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
        super::newgame::keep_kiln_folder_private(&path);
        super::gate::mark_opened(&path);
        if super::newgame::keep_generated_out_of_git(&path) {
            notify(Level::Info, "Kiln's own files (packages, samples, builds) are now ignored by git, so they are not pushed");
        }
        for (what, where_) in super::newgame::missing_packages(&path) {
            notify(
                Level::Warn,
                format!(
                    "This project uses {what}, which is not installed on this computer (Kiln keeps it out of git). Install it in {where_}"
                ),
            );
        }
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

    pub(super) fn template_tile(ui: &mut egui::Ui, index: usize, selected: bool, width: f32) -> bool {
        let template: &newgame::Template = &TEMPLATES[index];
        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(width, 88.0), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, template.title));
        let painter: egui::Painter = ui.painter().clone();
        painter.rect_filled(rect, 10.0, if response.hovered() { theme::SURFACE_RAISED } else { theme::SURFACE });
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    theme::ACCENT
                } else if response.hovered() {
                    theme::ACCENT_FILL
                } else {
                    theme::SURFACE_RAISED
                },
            ),
            StrokeKind::Inside,
        );
        kind_glyphs::paint(&painter, rect.left_top() + vec2(28.0, 28.0), template.glyph, theme::ACCENT);
        painter.text(
            rect.left_top() + vec2(16.0, 54.0),
            Align2::LEFT_CENTER,
            template.title,
            FontId::proportional(crate::theme::text::HEADING),
            theme::TEXT,
        );
        painter.text(
            rect.left_top() + vec2(16.0, 73.0),
            Align2::LEFT_CENTER,
            template.short,
            FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
        );
        response.clicked()
    }

    pub(super) fn wizard_window(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.xf.x.wizard.open {
            return None;
        }
        if let Some(mut picked) = crate::ui::files::take_many("newgame_folder") {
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
                    if crate::theme::btn(ui, "Browse...").clicked() {
                        want_folder = true;
                    }
                });
                ui.add_space(6.0);
                if self.xf.x.wizard.chosen {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(TEMPLATES[self.xf.x.wizard.template.min(TEMPLATES.len() - 1)].title).strong().color(theme::TEXT),
                        );
                        if ui
                            .add(
                                egui::Label::new(RichText::new("Pick a different one").color(theme::ACCENT).underline())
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
                    .fill(theme::BACKGROUND)
                    .stroke(Stroke::new(1.0, theme::SURFACE_RAISED))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(template.blurb).color(theme::TEXT_SECONDARY));
                        for line in template.gets {
                            ui.label(RichText::new(format!("+  {line}")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                        }
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Creates {}",
                        Path::new(&self.xf.x.wizard.folder).join(newgame::clean_name(&self.xf.x.wizard.name)).display()
                    ))
                    .size(crate::theme::text::BODY)
                    .color(theme::TEXT_MUTED),
                );
                if !self.xf.x.wizard.error.is_empty() {
                    ui.label(RichText::new(&self.xf.x.wizard.error).color(crate::theme::DANGER));
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, "", "Create and open", "Create the folder and open it (Enter)").clicked() || enter {
                        match newgame::create(Path::new(&self.xf.x.wizard.folder), &self.xf.x.wizard.name, template, self.xf.x.wizard.git) {
                            Ok(path) => created = Some(path),
                            Err(error) => self.xf.x.wizard.error = format!("{error:#}"),
                        }
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        self.xf.x.wizard.open = false;
                    }
                });
            });
        if want_folder {
            crate::ui::files::pick_folder("newgame_folder", || crate::ui::files::Dialog::new().outside_projects());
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
                let list: Vec<crate::modules::git::tabs::projects::core::Project> = paths
                    .into_iter()
                    .map(|path| {
                        let mut project = crate::modules::git::tabs::projects::core::Project {
                            path,
                            kind: crate::modules::git::tabs::projects::core::Kind::Godot,
                            detail: String::new(),
                            branch: String::new(),
                            dirty: 0,
                            ahead: 0,
                            behind: 0,
                            remote: String::new(),
                            is_git: false,
                        };
                        crate::modules::git::tabs::projects::core::fill_git(&mut project);
                        project
                    })
                    .collect();
                let _ = tx.send(list);
                c.request_repaint();
            });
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

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/start/tests.rs"]
mod tests;
