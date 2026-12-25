use super::forge::Station;
use super::kind_glyphs;
use super::newgame::{self, TEMPLATES};
use super::*;
use eframe::egui::{Align2, FontId, Rect, Stroke, StrokeKind, vec2};

pub struct Wizard {
    pub open: bool,
    pub chosen: bool,
    // Put the cursor in the name box on the next frame (a starting point was just picked).
    pub focus: bool,
    pub template: usize,
    pub name: String,
    pub folder: String,
    pub git: bool,
    pub error: String,
}

impl Default for Wizard {
    fn default() -> Self {
        // folder stays empty until the form fills it with the Kiln project's folder.
        Wizard {
            open: false,
            chosen: false,
            focus: false,
            template: 0,
            name: "My game".into(),
            folder: String::new(),
            git: false,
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
            notify(
                Level::Info,
                ".gitignore was updated: git skips what Kiln makes or installs (packages, samples, builds) and keeps your own plugins and add-ons",
            );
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
        painter.rect_filled(rect, 10.0, if response.hovered() { theme::CONTROL } else { theme::DOCK });
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    theme::SELECTED_EDGE
                } else if response.hovered() {
                    theme::CONTROL_HOVER
                } else {
                    theme::CONTROL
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
}

pub(super) fn project_kind(path: &Path) -> &'static str {
    let Ok(config) = std::fs::read_to_string(path.join(crate::project::godot::GAME_FILE)) else { return "" };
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/start/tests.rs"]
mod tests;
