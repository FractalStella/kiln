use super::*;
use crate::ui::window;
use eframe::egui::{RichText, vec2};

#[derive(Default)]
pub struct ThemeEd {
    pub open: bool,
    pub path: String,
    pub types: Value,
    pub ty: String,
    pub new_type: String,
    pub new_name: String,
    pub err: String,
}

const KINDS: [(&str, &str, &str); 4] = [
    ("color", "colors", "Colours"),
    ("constant", "constants", "Numbers"),
    ("font_size", "font_sizes", "Text sizes"),
    ("stylebox", "styleboxes", "Boxes (backgrounds and borders)"),
];

pub(super) fn colour(value: &Value) -> [f32; 4] {
    let get = |index: usize| value[index].as_f64().unwrap_or(1.0) as f32;
    [get(0), get(1), get(2), get(3)]
}

fn four(value: &Value) -> [f32; 4] {
    let get = |index: usize| value[index].as_f64().unwrap_or(0.0) as f32;
    [get(0), get(1), get(2), get(3)]
}

impl Engine {
    pub(super) fn open_theme_editor(&mut self, res: String) {
        let editor: &mut ThemeEd = &mut self.xf.x.theme_ed;
        editor.open = true;
        editor.path = res.clone();
        editor.types = Value::Null;
        editor.ty.clear();
        editor.err.clear();
        self.call("theme_load", json!([res]), Rk::ThemeEd);
    }

    pub(super) fn theme_editor_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.theme_ed.open {
            return;
        }
        let mut open: bool = !theme::pressed_outside_windows(ctx);
        let path: String = self.xf.x.theme_ed.path.clone();
        let types: Value = self.xf.x.theme_ed.types.clone();
        let mut ty: String = self.xf.x.theme_ed.ty.clone();
        let mut new_type: String = self.xf.x.theme_ed.new_type.clone();
        let mut new_name: String = self.xf.x.theme_ed.new_name.clone();
        let err: String = self.xf.x.theme_ed.err.clone();
        let mut calls: Vec<(&'static str, Value)> = Vec::new();
        window::Window::new("Theme editor").open(&mut open).default_size(vec2(680.0, 480.0)).show(ctx, |ui| { theme::dialog_look(ui);
            ui.label(RichText::new(&path).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            if !err.is_empty() {
                ui.label(RichText::new(&err).color(crate::theme::DANGER));
            }
            let names: Vec<String> = types.as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
            if ty.is_empty() || !names.contains(&ty) {
                ty = names.first().cloned().unwrap_or_default();
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.label(RichText::new("Kinds of control").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                    egui::ScrollArea::vertical().id_salt("theme_types").max_height(340.0).show(ui, |ui| {
                        for name in &names {
                            if crate::theme::kit::selectable_label(ui, *name == ty, name).clicked() {
                                ty = name.clone();
                            }
                        }
                    });
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut new_type).hint_text("New kind, e.g. Button").desired_width(140.0));
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("theme_items").auto_shrink([false, false]).show(ui, |ui| {
                        let target: String = if ty.is_empty() { new_type.trim().to_string() } else { ty.clone() };
                        let entry: &Value = &types[ty.as_str()];
                        for (kind, key, title) in KINDS {
                            crate::forge_ui::slab(ui, title, "", "setup", |ui| {
                                let items: Vec<(String, Value)> = entry[key].as_object().map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
                                for (name, value) in items {
                                    ui.horizontal(|ui| {
                                        crate::forge_ui::left_label(ui, &name, 150.0, theme::ROW_H, theme::TEXT_SECONDARY);
                                        match kind {
                                            "color" => {
                                                let mut rgba: [f32; 4] = colour(&value);
                                                if crate::theme::kit::color_edit_button_rgba_unmultiplied(ui, &mut rgba).changed() {
                                                    calls.push(("theme_set", json!([path, ty, kind, name, rgba])));
                                                }
                                            }
                                            "constant" | "font_size" => {
                                                let mut number: i64 = value.as_i64().unwrap_or(0);
                                                if ui.add(crate::theme::kit::DragValue::new(&mut number).speed(0.5)).changed() {
                                                    calls.push(("theme_set", json!([path, ty, kind, name, number])));
                                                }
                                            }
                                            _ => {
                                                let mut background: [f32; 4] = colour(&value["bg"]);
                                                let mut border_color: [f32; 4] = colour(&value["border_color"]);
                                                let mut border: [f32; 4] = four(&value["border"]);
                                                let mut radius: [f32; 4] = four(&value["radius"]);
                                                let mut margin: [f32; 4] = four(&value["margin"]);
                                                let mut changed: bool = false;
                                                if value["class"].as_str() == Some("StyleBoxFlat") {
                                                    changed |= crate::theme::kit::color_edit_button_rgba_unmultiplied(ui, &mut background).on_hover_text("Fill").changed();
                                                    changed |= crate::theme::kit::color_edit_button_rgba_unmultiplied(ui, &mut border_color).on_hover_text("Border colour").changed();
                                                    crate::theme::kit::menu_button(ui, "Edges", |ui| {
                                                        for (label, values) in [("Border widths (left, top, right, bottom)", &mut border), ("Corner radius (top-left, top-right, bottom-right, bottom-left)", &mut radius), ("Inner space (left, top, right, bottom; -1 = default)", &mut margin)] {
                                                            ui.label(RichText::new(label).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                                                            ui.horizontal(|ui| {
                                                                for number in values.iter_mut() {
                                                                    changed |= ui.add(crate::theme::kit::DragValue::new(number).speed(0.5)).changed();
                                                                }
                                                            });
                                                        }
                                                    });
                                                } else {
                                                    ui.label(RichText::new(value["class"].as_str().unwrap_or("")).color(theme::TEXT_MUTED));
                                                }
                                                if changed {
                                                    calls.push(("theme_set", json!([path, ty, kind, name, {"bg": background, "border_color": border_color, "border": border.map(|n| n as i64), "radius": radius.map(|n| n as i64), "margin": margin}])));
                                                }
                                            }
                                        }
                                        if theme::sbtn(ui, "Remove").clicked() {
                                            calls.push(("theme_remove", json!([path, ty, kind, name])));
                                        }
                                    });
                                }
                                ui.horizontal(|ui| {
                                    let id: egui::Id = ui.scope_id().with(("theme_add", kind));
                                    let mut text: String = ui.data_mut(|data| data.get_temp::<String>(id)).unwrap_or_default();
                                    ui.add(crate::theme::kit::TextEdit::singleline(&mut text).hint_text("name").desired_width(140.0));
                                    if theme::sbtn(ui, "+ Add").clicked() && !text.trim().is_empty() && !target.is_empty() {
                                        calls.push(("theme_add", json!([path, target, kind, text.trim()])));
                                        text.clear();
                                        ty = target.clone();
                                    }
                                    ui.data_mut(|data| data.insert_temp(id, text));
                                });
                            });
                        }
                    });
                });
            });
        });
        let editor: &mut ThemeEd = &mut self.xf.x.theme_ed;
        editor.open = open;
        editor.ty = ty;
        editor.new_type = new_type;
        editor.new_name = std::mem::take(&mut new_name);
        for (method, args) in calls {
            self.call(method, args, Rk::ThemeEd);
        }
    }
}
