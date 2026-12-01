use crate::theme;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const COLOURS: &[(&str, &str, &str)] = &[
    ("bg", "Box", "#12100fe0"),
    ("border", "Border", "#ff7a2e"),
    ("text", "Words", "#ffffff"),
    ("name_bg", "Name box", "#291f1aff"),
    ("name_color", "Name", "#ff7a2e"),
    ("accent", "Accent", "#ff7a2e"),
    ("choice_bg", "Choice box (empty = default)", ""),
];
const NUMBERS: &[(&str, &str, f64, f64, f64)] = &[
    ("font_size", "Text size", 8.0, 64.0, 16.0),
    ("border_width", "Border width", 0.0, 16.0, 2.0),
    ("radius", "Corner roundness", 0.0, 48.0, 8.0),
    ("left", "Left edge (0 to 1)", 0.0, 1.0, 0.05),
    ("right", "Right edge (0 to 1)", 0.0, 1.0, 0.95),
    ("top", "Top edge (0 to 1)", 0.0, 1.0, 0.72),
    ("bottom", "Bottom edge (0 to 1)", 0.0, 1.0, 0.96),
    ("texture_margin", "Picture border margin", 0.0, 128.0, 16.0),
    ("blip_every", "Blip every how many letters", 1.0, 12.0, 2.0),
    ("blip_pitch", "Blip pitch", 0.25, 3.0, 1.0),
];
const FILES: &[(&str, &str)] = &[("font", "Font file"), ("texture", "Box picture"), ("blip", "Blip sound")];

#[derive(Default)]
pub(super) struct KitEditors {
    project: PathBuf,
    skins: Value,
    skin: String,
    new_skin: String,
    skins_dirty: bool,
    pub target: Target,
    key: String,
    scene_file: String,
    stage: i64,
    picture: String,
    shown: Option<(String, egui::TextureHandle)>,
    document: Value,
    loaded: String,
    drag_from: Option<Pos2>,
    selected: usize,
    regions_dirty: bool,
}

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Target {
    #[default]
    Censor,
    Touch,
}

fn read(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
}

fn on_disk(project: &Path, resource: &str) -> PathBuf {
    project.join(resource.trim().trim_start_matches("res://"))
}

pub(super) fn parse_colour(text: &str) -> Option<Color32> {
    let hex = text.trim().strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let alpha = if hex.len() == 8 { at(6)? } else { 255 };
    Some(Color32::from_rgba_unmultiplied(at(0)?, at(2)?, at(4)?, alpha))
}

pub(super) fn drawn_region(from: Pos2, to: Pos2, picture: Rect) -> Option<[f64; 4]> {
    let area = Rect::from_two_pos(from, to).intersect(picture);
    if picture.width() <= 0.0 || picture.height() <= 0.0 || area.width() < 4.0 || area.height() < 4.0 {
        return None;
    }
    let round = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
    Some([
        round((area.left() - picture.left()) / picture.width()),
        round((area.top() - picture.top()) / picture.height()),
        round(area.width() / picture.width()),
        round(area.height() / picture.height()),
    ])
}

pub(super) fn region_list<'a>(document: &'a mut Value, target: Target, key: &str, stage: i64) -> Option<&'a mut Vec<Value>> {
    if !document.is_object() {
        *document = json!({});
    }
    let holder: &mut Value = match target {
        Target::Censor => {
            if key.is_empty() {
                return None;
            }
            let slot = &mut document[key];
            if !slot.is_array() {
                *slot = json!([]);
            }
            return slot.as_array_mut();
        }
        Target::Touch if stage < 0 => document,
        Target::Touch => document.get_mut("stages")?.get_mut(stage as usize)?,
    };
    if !holder["regions"].is_array() {
        holder["regions"] = json!([]);
    }
    holder["regions"].as_array_mut()
}

impl KitEditors {
    fn follow(&mut self, project: &Path) {
        if self.project != project {
            *self = KitEditors { project: project.to_path_buf(), stage: -1, ..Default::default() };
            self.skins = read(&project.join("kiln/ui_skins.json"));
        }
    }

    pub fn skins_ui(&mut self, ui: &mut egui::Ui, project: &Path) {
        self.follow(project);
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Text box looks for the game, saved in kiln/ui_skins.json.");
        if !self.skins["skins"].is_object() {
            self.skins["skins"] = json!({});
        }
        let names: Vec<String> = self.skins["skins"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        theme::row(ui, |ui| {
            for name in &names {
                let used = self.skins["active"] == json!(name);
                let label = if used { format!("{name} (in use)") } else { name.clone() };
                if ui.selectable_label(&self.skin == name, label).clicked() {
                    self.skin = name.clone();
                }
            }
        });
        theme::row(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_skin).hint_text("new look name").desired_width(160.0));
            let name = self.new_skin.trim().to_string();
            let free = !name.is_empty() && !names.contains(&name);
            if ui.add_enabled(free, egui::Button::new("+ Look")).on_disabled_hover_text("Type a name that is not used yet").clicked() {
                self.skins["skins"][&name] = json!({});
                self.skin = name;
                self.new_skin.clear();
                self.skins_dirty = true;
            }
            if ui.add_enabled(self.skins_dirty, egui::Button::new("Save looks")).on_disabled_hover_text("Nothing changed").clicked() {
                let text = serde_json::to_string_pretty(&self.skins).unwrap_or_default();
                match crate::util::save_file(project.join("kiln/ui_skins.json"), text.as_bytes()) {
                    Ok(()) => self.skins_dirty = false,
                    Err(why) => crate::tabs::notify(crate::tabs::Level::Error, format!("Could not save the looks: {why}")),
                }
            }
        });
        if !names.contains(&self.skin) {
            return;
        }
        let chosen = self.skin.clone();
        theme::row(ui, |ui| {
            if ui.button("Use this look").clicked() {
                self.skins["active"] = json!(chosen);
                self.skins_dirty = true;
            }
            if ui.button(eframe::egui::RichText::new("Delete this look").color(crate::theme::DANGER)).clicked() {
                if let Some(all) = self.skins["skins"].as_object_mut() {
                    all.remove(&chosen);
                }
                self.skins_dirty = true;
            }
        });
        let mut look = self.skins["skins"][&chosen].clone();
        if !look.is_object() {
            return;
        }
        let before = look.clone();
        preview(ui, &look);
        egui::Grid::new("skin_fields").num_columns(2).spacing(vec2(10.0, 4.0)).show(ui, |ui| {
            for (key, label, usual) in COLOURS {
                ui.label(*label);
                let mut text = look[*key].as_str().unwrap_or(usual).to_string();
                ui.horizontal(|ui| {
                    if let Some(mut colour) = parse_colour(&text) {
                        if ui.color_edit_button_srgba(&mut colour).changed() {
                            let [r, g, b, a] = colour.to_srgba_unmultiplied();
                            look[*key] = json!(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"));
                        }
                    }
                    if ui.add(egui::TextEdit::singleline(&mut text).desired_width(100.0)).changed() {
                        look[*key] = json!(text);
                    }
                });
                ui.end_row();
            }
            for (key, label, low, high, usual) in NUMBERS {
                ui.label(*label);
                let mut number = look[*key].as_f64().unwrap_or(*usual);
                let speed = if *high <= 3.0 { 0.01 } else { 1.0 };
                if ui.add(egui::DragValue::new(&mut number).range(*low..=*high).speed(speed)).changed() {
                    look[*key] = json!(number);
                }
                ui.end_row();
            }
            for (key, label) in FILES {
                ui.label(*label);
                let mut text = look[*key].as_str().unwrap_or("").to_string();
                if ui.add(egui::TextEdit::singleline(&mut text).hint_text("res://…").desired_width(240.0)).changed() {
                    look[*key] = json!(text);
                }
                ui.end_row();
            }
            ui.label("Typing sound");
            let mut on = look["blips"].as_bool().unwrap_or(false);
            if crate::forge_ui::toggle(ui, &mut on, "Blips while text types", "") {
                look["blips"] = json!(on);
            }
            ui.end_row();
        });
        if look != before {
            self.skins["skins"][&chosen] = look;
            self.skins_dirty = true;
        }
    }

    pub fn regions_ui(&mut self, ui: &mut egui::Ui, project: &Path) {
        self.follow(project);
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Drag on the picture to mark an area.");
        theme::row(ui, |ui| {
            for (target, label) in [(Target::Censor, "Censor areas"), (Target::Touch, "Touch areas of a scene")] {
                if ui.selectable_label(self.target == target, label).clicked() && self.target != target {
                    self.target = target;
                    self.loaded.clear();
                    self.regions_dirty = false;
                }
            }
        });
        let field = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
            theme::row(ui, |ui| {
                ui.label(label);
                ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(320.0));
            });
        };
        field(ui, "Picture", &mut self.picture, "res://art/scene.png");
        let file = match self.target {
            Target::Censor => {
                field(ui, "Name", &mut self.key, "empty = the picture's path");
                project.join("kiln/censor.json")
            }
            Target::Touch => {
                field(ui, "Scene file", &mut self.scene_file, "res://scenes/touch.json");
                theme::row(ui, |ui| {
                    ui.label("Stage (-1 = all)");
                    ui.add(egui::DragValue::new(&mut self.stage).range(-1..=99));
                });
                on_disk(project, &self.scene_file)
            }
        };
        let identity = file.display().to_string();
        if self.loaded != identity && !self.regions_dirty {
            self.document = read(&file);
            self.loaded = identity;
        }
        let key = if self.key.trim().is_empty() { self.picture.trim().to_string() } else { self.key.trim().to_string() };
        if self.shown.as_ref().is_none_or(|s| s.0 != self.picture) {
            self.shown = image::open(on_disk(project, &self.picture)).ok().map(|loaded| {
                let small = loaded.thumbnail(1024, 1024).to_rgba8();
                let size = [small.width() as usize, small.height() as usize];
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw());
                (self.picture.clone(), ui.ctx().load_texture("kit_region_picture", pixels, Default::default()))
            });
        }
        let touch_missing = self.target == Target::Touch && (self.scene_file.trim().is_empty() || !file.is_file());
        let Some((_, texture)) = self.shown.clone() else {
            ui.label(RichText::new("Type the path of a picture in this game").color(theme::BONE3));
            return;
        };
        if touch_missing {
            ui.label(RichText::new("Type the path of an existing scene file").color(theme::BONE3));
            return;
        }
        let Some(list) = region_list(&mut self.document, self.target, &key, self.stage) else {
            ui.label(RichText::new("That stage is not in the scene file").color(theme::BONE3));
            return;
        };
        let size = texture.size_vec2();
        let fit = (ui.available_width().min(640.0) / size.x).min(360.0 / size.y).min(1.0);
        let (area, response) = ui.allocate_exact_size(size * fit, Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.image(texture.id(), area, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        let screen = |r: &Value| {
            let n = |i: usize| r["rect"][i].as_f64().unwrap_or(0.0) as f32;
            Rect::from_min_size(area.min + vec2(n(0) * area.width(), n(1) * area.height()), vec2(n(2) * area.width(), n(3) * area.height()))
        };
        for (i, region) in list.iter().enumerate() {
            let colour = if i == self.selected { theme::EMBER_HI } else { Color32::WHITE };
            if region["shape"] == json!("ellipse") {
                let at = screen(region);
                painter.add(egui::epaint::EllipseShape::stroke(at.center(), at.size() / 2.0, Stroke::new(2.0, colour)));
            } else {
                painter.rect_stroke(screen(region), 0.0, Stroke::new(2.0, colour), StrokeKind::Inside);
            }
        }
        if response.drag_started() {
            self.drag_from = ui.input(|i| i.pointer.press_origin());
        }
        if let (Some(from), Some(now)) = (self.drag_from, response.interact_pointer_pos()) {
            painter.rect_stroke(Rect::from_two_pos(from, now), 0.0, Stroke::new(1.0, theme::EMBER_HI), StrokeKind::Inside);
            if response.drag_stopped() {
                if let Some(rect) = drawn_region(from, now, area) {
                    list.push(match self.target {
                        Target::Censor => json!({"rect": rect, "mode": "build", "shape": "rect"}),
                        Target::Touch => json!({"name": format!("area {}", list.len() + 1), "rect": rect, "shape": "rect", "gesture": "tap", "action": ""}),
                    });
                    self.selected = list.len() - 1;
                    self.regions_dirty = true;
                }
                self.drag_from = None;
            }
        } else if response.clicked() {
            if let Some(at) = response.interact_pointer_pos() {
                if let Some(i) = list.iter().rposition(|r| screen(r).contains(at)) {
                    self.selected = i;
                }
            }
        }
        if let Some(region) = list.get_mut(self.selected) {
            let before = region.clone();
            theme::row(ui, |ui| {
                for shape in ["rect", "ellipse"] {
                    if ui.selectable_label(region["shape"] == json!(shape), shape).clicked() {
                        region["shape"] = json!(shape);
                    }
                }
            });
            let choice = |ui: &mut egui::Ui, region: &mut Value, key: &str, options: &[&str]| {
                theme::row(ui, |ui| {
                    ui.label(key);
                    for option in options {
                        if ui.selectable_label(region[key] == json!(option), *option).clicked() {
                            region[key] = json!(option);
                        }
                    }
                });
            };
            match self.target {
                Target::Censor => choice(ui, region, "mode", &["build", "mosaic", "bars", "blur", "light", "off"]),
                Target::Touch => {
                    for (key, label) in [("name", "Name"), ("action", "What it does")] {
                        theme::row(ui, |ui| {
                            ui.label(label);
                            let mut text = region[key].as_str().unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::singleline(&mut text).desired_width(260.0)).changed() {
                                region[key] = json!(text);
                            }
                        });
                    }
                    choice(ui, region, "gesture", &["tap", "rub"]);
                }
            }
            if *region != before {
                self.regions_dirty = true;
            }
        }
        let count = list.len();
        let mut remove = false;
        theme::row(ui, |ui| {
            ui.label(RichText::new(format!("{count} area(s)")).color(theme::BONE3));
            remove = ui
                .add_enabled(self.selected < count, egui::Button::new(crate::theme::danger("Delete area")))
                .on_disabled_hover_text("Click an area first")
                .clicked();
        });
        if remove {
            list.remove(self.selected);
            self.selected = self.selected.saturating_sub(1);
            self.regions_dirty = true;
        }
        if ui.add_enabled(self.regions_dirty, egui::Button::new("Save areas")).on_disabled_hover_text("Nothing changed").clicked() {
            let text = serde_json::to_string_pretty(&self.document).unwrap_or_default();
            match crate::util::save_file(&file, text.as_bytes()) {
                Ok(()) => self.regions_dirty = false,
                Err(why) => crate::tabs::notify(crate::tabs::Level::Error, format!("Could not save the areas: {why}")),
            }
        }
    }
}

fn preview(ui: &mut egui::Ui, look: &Value) {
    let colour = |key: &str, usual: &str| parse_colour(look[key].as_str().unwrap_or(usual)).unwrap_or(Color32::GRAY);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width().min(480.0), 110.0), Sense::hover());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, Color32::from_gray(40));
    let inner = Rect::from_min_max(area.min + vec2(12.0, 34.0), area.max - vec2(12.0, 10.0));
    let round = look["radius"].as_f64().unwrap_or(8.0) as f32;
    let width = look["border_width"].as_f64().unwrap_or(2.0) as f32;
    painter.rect_filled(inner, round, colour("bg", "#12100fe0"));
    painter.rect_stroke(inner, round, Stroke::new(width, colour("border", "#ff7a2e")), StrokeKind::Inside);
    let name = Rect::from_min_size(area.min + vec2(24.0, 12.0), vec2(90.0, 24.0));
    painter.rect_filled(name, round.min(8.0), colour("name_bg", "#291f1aff"));
    let font = egui::FontId::proportional(13.0);
    painter.text(name.center(), egui::Align2::CENTER_CENTER, "Name", font, colour("name_color", "#ff7a2e"));
    let size = (look["font_size"].as_f64().unwrap_or(16.0) as f32).clamp(10.0, 28.0);
    let words = egui::FontId::proportional(size);
    painter.text(inner.min + vec2(14.0, 14.0), egui::Align2::LEFT_TOP, "What the character says.", words, colour("text", "#ffffff"));
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/kit_editors/tests.rs"]
mod tests;
