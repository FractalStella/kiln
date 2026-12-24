use super::kinds::{self, Glyph};
use super::traits_card::card;
use super::*;
use crate::theme::kit;
use eframe::egui::{Color32, RichText, vec2};

pub(super) fn parse_color(text: &str) -> Option<[f32; 4]> {
    let inner: &str = text.trim().strip_prefix("Color(")?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split(',').filter_map(|part| part.trim().parse().ok()).collect();
    match parts.len() {
        4 => Some([parts[0], parts[1], parts[2], parts[3]]),
        3 => Some([parts[0], parts[1], parts[2], 1.0]),
        _ => None,
    }
}

pub(super) fn color_text(color: [f32; 4]) -> String {
    format!("Color({:.4}, {:.4}, {:.4}, {:.4})", color[0], color[1], color[2], color[3])
}

fn to_color32(color: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied((color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8, (color[3] * 255.0) as u8)
}

fn from_color32(color: Color32) -> [f32; 4] {
    let raw: [u8; 4] = color.to_srgba_unmultiplied();
    [raw[0] as f32 / 255.0, raw[1] as f32 / 255.0, raw[2] as f32 / 255.0, raw[3] as f32 / 255.0]
}

/// A picture slot of a material, and the switch that must be on for it to show.
struct Map {
    label: &'static str,
    name: &'static str,
    switch: &'static str,
}

const fn map(label: &'static str, name: &'static str, switch: &'static str) -> Map {
    Map { label, name, switch }
}

/// The first `EVERYDAY_MAPS` always show; the rest are under More maps.
const EVERYDAY_MAPS: usize = 2;
const MAPS: [Map; 7] = [
    map("Colour map", "albedo_texture", ""),
    map("Normal map", "normal_texture", "normal_enabled"),
    map("Roughness map", "roughness_texture", ""),
    map("Metal map", "metallic_texture", ""),
    map("Glow map", "emission_texture", "emission_enabled"),
    map("Shadow map", "ao_texture", "ao_enabled"),
    map("Height map", "heightmap_texture", "heightmap_enabled"),
];

const GLOW_MOST: f32 = 8.0;
/// The engine's numbers for which side of a surface is left out.
const CULL_BACK: &str = "0";
const CULL_NONE: &str = "2";
const PICTURE_LIST_H: f32 = 240.0;

impl Engine {
    fn material_value(&self, name: &str) -> Option<String> {
        self.xf.x.material["props"]
            .as_array()?
            .iter()
            .find(|item| item["n"].as_str() == Some(name))
            .and_then(|item| item["s"].as_str().map(String::from))
    }

    fn set_material(&self, acts: &mut Vec<Act>, name: &str, text: String) {
        acts.push(Act::Call("material_set", json!([self.sel.clone(), name, text]), Rk::Mut));
    }

    /// The material on the node's surface: the few values set every day. The rest is in its slot, among the properties.
    fn material_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let data: &Value = &self.xf.x.material;
        if data.is_null() || data["props"].is_null() {
            return;
        }
        let title = data["name"].as_str().filter(|name| !name.is_empty()).unwrap_or("Material");
        self.fold(ui, "card Material", title, true).icon("effect", theme::TOOL).show(ui, |ui| {
            if data["std"].as_bool() != Some(true) {
                if crate::theme::btn(ui, "Give it a surface").on_hover_text("Adds a standard material").clicked() {
                    self.set_material(acts, "albedo_color", "Color(0.8, 0.8, 0.8, 1)".into());
                }
                return;
            }
            kit::prop_row(ui, "Colour", "", |ui| {
                let mut colour: Color32 =
                    to_color32(self.material_value("albedo_color").and_then(|text| parse_color(&text)).unwrap_or([1.0, 1.0, 1.0, 1.0]));
                if super::panels::colour_field(ui, &mut colour).changed() {
                    self.set_material(acts, "albedo_color", color_text(from_color32(colour)));
                }
            });
            let number = |name: &str| self.material_value(name).and_then(|text| text.parse::<f32>().ok()).unwrap_or(0.0);
            for (label, name) in [("Metal", "metallic"), ("Roughness", "roughness")] {
                let mut value = number(name);
                if theme::slider_row(ui, label, "", false, kit::Slider::new(&mut value, 0.0..=1.0)).changed() {
                    self.set_material(acts, name, format!("{value:.3}"));
                }
            }
            for map in &MAPS[..EVERYDAY_MAPS] {
                self.map_row(ui, map, acts);
            }
            let glows = self.material_value("emission_enabled").as_deref() == Some("true");
            let mut glow = if glows { number("emission_energy_multiplier") } else { 0.0 };
            if theme::slider_row(ui, "Glow", "How much light it seems to give", false, kit::Slider::new(&mut glow, 0.0..=GLOW_MOST))
                .changed()
            {
                self.set_material(acts, "emission_energy_multiplier", format!("{glow:.3}"));
                self.set_material(acts, "emission_enabled", (glow > 0.0).to_string());
            }
            kit::prop_row(ui, "Two-sided", "Also draw the inside", |ui| {
                let mut both = self.material_value("cull_mode").as_deref() == Some(CULL_NONE);
                if theme::named(ui.add(kit::Checkbox::without_text(&mut both)), "Two-sided").changed() {
                    self.set_material(acts, "cull_mode", if both { CULL_NONE } else { CULL_BACK }.into());
                }
            });
            kit::prop_row(ui, "Preset", "Start from a known surface", |ui| {
                crate::ui::menu::field(ui, "Choose…", |ui| self.surface_presets(ui, acts));
            });
            self.fold(ui, "card Material maps", "More maps", false).plain().show(ui, |ui| {
                for map in &MAPS[EVERYDAY_MAPS..] {
                    self.map_row(ui, map, acts);
                }
            });
        });
    }

    fn surface_presets(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        for (name, metal, rough) in [("Matte", 0.0, 1.0), ("Shiny", 0.1, 0.2), ("Metal", 1.0, 0.25), ("Rubber", 0.0, 0.85)] {
            if crate::ui::menu::item(ui, "", name).clicked() {
                self.set_material(acts, "metallic", format!("{metal:.2}"));
                self.set_material(acts, "roughness", format!("{rough:.2}"));
                ui.close();
            }
        }
        if crate::ui::menu::item(ui, "", "Glass").clicked() {
            self.set_material(acts, "transparency", "1".into());
            self.set_material(acts, "albedo_color", "Color(0.8, 0.9, 1.0, 0.3)".into());
            self.set_material(acts, "roughness", "0.05".into());
            ui.close();
        }
    }

    /// One picture of the material: pick it from the project or drop it on the row.
    fn map_row(&self, ui: &mut egui::Ui, map: &Map, acts: &mut Vec<Act>) {
        let current: String = self.material_value(map.name).filter(|v| v.starts_with("res://")).unwrap_or_default();
        let shown = if current.is_empty() { "None" } else { current.rsplit('/').next().unwrap_or("") };
        let put = |acts: &mut Vec<Act>, path: String| {
            if !map.switch.is_empty() && !path.is_empty() {
                self.set_material(acts, map.switch, "true".into());
            }
            self.set_material(acts, map.name, path);
        };
        let field = kit::prop_row(ui, map.label, "", |ui| {
            crate::ui::menu::field(ui, shown, |ui| {
                if crate::ui::menu::item(ui, "none", "None").clicked() {
                    put(acts, String::new());
                    ui.close();
                }
                egui::ScrollArea::vertical().max_height(PICTURE_LIST_H).show(ui, |ui| {
                    for path in self.project_pictures() {
                        if crate::ui::menu::choice(ui, path == current, &path).clicked() {
                            put(acts, path);
                            ui.close();
                        }
                    }
                });
            })
        });
        if let Some(path) = field.dnd_release_payload::<String>().filter(|path| path.starts_with("res://")) {
            put(acts, (*path).clone());
        }
    }

    pub(super) fn project_pictures(&self) -> Vec<String> {
        let Some(project) = self.project() else { return vec![] };
        crate::util::files::source_files(&project, &["png", "jpg", "jpeg", "webp", "exr", "hdr"])
            .iter()
            .filter(|file| !file.starts_with(project.join("addons")))
            .map(|file| res_path(&project, file))
            .collect()
    }

    fn sky_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        card(ui, "Mood", Glyph::Sky, |ui| {
            ui.horizontal_wrapped(|ui| {
                for name in ["Noon", "Dusk", "Night", "Fog", "Clear"] {
                    if crate::theme::btn_any(ui, name).on_hover_text("Sets the sky, ambient light, fog and glow together").clicked() {
                        acts.push(Act::Call("env_preset", json!([self.sel.clone(), name]), Rk::Mut));
                    }
                }
            });
            if crate::theme::btn(ui, "Open every sky and fog setting").clicked() {
                acts.push(Act::PushSub("environment".into()));
            }
        });
    }

    fn bones_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let bones: Vec<Value> = self.xf.x.bones["bones"].as_array().cloned().unwrap_or_default();
        if bones.is_empty() {
            return;
        }
        card(ui, "Bones", Glyph::Mover, |ui| {
            egui::ScrollArea::vertical().id_salt("bones_scroll").max_height(200.0).show(ui, |ui| {
                for (index, bone) in bones.iter().enumerate() {
                    let rotation: Vec<f64> = bone["r"]
                        .as_array()
                        .map(|list| list.iter().map(|value| value.as_f64().unwrap_or(0.0)).collect())
                        .unwrap_or_default();
                    if rotation.len() != 3 {
                        continue;
                    }
                    let mut angles: [f32; 3] = [rotation[0] as f32, rotation[1] as f32, rotation[2] as f32];
                    theme::row(ui, |ui| {
                        ui.add_sized(
                            [84.0, theme::ROW_H],
                            egui::Label::new(
                                RichText::new(bone["n"].as_str().unwrap_or("bone"))
                                    .color(theme::TEXT_SECONDARY)
                                    .size(crate::theme::text::BODY),
                            )
                            .truncate(),
                        );
                        let mut changed: bool = false;
                        for angle in angles.iter_mut() {
                            changed |= ui.add(crate::theme::kit::DragValue::new(angle).speed(0.5).suffix("°")).changed();
                        }
                        if changed {
                            acts.push(Act::Call("bone_set", json!([self.sel.clone(), index, angles[0], angles[1], angles[2]]), Rk::Mut));
                        }
                    });
                    if let Some(at) = bone["t"].as_array().filter(|t| t.len() == 3) {
                        let mut place: [f32; 3] = [0, 1, 2].map(|i| at[i].as_f64().unwrap_or(0.0) as f32);
                        theme::row(ui, |ui| {
                            ui.add_sized(
                                [84.0, theme::ROW_H],
                                egui::Label::new(RichText::new("  place").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL)),
                            );
                            let mut moved = false;
                            for v in place.iter_mut() {
                                moved |= ui.add(crate::theme::kit::DragValue::new(v).speed(0.005).max_decimals(3)).changed();
                            }
                            if moved {
                                acts.push(Act::Call("bone_move", json!([self.sel.clone(), index, place[0], place[1], place[2]]), Rk::Mut));
                            }
                        });
                    }
                }
            });
        });
    }

    /// The editors of the selected kind of node. Its tools are above the scene (stage/pick_tools.rs).
    pub(super) fn special_cards(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let class: &str = &self.props_cls;
        if kinds::is_a(class, "GeometryInstance3D") {
            self.material_card(ui, acts);
        }
        if class == "WorldEnvironment" {
            self.sky_card(ui, acts);
        }
        if class == "Gradient" {
            self.gradient_card(ui, acts);
        }
        if class == "Curve" {
            self.curve_card(ui, acts);
        }
        if class == "GridMap" {
            self.gridmap_card(ui, acts);
        }
        if class == "Skeleton3D" {
            self.bones_card(ui, acts);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/special_cards/tests.rs"]
mod tests;
