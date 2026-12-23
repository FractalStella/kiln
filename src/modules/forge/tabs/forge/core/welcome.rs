use super::kind_glyphs;
use super::kinds::Glyph;
use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Stroke, StrokeKind, vec2};

impl Engine {
    pub(super) fn recent_scenes(&self) -> Vec<PathBuf> {
        // Asked every frame by Home and the welcome screen; each answer stats every scene file, so keep it for 1.5 seconds.
        thread_local! {
            static RECENT: std::cell::RefCell<Option<(Instant, usize, Option<PathBuf>, Vec<PathBuf>)>> = const { std::cell::RefCell::new(None) };
        }
        if let Some(list) = RECENT.with(|c| {
            c.borrow()
                .as_ref()
                .filter(|(at, n, project, _)| {
                    *n == self.files.len() && *project == self.project() && at.elapsed() < Duration::from_millis(1500)
                })
                .map(|e| e.3.clone())
        }) {
            return list;
        }
        let list = self.recent_scenes_from_disk();
        RECENT.with(|c| *c.borrow_mut() = Some((Instant::now(), self.files.len(), self.project(), list.clone())));
        list
    }

    fn recent_scenes_from_disk(&self) -> Vec<PathBuf> {
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = self
            .files
            .iter()
            .filter(|(path, _, is_dir)| !*is_dir && matches!(path.extension().and_then(|e| e.to_str()), Some("tscn" | "scn")))
            .filter_map(|(path, _, _)| std::fs::metadata(path).and_then(|meta| meta.modified()).ok().map(|time| (time, path.clone())))
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().take(8).map(|entry| entry.1).collect()
    }

    pub(super) fn welcome(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        crate::wallpaper::draw(ui, ui.max_rect(), "engine_scene");
        let project: PathBuf = self.project().unwrap_or_default();
        let name: String = project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let recent: Vec<PathBuf> = self.recent_scenes();
        egui::Frame::NONE.inner_margin(egui::Margin::same(28)).show(ui, |ui| {
            ui.label(RichText::new(format!("Welcome to {name}")).size(crate::theme::text::DISPLAY).strong().color(theme::TEXT));
            ui.add_space(18.0);
            ui.label(RichText::new("Start a scene").strong().color(theme::ACCENT));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (index, (title, blurb, glyph)) in [
                    ("Flat scene", "A 2D world", Glyph::Sprite),
                    ("3D scene", "A 3D world", Glyph::Mesh),
                    ("Screen scene", "Menus and HUDs", Glyph::Panel),
                    ("Empty scene", "Just a root node", Glyph::Empty),
                ]
                .iter()
                .enumerate()
                {
                    let (rect, response): (Rect, egui::Response) =
                        crate::theme::kit::hand_drawn(ui, vec2(170.0, 74.0), egui::Sense::click(), "Start card");
                    let painter: egui::Painter = ui.painter().clone();
                    painter.rect_filled(rect, 10.0, if response.hovered() { theme::CONTROL } else { theme::DOCK });
                    painter.rect_stroke(
                        rect,
                        10.0,
                        Stroke::new(1.0, if response.hovered() { theme::SELECTED_EDGE } else { theme::CONTROL }),
                        StrokeKind::Inside,
                    );
                    kind_glyphs::paint(&painter, rect.left_center() + vec2(26.0, 0.0), *glyph, theme::ACCENT);
                    painter.text(
                        rect.left_center() + vec2(52.0, -9.0),
                        Align2::LEFT_CENTER,
                        *title,
                        FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT,
                    );
                    painter.text(
                        rect.left_center() + vec2(52.0, 10.0),
                        Align2::LEFT_CENTER,
                        *blurb,
                        FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT_MUTED,
                    );
                    if response.clicked() {
                        acts.push(Act::Dlg(Dlg::NewScene { dir: project.clone(), name: "new_scene".into(), root: index }));
                    }
                }
            });
            ui.add_space(20.0);
            ui.label(RichText::new("Recent scenes").strong().color(theme::ACCENT));
            ui.add_space(4.0);
            if recent.is_empty() {
                crate::theme::empty_note(ui, "nodes", "No scenes", "");
            }
            for path in recent {
                let relative: String = res_path(&project, &path);
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new(relative.trim_start_matches("res://")).size(crate::theme::text::BODY).color(theme::TEXT),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_text("Open it")
                    .clicked()
                {
                    acts.push(Act::OpenScene(relative));
                }
            }
            ui.add_space(20.0);
            ui.label(RichText::new("Shortcuts").strong().color(theme::ACCENT));
            for tip in [
                "Hold the right mouse button in a 3D scene to look around and fly with W A S D.",
                "Drag a picture, a model or a scene from the Library into the view to place it.",
                "Ctrl+Space opens the Library, Ctrl+K searches every command, Shift+Space gives the view the whole window.",
            ] {
                ui.label(RichText::new(tip).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            }
        });
    }
}
