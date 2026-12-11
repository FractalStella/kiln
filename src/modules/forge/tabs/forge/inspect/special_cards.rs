use super::kinds::{self, Glyph};
use super::traits_card::card;
use super::*;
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
const ANCHOR_WIDE: [(i64, &str, &str); 7] = [
    (9, "L", "Stretch down the left"),
    (10, "T", "Stretch along the top"),
    (11, "R", "Stretch down the right"),
    (12, "B", "Stretch along the bottom"),
    (13, "V", "Stretch the middle row"),
    (14, "H", "Stretch the middle column"),
    (15, "Full", "Fill the whole parent"),
];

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

    fn material_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let data: &Value = &self.xf.x.material;
        if data.is_null() || data["props"].is_null() {
            return;
        }
        card(ui, "Surface", Glyph::Sphere, |ui| {
            if data["std"].as_bool() != Some(true) {
                if crate::theme::btn(ui, "Give it a surface").on_hover_text("Adds a standard material").clicked() {
                    self.set_material(acts, "albedo_color", "Color(0.8, 0.8, 0.8, 1)".into());
                }
                return;
            }
            theme::row(ui, |ui| {
                ui.add_sized(
                    [84.0, theme::ROW_H],
                    egui::Label::new(RichText::new("Colour").color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY)),
                );
                let mut colour: Color32 =
                    to_color32(self.material_value("albedo_color").and_then(|text| parse_color(&text)).unwrap_or([1.0, 1.0, 1.0, 1.0]));
                if ui.color_edit_button_srgba(&mut colour).changed() {
                    self.set_material(acts, "albedo_color", color_text(from_color32(colour)));
                }
            });
            for (label, name) in [("Metal", "metallic"), ("Roughness", "roughness"), ("Glow", "emission_energy_multiplier")] {
                let mut value: f32 = self.material_value(name).and_then(|text| text.parse().ok()).unwrap_or(0.0);
                let top: f32 = if name == "emission_energy_multiplier" { 8.0 } else { 1.0 };
                theme::row(ui, |ui| {
                    ui.add_sized(
                        [84.0, theme::ROW_H],
                        egui::Label::new(RichText::new(label).color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY)),
                    );
                    if ui.add(egui::Slider::new(&mut value, 0.0..=top).show_value(true)).changed() {
                        self.set_material(acts, name, format!("{value:.3}"));
                        if name == "emission_energy_multiplier" {
                            self.set_material(acts, "emission_enabled", (value > 0.0).to_string());
                        }
                    }
                });
            }
            ui.label(RichText::new("Pictures").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            let pictures: Vec<String> = self
                .project()
                .map(|p| {
                    let mut found = vec![];
                    super::hub::walk_files_pub(&p, &p, &mut found, &["png", "jpg", "jpeg", "webp", "exr", "hdr"]);
                    found
                        .iter()
                        .filter(|f| !f.starts_with(p.join("addons")) && !f.starts_with(p.join(".godot")))
                        .map(|f| format!("res://{}", f.strip_prefix(&p).unwrap_or(f).to_string_lossy().replace('\\', "/")))
                        .collect()
                })
                .unwrap_or_default();
            for (label, name, switch) in [
                ("Colour map", "albedo_texture", ""),
                ("Normal map", "normal_texture", "normal_enabled"),
                ("Roughness map", "roughness_texture", ""),
                ("Metal map", "metallic_texture", ""),
                ("Glow map", "emission_texture", "emission_enabled"),
                ("Shadow map (AO)", "ao_texture", "ao_enabled"),
                ("Height map", "heightmap_texture", "heightmap_enabled"),
            ] {
                let current: String = self.material_value(name).filter(|v| v.starts_with("res://")).unwrap_or_default();
                theme::row(ui, |ui| {
                    ui.add_sized(
                        [96.0, theme::ROW_H],
                        egui::Label::new(RichText::new(label).color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY)),
                    );
                    let shown = if current.is_empty() { "none".to_string() } else { current.rsplit('/').next().unwrap_or("").to_string() };
                    ui.menu_button(shown, |ui| {
                        if crate::theme::btn(ui, "None").clicked() {
                            self.set_material(acts, name, String::new());
                            ui.close();
                        }
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            for p in &pictures {
                                if crate::theme::btn_any(ui, p).clicked() {
                                    self.set_material(acts, name, p.clone());
                                    if !switch.is_empty() {
                                        self.set_material(acts, switch, "true".into());
                                    }
                                    ui.close();
                                }
                            }
                        });
                    });
                    let drop = ui.label(RichText::new("drop here").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                    if let Some(path) = drop.dnd_release_payload::<String>() {
                        if path.starts_with("res://") {
                            self.set_material(acts, name, (*path).clone());
                            if !switch.is_empty() {
                                self.set_material(acts, switch, "true".into());
                            }
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for (name, metal, rough) in [("Matte", 0.0, 1.0), ("Shiny", 0.1, 0.2), ("Metal", 1.0, 0.25), ("Rubber", 0.0, 0.85)] {
                    if crate::theme::btn_any(ui, name).clicked() {
                        self.set_material(acts, "metallic", format!("{metal:.2}"));
                        self.set_material(acts, "roughness", format!("{rough:.2}"));
                    }
                }
                if crate::theme::btn(ui, "Glass").clicked() {
                    self.set_material(acts, "transparency", "1".into());
                    self.set_material(acts, "albedo_color", "Color(0.8, 0.9, 1.0, 0.3)".into());
                    self.set_material(acts, "roughness", "0.05".into());
                }
            });
        });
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

    fn layout_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        card(ui, "Anchor", Glyph::Panel, |ui| {
            for row in ANCHOR_GRID {
                theme::row(ui, |ui| {
                    for (preset, tip) in row {
                        let (rect, response) = ui.allocate_exact_size(vec2(26.0, 20.0), egui::Sense::click());
                        let painter: egui::Painter = ui.painter().clone();
                        painter.rect_filled(rect, 4.0, if response.hovered() { theme::SURFACE_RAISED } else { theme::SURFACE_SUNKEN });
                        painter.circle_filled(rect.center(), 3.0, theme::ACCENT);
                        if response.on_hover_text(tip).clicked() {
                            acts.push(Act::Call("anchors", json!([self.sel.clone(), preset]), Rk::Mut));
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for (preset, label, tip) in ANCHOR_WIDE {
                    let colour: Color32 = match preset {
                        9 | 11 => crate::theme::INFO,
                        10 | 12 => crate::theme::GROUP_1,
                        13 | 14 => crate::theme::GROUP_7,
                        _ => crate::theme::GROUP_4,
                    };
                    let _ = label;
                    if theme::stretch_button(ui, preset, colour, tip).clicked() {
                        acts.push(Act::Call("anchors", json!([self.sel.clone(), preset]), Rk::Mut));
                    }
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
                            changed |= ui.add(egui::DragValue::new(angle).speed(0.5).suffix("°")).changed();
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
                                moved |= ui.add(egui::DragValue::new(v).speed(0.005).max_decimals(3)).changed();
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
                    && ui
                        .button(if flat { "Fit visibility rect" } else { "Fit visibility box" })
                        .on_hover_text("Sizes the box the camera checks to where the particles are now, so they are not cut off")
                        .clicked()
                {
                    acts.push(Act::Call("particles", json!([self.sel.clone(), "bounds", "", 0]), Rk::Mut));
                }
                if graphics
                    && ui
                        .button("Convert to CPU particles")
                        .on_hover_text("Run on the processor, for older graphics cards and the web")
                        .clicked()
                {
                    acts.push(Act::Call("particles", json!([self.sel.clone(), "to_cpu", "", 0]), Rk::Mut));
                }
                if !flat {
                    ui.menu_button("Emit from a mesh ▾", |ui| {
                        let mut meshes: Vec<String> = vec![];
                        fn walk(node: &Value, out: &mut Vec<String>) {
                            if node["c"].as_str() == Some("MeshInstance3D") {
                                out.extend(node["p"].as_str().map(String::from));
                            }
                            for child in node["k"].as_array().into_iter().flatten() {
                                walk(child, out);
                            }
                        }
                        if let Some(scene) = &self.scene {
                            walk(&scene.tree, &mut meshes);
                        }
                        if meshes.is_empty() {
                            ui.label("Add a mesh to the scene first");
                        }
                        for path in meshes {
                            if crate::theme::btn_any(ui, &path).on_hover_text("2048 points spread over its surface").clicked() {
                                acts.push(Act::Call("particles", json!([self.sel.clone(), "from_mesh", path, 2048]), Rk::Mut));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
    }

    pub(super) fn special_cards(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let class: &str = &self.props_cls;
        if kinds::is_a(class, "Sprite2D") || kinds::is_a(class, "Sprite3D") || kinds::is_a(class, "TextureRect") {
            self.sprite_card(ui, acts);
        }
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
        if kinds::is_a(class, "Control") {
            self.layout_card(ui, acts);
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
                if ui
                    .selectable_label(self.xf.x.poly.on, if self.xf.x.poly.on { "Editing points" } else { "Edit the points" })
                    .on_hover_text("Drag points, click an edge to add one, Alt+click a point to remove it  P")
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
