use crate::gfx::scene3d::{glb, model::*};
use crate::modules::*;
use eframe::egui;
use egui::RichText;
#[allow(unused_imports)]
use std::{
    any::Any,
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

pub mod preview;

use crate::util::color::hex_to_f32 as hex;
pub fn presets() -> Vec<(&'static str, Env)> {
    let mk = |fog: (bool, u32, bool, f32, f32, f32),
              sky: (u32, u32, u32),
              amb: (u32, f32),
              sun: (bool, u32, f32, f32, f32),
              tone: &str,
              glow: bool| Env {
        extra: Default::default(),
        sky_physical: false,
        sky_panorama: false,
        links: Default::default(),
        vol: Vol::default(),
        fog: Fog { on: fog.0, color: hex(fog.1), exp: fog.2, near: fog.3, far: fog.4, density: fog.5, ..Default::default() },
        sky: Sky { top: hex(sky.0), horizon: hex(sky.1), ground: hex(sky.2) },
        ambient: hex(amb.0),
        ambient_energy: amb.1,
        sun: Sun { on: sun.0, color: hex(sun.1), energy: sun.2, yaw: sun.3, pitch: sun.4 },
        tonemap: tone.into(),
        glow,
        glow_intensity: 0.6,
    };
    vec![
        ("Dungeon (default)", Env::default()),
        (
            "Noon",
            mk(
                (false, 0xb8d4f0, false, 30.0, 120.0, 0.01),
                (0x4a86d6, 0xbcd8f2, 0x6b6a5c),
                (0xa8b8d0, 0.8),
                (true, 0xfff4e0, 1.3, 40.0, -55.0),
                "aces",
                false,
            ),
        ),
        (
            "Dusk",
            mk(
                (true, 0x6a4a52, false, 10.0, 60.0, 0.02),
                (0x2b2f5e, 0xe08a5a, 0x2a2224),
                (0x8a7090, 0.55),
                (true, 0xff9a5a, 1.0, 250.0, -12.0),
                "filmic",
                true,
            ),
        ),
        (
            "Night",
            mk(
                (true, 0x0a0f1c, true, 5.0, 30.0, 0.06),
                (0x03050c, 0x101a30, 0x05060a),
                (0x384a78, 0.35),
                (true, 0x8aa0ff, 0.25, 200.0, -35.0),
                "filmic",
                false,
            ),
        ),
        (
            "Swamp fog",
            mk(
                (true, 0x44503c, true, 2.0, 25.0, 0.12),
                (0x30382c, 0x6a7a58, 0x20281c),
                (0x7a8a68, 0.7),
                (true, 0xd8e0a8, 0.5, 20.0, -40.0),
                "reinhard",
                false,
            ),
        ),
    ]
}

fn color_row(ui: &mut egui::Ui, label: &str, c: &mut [f32; 3]) -> bool {
    crate::theme::kit::prop_row(ui, label, "", |ui| crate::ui::colour::button(ui, c).changed())
}
fn drag(ui: &mut egui::Ui, label: &str, v: &mut f32, speed: f32, range: std::ops::RangeInclusive<f32>) -> bool {
    ui.label(label);
    ui.add(crate::theme::drag_value(v).speed(speed).range(range).max_decimals(3)).changed()
}

const ROW_LABEL_SHARE: f32 = 0.34;

pub fn hex_of(c: [f32; 3]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", b(c[0]), b(c[1]), b(c[2]))
}

pub fn sun_angle(pitch: f32) -> f32 {
    (-pitch).clamp(0.0, 89.0)
}
pub fn sun_pitch(angle: f32) -> f32 {
    -angle.clamp(0.0, 89.0)
}

fn env_row<R>(ui: &mut egui::Ui, label: &str, tip: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    use crate::theme::size;
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        let w = ui.available_width() * ROW_LABEL_SHARE;
        let (r, resp) = ui.allocate_exact_size(egui::vec2(w, size::CONTROL), egui::Sense::hover());
        ui.painter().text(
            r.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT_SECONDARY,
        );
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
        add(ui)
    })
    .inner
}

fn swatch_hex(ui: &mut egui::Ui, c: &mut [f32; 3]) -> bool {
    let changed = crate::ui::colour::button(ui, c).changed();
    let code = hex_of(*c);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(RichText::new(code).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
    });
    changed
}

fn switch_row(ui: &mut egui::Ui, glyph: &str, label: &str, on: &mut bool, tip: &str) -> bool {
    use crate::theme::size;
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        let (r, _) = ui.allocate_exact_size(egui::vec2(size::ICON, size::CONTROL), egui::Sense::hover());
        crate::theme::glyph(ui.painter(), glyph, r.center(), crate::theme::GROUP_2);
        ui.label(RichText::new(label).strong().color(crate::theme::TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| crate::forge_ui::toggle(ui, on, "", tip)).inner
    })
    .inner
}

pub fn env_rows(ui: &mut egui::Ui, e: &mut Env) -> bool {
    use crate::theme::BarSlider;
    let mut ch = false;
    env_row(
        ui,
        "Sky",
        "The sky from its top to the horizon. Exports as a ProceduralSkyMaterial. Fog hides the sky: turn it off to see the gradient",
        |ui| {
            ch |= crate::ui::colour::button(ui, &mut e.sky.top).changed();
            ui.label(RichText::new("to").size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
            ch |= crate::ui::colour::button(ui, &mut e.sky.horizon).changed();
        },
    );
    env_row(ui, "Ground", "The colour under the horizon", |ui| ch |= swatch_hex(ui, &mut e.sky.ground));
    ch |= switch_row(ui, "light", "Sun light", &mut e.sun.on, "A sun that lights the whole scene and casts shadows");
    crate::theme::enabled_group(ui, e.sun.on, "Turn the sun light on first", |ui| {
        let mut angle = sun_angle(e.sun.pitch);
        if ui.add(BarSlider::new(&mut angle, 0.0..=89.0, "Angle").suffix("\u{b0}")).changed() {
            e.sun.pitch = sun_pitch(angle);
            ch = true;
        }
        let mut turn = e.sun.yaw.rem_euclid(360.0);
        if ui.add(BarSlider::new(&mut turn, 0.0..=359.0, "Turn").suffix("\u{b0}")).changed() {
            e.sun.yaw = turn;
            ch = true;
        }
        ch |= ui.add(BarSlider::new(&mut e.sun.energy, 0.0..=16.0, "Strength").decimals(1)).changed();
        env_row(ui, "Colour", "", |ui| ch |= swatch_hex(ui, &mut e.sun.color));
    });
    env_row(ui, "Ambient", "The light that reaches everything, even in shadow", |ui| ch |= swatch_hex(ui, &mut e.ambient));
    ch |= ui.add(BarSlider::new(&mut e.ambient_energy, 0.0..=8.0, "Ambient strength").decimals(1)).changed();
    ch |= switch_row(ui, "fog", "Fog", &mut e.fog.on, "Distance fog. Its mode and the rarer settings are under More fog");
    crate::theme::enabled_group(ui, e.fog.on, "Turn the fog on first", |ui| {
        if e.fog.exp {
            ch |= ui.add(BarSlider::new(&mut e.fog.density, 0.0..=1.0, "Fog density").decimals(3)).changed();
        } else {
            ch |= ui.add(BarSlider::new(&mut e.fog.near, 0.0..=500.0, "Fog starts").suffix(" m").decimals(1)).changed();
            ch |= ui.add(BarSlider::new(&mut e.fog.far, 0.1..=1000.0, "Fog full").suffix(" m").decimals(1)).changed();
            if e.fog.far < e.fog.near + 0.1 {
                e.fog.far = e.fog.near + 0.1;
            }
        }
        env_row(ui, "Fog colour", "", |ui| ch |= swatch_hex(ui, &mut e.fog.color));
    });
    ch
}

pub fn env_ui(ui: &mut egui::Ui, scene: &mut BuildScene, shared: &mut Shared) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Preset").color(crate::theme::TEXT_MUTED));
        crate::theme::kit::ComboBox::from_id_salt("world_preset")
            .selected_text("Choose a look…")
            .width(160.0)
            .show_ui(ui, |ui| {
                for (n, p) in presets() {
                    if crate::theme::kit::selectable_label(ui, false, n).clicked() {
                        scene.env = p;
                        ch = true;
                    }
                }
            })
            .response
            .on_hover_text("Start from a ready-made sky, fog and light. Everything stays editable below");
    });
    let e = &mut scene.env;
    ch |= env_rows(ui, e);
    crate::theme::kit::Fold::new(RichText::new("More fog").strong()).show(ui, |ui| {
        let mode_name = if !e.fog.exp { "Depth" } else { "Exponential" };
        ui.horizontal_wrapped(|ui| {
            ui.label("Mode");
            crate::theme::kit::ComboBox::from_id_salt("fogmode").selected_text(mode_name).show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, !e.fog.exp, "Depth").clicked() {
                    e.fog.exp = false;
                    e.fog.exp2 = false;
                    ch = true;
                }
                if crate::theme::kit::selectable_label(ui, e.fog.exp, "Exponential").clicked() {
                    e.fog.exp = true;
                    e.fog.exp2 = false;
                    ch = true;
                }
            });
        });
        {
            if !e.fog.exp {
                ui.horizontal_wrapped(|ui| {
                    ch |= drag(ui, "strength", &mut e.fog.strength, 0.01, 0.0..=1.0);
                    ch |= drag(ui, "curve", &mut e.fog.curve, 0.02, 0.01..=16.0);
                });
            }
            ui.horizontal_wrapped(|ui| {
                ch |= drag(ui, "light energy", &mut e.fog.light_energy, 0.02, 0.0..=16.0);
                ch |= drag(ui, "sun scatter", &mut e.fog.sun_scatter, 0.01, 0.0..=16.0);
            });
            ui.horizontal_wrapped(|ui| {
                ch |= drag(ui, "aerial perspective", &mut e.fog.aerial, 0.01, 0.0..=1.0);
                ch |= drag(ui, "sky affect", &mut e.fog.sky_affect, 0.01, 0.0..=1.0);
            });
            ui.horizontal_wrapped(|ui| {
                ch |= drag(ui, "height", &mut e.fog.height, 0.1, -1000.0..=1000.0);
                ch |= drag(ui, "height density", &mut e.fog.height_density, 0.002, -10.0..=10.0);
            });
        }
    });
    crate::theme::kit::Fold::new(RichText::new("Volumetric fog").strong()).default_open(e.vol.on).show(ui, |ui| {
                ch |= crate::theme::kit::checkbox(ui, &mut e.vol.on, "Enabled").on_hover_text("Real volumetric fog in the game. Needs the Forward+ renderer. The preview here is a close match: Godot's reacts to every light and blends over time").changed();
                crate::theme::enabled_group(ui, e.vol.on, "Turn volumetric fog on first", |ui| {
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "density", &mut e.vol.density, 0.002, 0.0..=8.0); ch |= drag(ui, "length", &mut e.vol.length, 0.5, 0.0..=1024.0); });
                    ch |= color_row(ui, "albedo", &mut e.vol.albedo); ch |= color_row(ui, "emission", &mut e.vol.emission);
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "emission energy", &mut e.vol.emission_energy, 0.02, 0.0..=1024.0); ch |= drag(ui, "anisotropy", &mut e.vol.anisotropy, 0.01, -0.9..=0.9); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "ambient inject", &mut e.vol.ambient_inject, 0.01, 0.0..=16.0); ch |= drag(ui, "GI inject", &mut e.vol.gi_inject, 0.01, 0.0..=16.0); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "detail spread", &mut e.vol.detail_spread, 0.02, 0.5..=6.0); ch |= drag(ui, "sky affect", &mut e.vol.sky_affect, 0.01, 0.0..=1.0); });
                    ui.horizontal_wrapped(|ui| { ch |= crate::forge_ui::toggle(ui, &mut e.vol.temporal, "Temporal reprojection", ""); ch |= drag(ui, "amount", &mut e.vol.temporal_amount, 0.01, 0.5..=0.985); });
                    ui.small("GI inject, detail spread and temporal reprojection have no visible effect in this preview, only in the game.");
                });
            });
    crate::theme::kit::Fold::new(RichText::new("Post").strong()).default_open(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Tonemap");
            crate::theme::kit::ComboBox::from_id_salt("tone").selected_text(e.tonemap.clone()).show_ui(ui, |ui| {
                for t in ["linear", "reinhard", "filmic", "aces"] {
                    if crate::theme::kit::selectable_label(ui, e.tonemap == t, t).clicked() {
                        e.tonemap = t.into();
                        ch = true;
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ch |= crate::forge_ui::toggle(ui, &mut e.glow, "Glow", "");
            ch |= drag(ui, "intensity", &mut e.glow_intensity, 0.02, 0.0..=4.0);
        });
        ui.small("Preview glow is an approximation (highlight lift, no blur); the real bloom happens in the game.");
    });
    ui.separator();
    crate::theme::kit::Fold::new(RichText::new("All engine settings").strong()).show(ui, |ui| {
                { let cur = if e.sky_panorama { 2 } else if e.sky_physical { 1 } else { 0 }; ui.horizontal_wrapped(|ui| { ui.label("Sky"); for (k, l) in [(0, "Procedural"), (1, "Physical"), (2, "Panorama")] { if crate::theme::kit::selectable_label(ui, cur == k, l).clicked() && cur != k { e.sky_physical = k == 1; e.sky_panorama = k == 2; ch = true; } } }); }
                {
                    ch |= crate::godot_props::links_ui(ui, &["Environment"], &mut e.links, shared, "w_envl"); ch |= crate::godot_props::links_ui(ui, &["WorldEnvironment"], &mut e.links, shared, "w_wel");
                    ch |= crate::godot_props::props_ui(ui, &["Environment"], &mut e.extra, "w_env");
                    { let cls = if e.sky_panorama { "PanoramaSkyMaterial" } else if e.sky_physical { "PhysicalSkyMaterial" } else { "ProceduralSkyMaterial" }; ch |= crate::godot_props::props_ui(ui, &[cls], &mut e.extra, "w_sky"); ch |= crate::godot_props::links_ui(ui, &[cls], &mut e.links, shared, "w_skyl"); }
                    ui.label(RichText::new("Sun").small()); ch |= crate::godot_props::props_ui(ui, &["Light3D", "DirectionalLight3D"], &mut e.extra, "w_sun"); ch |= crate::godot_props::links_ui(ui, &["Light3D"], &mut e.links, shared, "w_sunl");
                    ui.label(RichText::new("Camera attributes").small()); ch |= crate::godot_props::props_ui(ui, &["CameraAttributesPractical"], &mut e.extra, "w_cam");
                    ui.small("Exposure, brightness, contrast, saturation and background show in this preview. The others (SSAO, SSIL, SSR, SDFGI, glow detail...) only show in Godot.");
                }
            });
    ch
}

pub fn save_env_only(scene: &BuildScene, shared: &Shared) {
    let base = glb::slug(&scene.name);
    let (env, sh) = (scene.env.clone(), shared.textures.clone());
    crate::ui::files::save_into(
        || crate::ui::files::Dialog::new().set_title("Save the environment into this folder (inside your Godot project)"),
        move |dir| {
            let shared = Shared { textures: sh, ..Default::default() };
            let mut files = vec![];
            let t = glb::env_tres_files(&env, &shared, &crate::export::res_path(dir), &mut files);
            files.push((format!("{base}_env.tres"), t.into_bytes()));
            for (n, f) in &files {
                let p = dir.join(n);
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                crate::util::files::save_file(p, f).map_err(|e| format!("Export failed: {e}")).map_err(anyhow::Error::msg)?;
            }
            Ok(crate::util::text::pl(format!("Wrote {} file(s) to {}", files.len(), dir.display())))
        },
    );
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/world/tests.rs"]
mod tests;
