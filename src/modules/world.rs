use super::*;
use crate::tabs::build::{glb, model::*};
use egui::RichText;

pub mod preview;

use crate::util::shared::hex_to_f32 as hex;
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
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 18.0], egui::Label::new(label));
        crate::theme::color_rgb(ui, c).changed()
    })
    .inner
}
fn drag(ui: &mut egui::Ui, label: &str, v: &mut f32, speed: f32, range: std::ops::RangeInclusive<f32>) -> bool {
    ui.label(label);
    ui.add(crate::theme::drag_value(v).speed(speed).range(range).max_decimals(3)).changed()
}

pub fn env_ui(ui: &mut egui::Ui, scene: &mut BuildScene, shared: &mut Shared) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Preset").color(crate::theme::BONE3));
        egui::ComboBox::from_id_salt("world_preset")
            .selected_text("Choose a look…")
            .width(160.0)
            .show_ui(ui, |ui| {
                for (n, p) in presets() {
                    if ui.selectable_label(false, n).clicked() {
                        scene.env = p;
                        ch = true;
                    }
                }
            })
            .response
            .on_hover_text("Start from a ready-made sky, fog and light. Everything stays editable below");
    });
    let e = &mut scene.env;
    egui::CollapsingHeader::new(RichText::new("Fog").strong()).default_open(true).show(ui, |ui| {
        ch |= crate::forge_ui::toggle(ui, &mut e.fog.on, "enabled", "");
        ch |= color_row(ui, "color", &mut e.fog.color);
        let unity = crate::unity::is_unity();
        let mode_name = if !e.fog.exp {
            if unity { "Linear" } else { "Depth" }
        } else if e.fog.exp2 && unity {
            "Exponential squared"
        } else {
            "Exponential"
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("mode");
            egui::ComboBox::from_id_salt("fogmode").selected_text(mode_name).show_ui(ui, |ui| {
                if ui.selectable_label(!e.fog.exp, if unity { "Linear" } else { "Depth" }).clicked() {
                    e.fog.exp = false;
                    e.fog.exp2 = false;
                    ch = true;
                }
                if ui.selectable_label(e.fog.exp && !(e.fog.exp2 && unity), "Exponential").clicked() {
                    e.fog.exp = true;
                    e.fog.exp2 = false;
                    ch = true;
                }
                if unity && ui.selectable_label(e.fog.exp && e.fog.exp2, "Exponential squared").clicked() {
                    e.fog.exp = true;
                    e.fog.exp2 = true;
                    ch = true;
                }
            });
        });
        if e.fog.exp {
            ui.horizontal_wrapped(|ui| {
                ch |= drag(ui, "density", &mut e.fog.density, 0.002, 0.0..=1.0);
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ch |= drag(ui, "near", &mut e.fog.near, 0.25, 0.0..=500.0);
                ch |= drag(ui, "far", &mut e.fog.far, 0.5, 0.1..=1000.0);
                if e.fog.far < e.fog.near + 0.1 {
                    e.fog.far = e.fog.near + 0.1;
                }
            });
        }
        if unity {
            ui.small("Unity's fog has only these settings, and it does not cover the sky. The options below stay for Godot.");
        }
        crate::theme::enabled_group(ui, !unity, "Unity's fog has none of these settings", |ui| {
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
        });
    });
    egui::CollapsingHeader::new(RichText::new("Volumetric fog").strong()).default_open(e.vol.on).show(ui, |ui| {
                ch |= ui.checkbox(&mut e.vol.on, "enabled").on_hover_text(if crate::unity::is_unity() { "Unity has no volumetric fog on URP or Built-in: with normal fog off, it exports as exponential fog of this density and color" } else { "Real volumetric fog in Godot. Needs the Forward+ renderer. The preview here is a close match: Godot's reacts to every light and blends over time" }).changed();
                crate::theme::enabled_group(ui, e.vol.on, "Turn volumetric fog on first", |ui| {
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "density", &mut e.vol.density, 0.002, 0.0..=8.0); ch |= drag(ui, "length", &mut e.vol.length, 0.5, 0.0..=1024.0); });
                    ch |= color_row(ui, "albedo", &mut e.vol.albedo); ch |= color_row(ui, "emission", &mut e.vol.emission);
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "emission energy", &mut e.vol.emission_energy, 0.02, 0.0..=1024.0); ch |= drag(ui, "anisotropy", &mut e.vol.anisotropy, 0.01, -0.9..=0.9); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "ambient inject", &mut e.vol.ambient_inject, 0.01, 0.0..=16.0); ch |= drag(ui, "GI inject", &mut e.vol.gi_inject, 0.01, 0.0..=16.0); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "detail spread", &mut e.vol.detail_spread, 0.02, 0.5..=6.0); ch |= drag(ui, "sky affect", &mut e.vol.sky_affect, 0.01, 0.0..=1.0); });
                    ui.horizontal_wrapped(|ui| { ch |= crate::forge_ui::toggle(ui, &mut e.vol.temporal, "temporal reprojection", ""); ch |= drag(ui, "amount", &mut e.vol.temporal_amount, 0.01, 0.5..=0.985); });
                    ui.small("GI inject, detail spread and temporal reprojection have no visible effect in this preview, only in Godot.");
                });
            });
    egui::CollapsingHeader::new(RichText::new("Sky").strong()).default_open(true).show(ui, |ui| {
        ch |= color_row(ui, "top", &mut e.sky.top);
        ch |= color_row(ui, "horizon", &mut e.sky.horizon);
        ch |= color_row(ui, "ground", &mut e.sky.ground);
        ui.small("Exports as a ProceduralSkyMaterial. Fog hides the sky: turn it off to see the gradient.");
    });
    egui::CollapsingHeader::new(RichText::new("Ambient + Sun").strong()).default_open(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ch |= color_row(ui, "ambient", &mut e.ambient);
            ch |= drag(ui, "energy", &mut e.ambient_energy, 0.02, 0.0..=8.0);
        });
        ch |= crate::forge_ui::toggle(ui, &mut e.sun.on, "sun light", "");
        ui.horizontal_wrapped(|ui| {
            ch |= color_row(ui, "sun", &mut e.sun.color);
            ch |= drag(ui, "energy", &mut e.sun.energy, 0.02, 0.0..=16.0);
        });
        ui.horizontal_wrapped(|ui| {
            ch |= drag(ui, "yaw", &mut e.sun.yaw, 1.0, -720.0..=720.0);
            ch |= drag(ui, "pitch", &mut e.sun.pitch, 1.0, -89.0..=0.0);
        });
    });
    egui::CollapsingHeader::new(RichText::new("Post").strong()).default_open(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("tonemap");
            egui::ComboBox::from_id_salt("tone").selected_text(e.tonemap.clone()).show_ui(ui, |ui| {
                for t in ["linear", "reinhard", "filmic", "aces"] {
                    if ui.selectable_label(e.tonemap == t, t).clicked() {
                        e.tonemap = t.into();
                        ch = true;
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ch |= crate::forge_ui::toggle(ui, &mut e.glow, "glow", "");
            ch |= drag(ui, "intensity", &mut e.glow_intensity, 0.02, 0.0..=4.0);
        });
        ui.small("Preview glow is an approximation (highlight lift, no blur); the real bloom happens in Godot (Unity exports skip glow).");
    });
    ui.separator();
    egui::CollapsingHeader::new(RichText::new(format!("All {} settings", crate::unity::name())).strong()).show(ui, |ui| {
                { let cur = if e.sky_panorama { 2 } else if e.sky_physical { 1 } else { 0 }; let unity = crate::unity::is_unity(); ui.horizontal_wrapped(|ui| { ui.label("sky"); for (k, l) in [(0, "Procedural"), (1, "Physical"), (2, "Panorama")] { if unity && k == 1 { continue; } if ui.selectable_label(cur == k, l).clicked() && cur != k { e.sky_physical = k == 1; e.sky_panorama = k == 2; ch = true; } } }); if unity && e.sky_panorama { ch |= crate::unity::links_ui(ui, &["PanoramaSkyMaterial"], &mut e.links, shared, "w_pano"); } }
                if crate::unity::is_unity() {
                    ch |= crate::unity::props_ui(ui, &["RenderSettings"], &mut e.extra, "w_rs");
                    if crate::unity::pipeline() == Some(crate::unity::Pipeline::Urp) { ui.label(RichText::new("Post-processing (URP Volume)").small()); ch |= crate::unity::props_ui(ui, crate::unity::unity_table::VOLUME, &mut e.extra, "w_vol"); ch |= crate::unity::links_ui(ui, crate::unity::unity_table::VOLUME, &mut e.links, shared, "w_voll"); ui.small("Turn on Post Processing on your camera to see these."); }
                    else { ui.small("Post-processing needs URP: Built-in has no Volume system without an extra package."); }
                } else {
                    ch |= crate::unity::links_ui(ui, &["Environment"], &mut e.links, shared, "w_envl"); ch |= crate::unity::links_ui(ui, &["WorldEnvironment"], &mut e.links, shared, "w_wel");
                    ch |= crate::unity::props_ui(ui, &["Environment"], &mut e.extra, "w_env");
                    { let cls = if e.sky_panorama { "PanoramaSkyMaterial" } else if e.sky_physical { "PhysicalSkyMaterial" } else { "ProceduralSkyMaterial" }; ch |= crate::unity::props_ui(ui, &[cls], &mut e.extra, "w_sky"); ch |= crate::unity::links_ui(ui, &[cls], &mut e.links, shared, "w_skyl"); }
                    ui.label(RichText::new("Sun").small()); ch |= crate::unity::props_ui(ui, &["Light3D", "DirectionalLight3D"], &mut e.extra, "w_sun"); ch |= crate::unity::links_ui(ui, &["Light3D"], &mut e.links, shared, "w_sunl");
                    ui.label(RichText::new("Camera attributes").small()); ch |= crate::unity::props_ui(ui, &["CameraAttributesPractical"], &mut e.extra, "w_cam");
                    ui.small("Exposure, brightness, contrast, saturation and background show in this preview. The others (SSAO, SSIL, SSR, SDFGI, glow detail...) only show in Godot.");
                }
            });
    ch
}

pub fn save_env_only(scene: &BuildScene, shared: &Shared) {
    let base = glb::slug(&scene.name);
    if crate::unity::is_unity() {
        let Some(p) = crate::unity::pipeline() else { return };
        let n = format!("{base}_env.kiln.json");
        let b = serde_json::to_vec_pretty(&glb::unity_env_doc(scene, p)).unwrap_or_default();
        crate::tabs::fd::save_into(
            || crate::tabs::fd::Dialog::new().set_title("Save the environment into this folder (inside your Unity project's Assets)"),
            move |dir| crate::unity::write_export(dir, &[(n, b)]).map_err(|e| format!("Export failed: {e}")),
        );
        return;
    }
    let (env, sh) = (scene.env.clone(), shared.textures.clone());
    crate::tabs::fd::save_into(
        || crate::tabs::fd::Dialog::new().set_title("Save the environment into this folder (inside your Godot project)"),
        move |dir| {
            let shared = Shared { textures: sh, next_id: 0 };
            let mut files = vec![];
            let t = glb::env_tres_files(&env, &shared, &crate::export::res_path(dir), &mut files);
            files.push((format!("{base}_env.tres"), t.into_bytes()));
            for (n, f) in &files {
                let p = dir.join(n);
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                std::fs::write(p, f).map_err(|e| format!("Export failed: {e}"))?;
            }
            Ok(format!("Wrote {} files to {}", files.len(), dir.display()))
        },
    );
}
