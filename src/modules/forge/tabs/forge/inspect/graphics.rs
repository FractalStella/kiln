use super::*;
use eframe::egui::{Color32, RichText};
use std::collections::BTreeMap;

pub(super) const PRESETS: [(&str, &str, &str); 7] = [
    (
        "Low",
        "Old and built-in graphics",
        "Light on the graphics card: the compatibility renderer, no anti-aliasing, hard shadows, 3D drawn at 75% size and upscaled.",
    ),
    ("Medium", "Most computers", "The mobile renderer with 2x anti-aliasing, soft shadows and basic ambient occlusion."),
    (
        "High",
        "Gaming computers",
        "Forward+ with 4x anti-aliasing, FXAA, bigger shadow maps, ambient occlusion, reflections and occlusion culling.",
    ),
    (
        "Ultra",
        "Strong graphics cards",
        "Everything on: temporal anti-aliasing, 8x MSAA, 8K shadows, global illumination quality up, finest reflections.",
    ),
    (
        "Mobile",
        "Phones and tablets",
        "The mobile renderer tuned for bandwidth: no MSAA, small shadows, 3D at 80% size, compressed textures for phones.",
    ),
    ("Web", "Browsers", "The compatibility renderer (works everywhere), no heavy effects, 3D at 90% size."),
    (
        "Pixel art",
        "2D pixel games",
        "Sharp nearest-neighbour textures, pixel-snapped movement, the viewport stretch mode so every pixel stays square.",
    ),
];

/// (game.kgame setting as section/key, label, what it means, values per preset in the order of PRESETS; "" leaves the setting alone)
pub(super) const ROWS: &[(&str, &str, &str, [&str; 7])] = &[
    (
        "rendering/renderer/rendering_method",
        "Renderer",
        "forward_plus is the most capable, mobile is lighter, gl_compatibility runs everywhere. Needs an engine restart.",
        [
            "\"gl_compatibility\"",
            "\"mobile\"",
            "\"forward_plus\"",
            "\"forward_plus\"",
            "\"mobile\"",
            "\"gl_compatibility\"",
            "\"gl_compatibility\"",
        ],
    ),
    ("rendering/anti_aliasing/quality/msaa_3d", "3D anti-aliasing (MSAA)", "0 off, 1 2x, 2 4x, 3 8x", ["0", "1", "2", "3", "0", "0", ""]),
    ("rendering/anti_aliasing/quality/msaa_2d", "2D anti-aliasing (MSAA)", "0 off, 1 2x, 2 4x, 3 8x", ["0", "0", "1", "2", "0", "0", "0"]),
    ("rendering/anti_aliasing/quality/screen_space_aa", "Screen-space anti-aliasing", "0 off, 1 FXAA", ["0", "0", "1", "1", "0", "0", ""]),
    (
        "rendering/anti_aliasing/quality/use_taa",
        "Temporal anti-aliasing",
        "Smooth edges over time; can ghost on fast motion",
        ["false", "false", "false", "true", "false", "false", ""],
    ),
    (
        "rendering/anti_aliasing/quality/use_debanding",
        "Debanding",
        "Hides stripes in dark gradients",
        ["false", "false", "true", "true", "false", "false", ""],
    ),
    ("rendering/scaling_3d/mode", "3D upscaling", "0 bilinear, 1 FSR 1.0, 2 FSR 2.2", ["1", "0", "0", "0", "0", "0", ""]),
    (
        "rendering/scaling_3d/scale",
        "3D resolution scale",
        "Below 1 draws 3D smaller and upscales it",
        ["0.75", "1.0", "1.0", "1.0", "0.8", "0.9", ""],
    ),
    (
        "rendering/lights_and_shadows/directional_shadow/size",
        "Sun shadow size",
        "Pixels of the sun's shadow map",
        ["1024", "2048", "4096", "8192", "1024", "1024", ""],
    ),
    (
        "rendering/lights_and_shadows/directional_shadow/soft_shadow_filter_quality",
        "Sun shadow softness",
        "0 hard ... 5 softest",
        ["0", "2", "3", "4", "1", "0", ""],
    ),
    (
        "rendering/lights_and_shadows/positional_shadow/atlas_size",
        "Lamp shadow size",
        "Pixels of the lamp shadow atlas",
        ["1024", "2048", "4096", "8192", "1024", "1024", ""],
    ),
    (
        "rendering/lights_and_shadows/positional_shadow/soft_shadow_filter_quality",
        "Lamp shadow softness",
        "0 hard ... 5 softest",
        ["0", "2", "3", "4", "1", "0", ""],
    ),
    (
        "rendering/environment/ssao/quality",
        "Ambient occlusion",
        "0 very low ... 4 ultra (turn it on in the WorldEnvironment)",
        ["0", "1", "2", "3", "0", "0", ""],
    ),
    (
        "rendering/environment/ssao/half_size",
        "Ambient occlusion at half size",
        "Faster, slightly blurrier",
        ["true", "true", "true", "false", "true", "true", ""],
    ),
    ("rendering/environment/ssil/quality", "Indirect light (SSIL)", "0 very low ... 4 ultra", ["0", "0", "1", "2", "0", "0", ""]),
    ("rendering/environment/ssr/roughness_quality", "Reflections", "0 disabled ... 3 high", ["0", "1", "2", "3", "0", "0", ""]),
    (
        "rendering/environment/subsurface_scattering/subsurface_scattering_quality",
        "Skin and wax light",
        "0 disabled ... 3 high",
        ["0", "1", "2", "3", "0", "0", ""],
    ),
    (
        "rendering/environment/volumetric_fog/volume_size",
        "Fog detail",
        "Size of the volumetric fog grid",
        ["32", "64", "64", "128", "32", "32", ""],
    ),
    (
        "rendering/environment/volumetric_fog/volume_depth",
        "Fog depth slices",
        "Slices of the volumetric fog grid",
        ["32", "64", "64", "128", "32", "32", ""],
    ),
    (
        "rendering/global_illumination/sdfgi/probe_ray_count",
        "Global illumination rays",
        "0 8 rays ... 5 96 rays (SDFGI)",
        ["0", "1", "2", "3", "0", "0", ""],
    ),
    (
        "rendering/global_illumination/gi/use_half_resolution",
        "Global illumination at half size",
        "Faster, slightly blurrier",
        ["true", "true", "false", "false", "true", "true", ""],
    ),
    ("rendering/global_illumination/voxel_gi/quality", "VoxelGI quality", "0 low, 1 high", ["0", "0", "1", "1", "0", "0", ""]),
    (
        "rendering/textures/default_filters/anisotropic_filtering_level",
        "Texture sharpness at angles",
        "0 off, 1 2x, 2 4x, 3 8x, 4 16x",
        ["1", "2", "3", "4", "1", "1", "0"],
    ),
    (
        "rendering/mesh_lod/lod_change/threshold_pixels",
        "Level of detail distance",
        "Smaller keeps detail further away",
        ["4.0", "2.0", "1.0", "0.5", "4.0", "4.0", ""],
    ),
    (
        "rendering/occlusion_culling/use_occlusion_culling",
        "Occlusion culling",
        "Skips objects hidden behind others (needs occluders)",
        ["false", "false", "true", "true", "false", "false", ""],
    ),
    (
        "rendering/textures/vram_compression/import_etc2_astc",
        "Phone texture compression",
        "Needed for exports to phones and some browsers",
        ["", "", "", "", "true", "true", ""],
    ),
    (
        "rendering/textures/canvas_textures/default_texture_filter",
        "2D texture filter",
        "0 nearest (sharp pixels), 1 linear (smooth)",
        ["", "", "", "", "", "", "0"],
    ),
    (
        "rendering/2d/snap/snap_2d_transforms_to_pixel",
        "Snap 2D movement to pixels",
        "Keeps pixel art from shimmering",
        ["", "", "", "", "", "", "true"],
    ),
    ("rendering/2d/snap/snap_2d_vertices_to_pixel", "Snap 2D shapes to pixels", "", ["", "", "", "", "", "", "true"]),
    (
        "display/window/stretch/mode",
        "Window stretch",
        "viewport keeps pixel art crisp at any window size",
        ["", "", "", "", "", "", "\"viewport\""],
    ),
];

fn section_key(full: &str) -> (&str, &str) {
    full.split_once('/').unwrap_or(("", full))
}

pub(super) fn read_current(project: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).unwrap_or_default();
    let mut out = BTreeMap::new();
    for (full, ..) in ROWS {
        let (sec, key) = section_key(full);
        if let Some(v) = super::refs::ini_get(&text, sec, key) {
            out.insert(full.to_string(), v.trim().to_string());
        }
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().trim_matches('"'), b.trim().trim_matches('"'));
    a == b || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(x, y)| (x - y).abs() < 1e-6)
}

/// How many of a preset's settings the project already has, as a share of the settings the preset sets.
pub(super) fn match_share(current: &BTreeMap<String, String>, preset: usize) -> f32 {
    let (mut set, mut hit) = (0, 0);
    for (full, _, _, values) in ROWS {
        let want = values[preset];
        if want.is_empty() {
            continue;
        }
        set += 1;
        if current.get(*full).is_some_and(|c| same(c, want)) {
            hit += 1;
        }
    }
    if set == 0 { 0.0 } else { hit as f32 / set as f32 }
}

pub(super) fn detect(project: &Path) -> Option<(usize, f32)> {
    let cur = read_current(project);
    let mut best: Option<(usize, f32)> = None;
    for i in 0..PRESETS.len() {
        let s = match_share(&cur, i);
        if s > best.map_or(0.0, |b| b.1) {
            best = Some((i, s));
        }
    }
    best.filter(|b| b.1 >= 0.85)
}

/// Scene look switches KilnQuality (Kiln's engine) sets on every WorldEnvironment (not project settings):
/// Low, Medium, High, Ultra, Mobile, Web, Pixel art.
pub(super) const ENV_ROWS: &[(&str, &str, [bool; 7])] = &[
    ("kiln/env/ssao", "Ambient occlusion", [false, true, true, true, false, false, false]),
    ("kiln/env/glow", "Glow", [false, true, true, true, true, false, false]),
    ("kiln/env/ssr", "Screen-space reflections", [false, false, true, true, false, false, false]),
    ("kiln/env/ssil", "Indirect light (SSIL)", [false, false, false, true, false, false, false]),
    ("kiln/env/sdfgi", "Global illumination (SDFGI)", [false, false, false, true, false, false, false]),
    ("kiln/env/volumetric_fog", "Volumetric fog", [false, false, true, true, false, false, false]),
];

pub(super) static PREVIEW_REQUEST: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

pub(super) fn preset_settings(preset: usize) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for (full, _, _, values) in ROWS {
        if !values[preset].is_empty() {
            m.insert(full.to_string(), serde_json::Value::String(values[preset].trim_matches('"').to_string()));
        }
    }
    for (key, _, on) in ENV_ROWS {
        m.insert(key.to_string(), serde_json::Value::String(on[preset].to_string()));
    }
    serde_json::Value::Object(m)
}

pub(super) fn apply(project: &Path, preset: usize) -> anyhow::Result<usize> {
    let f = project.join(crate::project::godot::GAME_FILE);
    let mut text = std::fs::read_to_string(&f)?;
    let mut n = 0;
    for (full, _, _, values) in ROWS {
        let v = values[preset];
        if v.is_empty() {
            continue;
        }
        let (sec, key) = section_key(full);
        let new = super::refs::ini_set(&text, sec, key, v);
        if new != text {
            n += 1;
            text = new;
        }
    }
    crate::util::files::save_file(&f, text)?;
    write_presets(project)?;
    Ok(n)
}

/// kiln/graphics.tres: every preset's settings as a KilnGraphicsPresets resource, read by Kiln's engine
/// (KilnQuality, godot/patches/module) so players can pick a quality in the game.
pub(super) fn write_presets(project: &Path) -> anyhow::Result<()> {
    use crate::project::tres::text;
    let mut presets = vec![];
    for (i, (name, ..)) in PRESETS.iter().enumerate() {
        let mut pairs = vec![];
        for (full, _, _, values) in ROWS {
            if !values[i].is_empty() {
                pairs.push(format!("{}: {}", text(full), text(values[i].trim_matches('"'))));
            }
        }
        for (key, _, on) in ENV_ROWS {
            pairs.push(format!("{}: {}", text(key), text(&on[i].to_string())));
        }
        presets.push(format!("{}: {{{}}}", text(name), pairs.join(", ")));
    }
    let order: Vec<String> = PRESETS.iter().map(|p| text(p.0)).collect();
    let body = format!(
        "[gd_resource type=\"KilnGraphicsPresets\" format=3]\n\n[resource]\npresets = {{{}}}\norder = PackedStringArray({})\n",
        presets.join(", "),
        order.join(", ")
    );
    let _ = std::fs::create_dir_all(project.join("kiln"));
    crate::util::files::save_file(project.join("kiln").join("graphics.tres"), body).map_err(anyhow::Error::from)
}

#[derive(Clone, Debug, Default)]
pub(super) struct GfxUi {
    pub pick: Option<usize>,
    pub msg: String,
    pub inited: bool,
}

const LOOK: [(&str, Color32, usize); 7] = [
    ("chip", theme::INFO, 2),
    ("bolt", theme::SUCCESS, 4),
    ("flame", theme::ACCENT, 6),
    ("crown", theme::DECORATION, 8),
    ("phone", theme::INFO, 3),
    ("globe", theme::INFO, 2),
    ("pixels", theme::ACCENT_FILL, 1),
];

pub(super) fn ui(ui: &mut egui::Ui, st: &mut GfxUi, proj: &Path) {
    use crate::forge_ui as f;
    use crate::theme::Tone;
    use crate::theme::kit::Tile;
    if !st.inited {
        st.inited = true;
    }
    let cur = read_current(proj);
    let detected = detect(proj);
    crate::theme::kit::section_card(ui, "Graphics", "How good the game looks, and how hard it works the graphics card", "gauge", |ui| {
        ui.horizontal(|ui| match detected {
            Some((i, s)) => {
                crate::theme::kit::chip(ui, &format!("Looks like {}", PRESETS[i].0), Tone::Moss);
                crate::ui::tip::titled(
                    ui.label(
                        RichText::new(format!("{:.0}% of its settings match", s * 100.0))
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    ),
                    "Current preset",
                    "A preset is named when 85% of its settings match.",
                );
            }
            None => {
                crate::theme::kit::chip(ui, "Custom mix", Tone::Plain);
                ui.label(
                    RichText::new("This project uses its own combination of settings")
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                );
            }
        });
        ui.add_space(6.0);
        let items: Vec<Tile> = PRESETS
            .iter()
            .enumerate()
            .map(|(i, (name, who, desc))| Tile { title: name, about: who, icon: LOOK[i].0, ink: LOOK[i].1, tip: desc })
            .collect();
        if let Some(i) = crate::theme::kit::tiles(ui, 230.0, &items, st.pick) {
            st.pick = Some(i);
        }
    });
    let Some(p) = st.pick else {
        crate::theme::note(ui, Tone::Plain, "Picking a preset shows its changes first.");
        if !st.msg.is_empty() {
            crate::theme::note(ui, Tone::Moss, &st.msg);
        }
        return;
    };
    let changing = ROWS.iter().filter(|(full, _, _, v)| !v[p].is_empty() && !cur.get(*full).is_some_and(|c| same(c, v[p]))).count();
    crate::theme::kit::section_card(ui, &format!("{}: what changes", PRESETS[p].0), PRESETS[p].2, LOOK[p].0, |ui| {
        ui.horizontal(|ui| {
            f::heat_meter(ui, LOOK[p].2, 8, "Cost to the graphics card", "How hard this preset works the machine, from 1 (light) to 8 (everything on). Pick a lower one if the game stutters on weaker computers.");
            ui.label(RichText::new("GPU cost").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            ui.add_space(8.0);
            if changing == 0 { crate::theme::kit::chip(ui, "Already in use", Tone::Moss); } else { crate::theme::kit::chip(ui, &format!("{changing} setting{} change", if changing == 1 { "" } else { "s" }), Tone::Gold); }
        });
        ui.add_space(6.0);
        egui::Frame::NONE.fill(theme::BACKGROUND).corner_radius(8).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("gfx_rows").max_height((ui.available_height() - 170.0).clamp(180.0, 480.0)).show(
                ui,
                |ui| {
                    for (full, label, tip, values) in ROWS {
                        if values[p].is_empty() {
                            continue;
                        }
                        let now = cur.get(*full).cloned();
                        let diff = !now.as_deref().is_some_and(|c| same(c, values[p]));
                        ui.horizontal(|ui| {
                            let l = crate::theme::kit::row_label(ui, label, 230.0);
                            if !tip.is_empty() {
                                crate::ui::tip::titled(l, label, tip);
                            }
                            crate::theme::kit::shown_value(ui, now.as_deref().map(|n| n.trim_matches('"')).unwrap_or("default"), false);
                            theme::glyph(
                                ui.painter(),
                                "right",
                                ui.cursor().left_center() + egui::vec2(6.0, 0.0),
                                if diff { theme::ACCENT } else { theme::TEXT_MUTED },
                            );
                            ui.add_space(14.0);
                            crate::theme::kit::shown_value(ui, values[p].trim_matches('"'), diff);
                        });
                    }
                    for (_, label, on) in ENV_ROWS {
                        ui.horizontal(|ui| {
                            crate::theme::kit::row_label(ui, label, 230.0);
                            crate::theme::kit::shown_value(ui, "scene's choice", false);
                            ui.add_space(20.0);
                            crate::theme::kit::shown_value(ui, if on[p] { "scene's choice" } else { "off in the game" }, !on[p]);
                        });
                    }
                },
            );
        });
        ui.add_space(8.0);
        if matches!(PRESETS[p].0, "Low" | "Web" | "Pixel art") {
            crate::theme::note(
                ui,
                Tone::Gold,
                "The compatibility renderer has no SDFGI, volumetric fog, ambient occlusion or screen-space reflections, so those settings are ignored there.",
            );
        }
        if ROWS
            .iter()
            .any(|r| r.0 == "rendering/renderer/rendering_method" && !r.3[p].is_empty() && !cur.get(r.0).is_some_and(|c| same(c, r.3[p])))
        {
            crate::theme::note(ui, Tone::Teal, "The renderer changes on the next start of the engine: use Shut down, then Start.");
        }
        crate::theme::note(
            ui,
            Tone::Teal,
            "Players can pick a preset in the game: Kiln's engine reads kiln/graphics.tres (KilnQuality.apply(\"High\") from your settings screen) and remembers the choice.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if crate::theme::btn_any(ui, format!("Preview {} in the scene view", PRESETS[p].0))
                .on_hover_text(
                    "Shows anti-aliasing, 3D scale and scene effects of this preset in the scene view without changing the project",
                )
                .clicked()
            {
                if let Ok(mut r) = PREVIEW_REQUEST.lock() {
                    *r = Some(preset_settings(p));
                }
            }
            if crate::theme::btn(ui, "End preview").clicked() {
                if let Ok(mut r) = PREVIEW_REQUEST.lock() {
                    *r = Some(serde_json::Value::Null);
                }
            }
        });
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "", &format!("Apply {}", PRESETS[p].0), "Writes these settings into game.kgame").clicked() {
                st.msg = match apply(proj, p) {
                    Ok(n) => format!("{n} setting(s) written to game.kgame."),
                    Err(e) => format!("{e:#}"),
                };
            }
            if theme::quiet_button(ui, "Choose another", "Go back to the presets").clicked() {
                st.pick = None;
            }
        });
        if !st.msg.is_empty() {
            ui.add_space(6.0);
            crate::theme::note(ui, Tone::Moss, &st.msg);
        }
    });
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/graphics/tests.rs"]
mod tests;
