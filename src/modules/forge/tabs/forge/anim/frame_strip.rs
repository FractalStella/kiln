use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

const CELL: f32 = 72.0;

pub(super) fn cell_uv(cell: &Value) -> Option<(String, Rect, f32)> {
    let path = cell[0].as_str().filter(|p| p.starts_with("res://"))?;
    let number = |i: usize| cell[i].as_f64().unwrap_or(0.0) as f32;
    let (wide, tall) = (number(1), number(2));
    let (x, y, w, h) = (number(3), number(4), number(5), number(6));
    if wide <= 0.0 || tall <= 0.0 || w <= 0.0 || h <= 0.0 {
        return None;
    }
    Some((path.to_string(), Rect::from_min_max(pos2(x / wide, y / tall), pos2((x + w) / wide, (y + h) / tall)), w / h))
}

/// The scene and the node that new frames go to, whatever is selected by the time they are picked. `add_to` is the animation
/// that gets them, or none for a new one.
pub(crate) struct FramesFor {
    scene: String,
    node: String,
    add_to: Option<String>,
}

fn pick_pictures(project: &Path) {
    let dir = project.to_path_buf();
    crate::ui::files::pick_many(&pictures_key(project), move || {
        crate::ui::files::Dialog::new().set_directory(dir).add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "svg"])
    });
}

fn pictures_key(project: &Path) -> String {
    crate::ui::files::Asker::of(project).key("frames_from_pictures")
}

impl Engine {
    pub(super) fn frames_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.sel_class() != "AnimatedSprite2D" {
            crate::theme::empty_note(ui, "onion", "No animated sprite selected", "Select a Frames node.");
            return;
        }
        let sel = self.sel.clone();
        let scene = self.scene.as_ref().map(|scene| scene.path.clone()).unwrap_or_default();
        let project = self.project().unwrap_or_default();
        let anims: Vec<Value> = self.xf.finfo["anims"].as_array().cloned().unwrap_or_default();
        let mut budget: u32 = 3;
        egui::ScrollArea::vertical().id_salt("eng_frames").auto_shrink([false, false]).show(ui, |ui| {
            ui.label(
                RichText::new("Cut frames from a sprite sheet")
                    .font(FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                self.img_combo(ui, "frames_img");
                ui.add(crate::theme::kit::DragValue::new(&mut self.xf.fcols.0).range(1..=64).prefix("columns "));
                ui.add(crate::theme::kit::DragValue::new(&mut self.xf.fcols.1).range(1..=64).prefix("rows "));
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.fname).hint_text("Walk").desired_width(90.0));
                ui.add(crate::theme::kit::DragValue::new(&mut self.xf.ffps).range(1.0..=120.0).suffix(" per second"));
                if crate::theme::btn(ui, "Make animation").on_hover_text("Cut the sheet into frames").clicked()
                    && !self.xf.pick_img.is_empty()
                    && !self.xf.fname.trim().is_empty()
                {
                    acts.push(Act::Call(
                        "frames_make",
                        json!([
                            sel.clone(),
                            self.xf.pick_img.clone(),
                            self.xf.fcols.0,
                            self.xf.fcols.1,
                            self.xf.fname.trim(),
                            self.xf.ffps
                        ]),
                        Rk::Toast,
                    ));
                    self.xf.poll_at = None;
                }
            });
            if let Some(picked) = crate::ui::files::take_many(&pictures_key(&project)) {
                let mut paths: Vec<String> = picked.iter().filter(|p| p.starts_with(&project)).map(|p| res_path(&project, p)).collect();
                paths.sort();
                let wanted = self.xf.frames_for.take().filter(|wanted| wanted.scene == scene);
                if paths.is_empty() {
                    crate::modules::notify(crate::modules::Level::Warn, "Pick pictures inside the project");
                } else if let Some(FramesFor { node, add_to, .. }) = wanted {
                    acts.push(match add_to {
                        Some(name) => Act::Call("frames_set", json!([node, name, "add_pictures", paths]), Rk::Quiet),
                        None => Act::Call("frames_from_pictures", json!([node, paths, self.xf.fname.trim(), self.xf.ffps]), Rk::Toast),
                    });
                } else {
                    crate::modules::notify(crate::modules::Level::Warn, "Another scene is open now: pick the pictures again");
                }
                self.xf.poll_at = None;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("or make it from separate pictures").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                if theme::quiet_button(ui, "Pick pictures…", "One picture per frame, in file name order").clicked()
                    && !self.xf.fname.trim().is_empty()
                {
                    self.xf.frames_for = Some(FramesFor { scene: scene.clone(), node: sel.clone(), add_to: None });
                    pick_pictures(&project);
                }
            });
            for item in &anims {
                let name = item["n"].as_str().unwrap_or("").to_string();
                let cells: Vec<Value> = item["cells"].as_array().cloned().unwrap_or_default();
                let total = item["frames"].as_i64().unwrap_or(0);
                let send = |acts: &mut Vec<Act>, action: &str, value: Value| {
                    acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), action, value]), Rk::Quiet))
                };
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Frames of {name}"))
                            .font(FontId::new(crate::theme::text::BODY, theme::semibold()))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(crate::util::text::pl(format!("{total} frame(s)")))
                            .color(theme::TEXT_MUTED)
                            .size(crate::theme::text::BODY),
                    );
                    let mut speed = item["fps"].as_f64().unwrap_or(8.0);
                    if ui.add(crate::theme::kit::DragValue::new(&mut speed).range(1.0..=120.0).suffix(" per second")).changed() {
                        send(acts, "fps", json!(speed));
                    }
                    let mut repeat = item["loop"].as_bool().unwrap_or(true);
                    if crate::forge_ui::toggle(ui, &mut repeat, "Loop", "") {
                        send(acts, "loop", json!(repeat));
                    }
                    if theme::quiet_button(ui, "Add pictures…", "Add one frame per picture at the end").clicked() {
                        self.xf.frames_for = Some(FramesFor { scene: scene.clone(), node: sel.clone(), add_to: Some(name.clone()) });
                        pick_pictures(&project);
                    }
                    for (text, action, tip) in [
                        ("Use", "use", "Show this animation on the node"),
                        ("Play", "play", "Play it in the editor"),
                        ("Stop", "stop", "Stop it"),
                        ("Delete", "delete", "Remove this animation"),
                    ] {
                        if theme::quiet_button(ui, text, tip).clicked() {
                            send(acts, action, json!(0));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(7.0, 7.0);
                    for (index, cell) in cells.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL + 14.0), Sense::click());
                        let picked = self.xf.x.frame_pick == (name.clone(), index);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("Frame {} of {name}", index + 1))
                        });
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let painter = ui.painter().clone();
                        painter.rect(
                            rect,
                            6.0,
                            theme::DOCK,
                            Stroke::new(if picked { 2.0 } else { 1.0 }, if picked { theme::ACCENT } else { theme::SEPARATOR }),
                            StrokeKind::Inside,
                        );
                        if let Some((resource, uv, aspect)) = cell_uv(cell) {
                            if let Some(texture) =
                                crate::modules::forge::tabs::forge::library::thumb(ui.ctx(), &project, &resource, &mut budget)
                            {
                                let room = CELL - 12.0;
                                let size = if aspect >= 1.0 { vec2(room, room / aspect) } else { vec2(room * aspect, room) };
                                painter.image(
                                    texture,
                                    Rect::from_center_size(pos2(rect.center().x, rect.top() + CELL * 0.5), size),
                                    uv,
                                    crate::theme::NO_TINT,
                                );
                            }
                        }
                        painter.text(
                            pos2(rect.center().x, rect.bottom() - 9.0),
                            Align2::CENTER_CENTER,
                            format!("{}", index + 1),
                            FontId::proportional(crate::theme::text::SMALL),
                            theme::TEXT_MUTED,
                        );
                        let response = response.on_hover_text("Right-click to move, copy or remove this frame");
                        if response.clicked() {
                            self.xf.x.frame_pick = (name.clone(), index);
                        }
                        crate::ui::menu::right_click(&response, |ui| {
                            if index > 0 && crate::ui::menu::item(ui, "left", "Move earlier").clicked() {
                                send(acts, "frame_move", json!([index, index - 1]));
                                self.xf.poll_at = None;
                                ui.close();
                            }
                            if index + 1 < cells.len() && crate::ui::menu::item(ui, "right", "Move later").clicked() {
                                send(acts, "frame_move", json!([index, index + 1]));
                                self.xf.poll_at = None;
                                ui.close();
                            }
                            if crate::ui::menu::item(ui, "duplicate", "Make a copy").clicked() {
                                send(acts, "frame_dup", json!(index));
                                self.xf.poll_at = None;
                                ui.close();
                            }
                            if crate::ui::menu::item(ui, "delete", "Remove this frame").clicked() {
                                send(acts, "frame_del", json!(index));
                                self.xf.poll_at = None;
                                ui.close();
                            }
                        });
                    }
                    if !cells.is_empty() {
                        let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL + 14.0), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Add a frame to {name}")));
                        ui.painter().rect_stroke(
                            rect,
                            6.0,
                            Stroke::new(1.0, if response.hovered() { theme::ACCENT } else { theme::SEPARATOR }),
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            "+",
                            FontId::proportional(crate::theme::text::TITLE),
                            theme::TEXT_SECONDARY,
                        );
                        if response.on_hover_text("Add a copy of the picked frame, or of the last one").clicked() {
                            let at =
                                if self.xf.x.frame_pick.0 == name { self.xf.x.frame_pick.1.min(cells.len() - 1) } else { cells.len() - 1 };
                            send(acts, "frame_dup", json!(at));
                            self.xf.poll_at = None;
                        }
                    }
                });
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/anim/frame_strip/tests.rs"]
mod tests;
