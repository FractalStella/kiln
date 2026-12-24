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

const ANCHOR_GRID: [[(i64, &str); 3]; 3] = [
    [(0, "Top left"), (5, "Top centre"), (1, "Top right")],
    [(4, "Left centre"), (8, "Centre"), (6, "Right centre")],
    [(2, "Bottom left"), (7, "Bottom centre"), (3, "Bottom right")],
];
const ANCHOR_WIDE: [(i64, &str); 7] = [
    (9, "Stretch down the left"),
    (10, "Stretch along the top"),
    (11, "Stretch down the right"),
    (12, "Stretch along the bottom"),
    (13, "Stretch the middle row"),
    (14, "Stretch the middle column"),
    (15, "Fill the whole parent"),
];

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

    fn project_pictures(&self) -> Vec<String> {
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

    /// Where a screen part holds on to its parent: one row, its choices in a card.
    pub(super) fn layout_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let now: Option<i64> = self.props.iter().find(|p| p.n == "anchors_preset").and_then(|p| p.s.trim().parse().ok());
        let known = ANCHOR_GRID.iter().flatten().copied().chain(ANCHOR_WIDE.iter().map(|(preset, tip)| (*preset, *tip)));
        let shown = known.into_iter().find(|(preset, _)| Some(*preset) == now).map_or("Custom", |(_, name)| name);
        kit::prop_row(ui, "Anchor", "The place in its parent it keeps when the size changes", |ui| {
            crate::ui::menu::field(ui, shown, |ui| {
                for row in ANCHOR_GRID {
                    theme::row(ui, |ui| {
                        for (preset, tip) in row {
                            let picked = Some(preset) == now;
                            let (rect, response) = kit::hand_drawn_selected(ui, vec2(36.0, 20.0), egui::Sense::click(), tip, picked);
                            let state = theme::look::State::of(&response, picked);
                            theme::look::control(ui.painter(), rect, state);
                            ui.painter().circle_filled(rect.center(), 3.0, state.ink());
                            if response.on_hover_text(tip).clicked() {
                                acts.push(Act::Call("anchors", json!([self.sel.clone(), preset]), Rk::Mut));
                                ui.close();
                            }
                        }
                    });
                }
                for row in ANCHOR_WIDE.chunks(4) {
                    theme::row(ui, |ui| {
                        for (preset, tip) in row {
                            if theme::stretch_button(ui, *preset, theme::TEXT_SECONDARY, tip).clicked() {
                                acts.push(Act::Call("anchors", json!([self.sel.clone(), preset]), Rk::Mut));
                                ui.close();
                            }
                        }
                    });
                }
            });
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

    fn particles_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, class: &str) {
        let flat: bool = class.ends_with("2D");
        let graphics: bool = class.starts_with("GPU");
        card(ui, "Particles", Glyph::Sphere, |ui| {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Restart").on_hover_text("Play the effect again from the start").clicked() {
                    acts.push(Act::Call("particles", json!([self.sel.clone(), "restart", "", 0]), Rk::Quiet));
                }
                if graphics
                    && crate::theme::btn_any(ui, if flat { "Fit visibility rect" } else { "Fit visibility box" })
                        .on_hover_text("Sizes the box the camera checks to where the particles are now, so they are not cut off")
                        .clicked()
                {
                    acts.push(Act::Call("particles", json!([self.sel.clone(), "bounds", "", 0]), Rk::Mut));
                }
                if graphics
                    && crate::theme::btn_any(ui, "Convert to CPU particles")
                        .on_hover_text("Run on the processor, for older graphics cards and the web")
                        .clicked()
                {
                    acts.push(Act::Call("particles", json!([self.sel.clone(), "to_cpu", "", 0]), Rk::Mut));
                }
                if !flat {
                    crate::theme::kit::menu_button(ui, "Emit from a mesh ▾", |ui| {
                        let meshes: Vec<String> = self.scene.as_ref().map_or_else(Vec::new, |scene| {
                            tree_nodes(&scene.tree)
                                .into_iter()
                                .filter(|n| n["c"].as_str() == Some("MeshInstance3D"))
                                .filter_map(|n| n["p"].as_str().map(String::from))
                                .collect()
                        });
                        if meshes.is_empty() {
                            ui.label("Add a mesh to the scene first");
                        }
                        for path in meshes {
                            if crate::ui::menu::item(ui, "", &path).on_hover_text("2048 points spread over its surface").clicked() {
                                acts.push(Act::Call("particles", json!([self.sel.clone(), "from_mesh", path, 2048]), Rk::Mut));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
    }

    /// The tools of the selected kind of node. Its properties are rows.
    pub(super) fn special_cards(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let class: &str = &self.props_cls;
        if kinds::is_a(class, "GeometryInstance3D") {
            self.material_card(ui, acts);
        }
        if class == "WorldEnvironment" {
            self.sky_card(ui, acts);
        }
        if kinds::is_a(class, "GPUParticles3D")
            || kinds::is_a(class, "GPUParticles2D")
            || kinds::is_a(class, "CPUParticles3D")
            || kinds::is_a(class, "CPUParticles2D")
        {
            self.particles_card(ui, acts, class);
        }
        self.bake_cards(ui, acts, class);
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
        if kinds::is_a(class, "MeshInstance3D") {
            card(ui, "Collision", Glyph::Shape, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, mode, tip) in [
                        ("Static body", "static", "A StaticBody3D child with the exact shape of this mesh"),
                        ("Exact shape sibling", "trimesh", "A CollisionShape3D next to this mesh with its exact shape (for static things)"),
                        ("Convex shape sibling", "convex", "A simpler wrapped shape that also works on moving bodies"),
                    ] {
                        if crate::theme::btn_any(ui, label).on_hover_text(tip).clicked() {
                            acts.push(Act::Call("mesh_collision", json!([self.sel.clone(), mode]), Rk::Mut));
                        }
                    }
                });
            });
        }
        if kinds::is_a(class, "Sprite2D") {
            card(ui, "Collision", Glyph::Shape, |ui| {
                if crate::theme::btn(ui, "Outline as collision sibling")
                    .on_hover_text("A CollisionPolygon2D next to this sprite that follows the solid pixels")
                    .clicked()
                {
                    acts.push(Act::Call("sprite_collision", json!([self.sel.clone()]), Rk::Mut));
                }
            });
        }
        if class == "NavigationRegion3D" || class == "NavigationRegion2D" {
            card(ui, "Navigation", Glyph::Path, |ui| {
                if crate::theme::btn(ui, "Bake the walkable area").on_hover_text("Builds the navigation mesh from the scene").clicked() {
                    acts.push(Act::Call("nav_bake", json!([self.sel.clone()]), Rk::Mut));
                }
            });
        }
        if kinds::is_a(class, "Polygon2D")
            || kinds::is_a(class, "CollisionPolygon2D")
            || kinds::is_a(class, "Line2D")
            || class == "CollisionShape2D"
            || class == "Path2D"
        {
            card(ui, "Outline", Glyph::Shape, |ui| {
                if crate::theme::kit::selectable_label(
                    ui,
                    self.xf.x.poly.on,
                    if self.xf.x.poly.on { "Editing points" } else { "Edit the points" },
                )
                .on_hover_text(keymap::KEYS.tip("Drag points, click an edge to add one, Alt+click a point to remove it", "poly"))
                .clicked()
                {
                    acts.push(Act::TogglePolyEdit);
                }
            });
        }
        if class == "AnimationTree" {
            card(ui, "States", Glyph::Animator, |ui| {
                if theme::quiet_button(ui, "Edit states", "Open the state map below").clicked() {
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("open_states"), true));
                }
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/special_cards/tests.rs"]
mod tests;
