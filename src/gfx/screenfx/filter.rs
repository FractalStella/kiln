use super::{
    FxStack, lib,
    ui::{NoAnim, stack_editor},
};
use crate::gpu::{Gpu, GpuTex};
use crate::theme::{self, look, size};
use crate::ui::list_view::{self, ListMode};
use eframe::{egui, egui_wgpu, wgpu};

/// A ready-made look.
pub struct Look {
    /// What files keep: never change it.
    pub id: &'static str,
    pub name: &'static str,
    pub templates: &'static [&'static str],
    about: &'static str,
}

const fn named(id: &'static str, name: &'static str, templates: &'static [&'static str], about: &'static str) -> Look {
    Look { id, name, templates, about }
}

const MANGA_COLOUR: &str = "Manga + colour";

pub const FILTERS: &[Look] = &[
    named("Manga", "Manga", &["manga"], "Black-and-white ink: outlines, screentone dots, hatching"),
    named(MANGA_COLOUR, "Manga in colour", &["manga"], "Manga linework and tones over the original colours"),
    named("Cel / posterised", "Cel", &["posterize", "outline"], "Flat colour bands with an outline"),
    named("Pixel art", "Pixel art", &["pixelate", "posterize"], "Big pixels and a reduced palette"),
    named("Retro CRT", "Old screen", &["crt"], "Scanlines, curvature, glow"),
    named("VHS tape", "Video tape", &["vhs"], "Wobble, colour bleed, noise"),
    named("Film", "Film", &["grade", "grain", "vignette"], "Graded colour, grain and a vignette"),
    named("Dreamy glow", "Dreamy glow", &["bloom", "vignette"], "Soft bloom and darkened edges"),
    named("Glitch", "Glitch", &["glitch"], "Split colours and broken lines"),
];
const NONE_ABOUT: &str = "The picture as it is";

/// A picture of every look on the demo scene, the plain scene first.
pub struct Previews {
    rs: egui_wgpu::RenderState,
    ids: Vec<egui::TextureId>,
}

/// The size of a preview picture: twice a tile's preview, so it stays sharp on a dense screen.
const PREVIEW: (u32, u32) = (448, 88);

impl Previews {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let (w, h) = PREVIEW;
        let scene = GpuTex::rgba8(gpu, w, h, &super::demo_scene(w, h));
        let mut fx = super::render::FxRenderer::new(gpu);
        let plain = std::iter::once(FxStack::default());
        let ids = plain.chain(FILTERS.iter().filter_map(|l| make(l.id))).map(|stack| {
            let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("look-preview"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = out.create_view(&Default::default());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let mid = fx.slot(w, h, 2);
            fx.record(&mut enc, &stack, &scene.view, (w, h), 0.0, &mid, true, false);
            fx.present(&mut enc, &mid, &view, [0.0; 3], false);
            gpu.queue.submit([enc.finish()]);
            rs.renderer.write().register_native_texture(&gpu.device, &view, wgpu::FilterMode::Linear)
        });
        Self { ids: ids.collect(), rs: rs.clone() }
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        let mut r = self.rs.renderer.write();
        for id in &self.ids {
            r.free_texture(id);
        }
    }
}

/// The looks as tiles with their pictures; returns the one that was clicked (0 is none, then `FILTERS`).
fn tiles(ui: &mut egui::Ui, previews: &Previews, picked: Option<usize>) -> Option<usize> {
    let gap = size::GAP_M;
    let mode = ListMode::Tiles;
    let list_view::Cells { cols, cell } = list_view::cells(mode, ui.available_width(), gap);
    let names: Vec<(&str, &str)> = std::iter::once(("None", NONE_ABOUT)).chain(FILTERS.iter().map(|l| (l.name, l.about))).collect();
    let mut hit = None;
    for (row, line) in names.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (col, (name, about)) in line.iter().enumerate() {
                let i = row * cols + col;
                let on = picked == Some(i);
                let (rect, resp) = theme::kit::hand_drawn_selected(ui, cell, egui::Sense::click(), name, on);
                let p = ui.painter();
                list_view::ground(p, mode, rect, look::State::of(&resp, on));
                let at = list_view::parts(mode, rect);
                if let (Some(well), Some(id)) = (at.preview, previews.ids.get(i)) {
                    // As wide as the tile: the ends of the scene are cut, never squeezed.
                    let cut = ((1.0 - well.width() / well.height() * PREVIEW.1 as f32 / PREVIEW.0 as f32) / 2.0).max(0.0);
                    let uv = egui::Rect::from_min_max(egui::pos2(cut, 0.0), egui::pos2(1.0 - cut, 1.0));
                    p.image(*id, well, uv, theme::NO_TINT);
                }
                let font = egui::FontId::proportional(theme::text::BODY);
                p.text(at.name_at, egui::Align2::LEFT_CENTER, name, font, theme::TEXT);
                theme::focus_ring(ui, &resp);
                if resp.on_hover_text(*about).clicked() {
                    hit = Some(i);
                }
            }
        });
    }
    hit
}

pub fn make(id: &str) -> Option<FxStack> {
    let look = FILTERS.iter().find(|f| f.id == id)?;
    let mut s = FxStack::new(id);
    for t in look.templates {
        if lib::find(t).is_some() {
            s.add(t);
        }
    }
    if id == MANGA_COLOUR {
        if let Some(it) = s.items.first_mut() {
            it.params.insert("color".into(), 0.85);
        }
    }
    Some(s)
}
/// The looks with a picture each, and the settings of the one in use.
pub fn filter_ui(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, previews: &Previews) -> bool {
    let picked = match filter.as_ref() {
        None => Some(0),
        Some(f) => FILTERS.iter().position(|l| l.id == f.name).map(|i| i + 1),
    };
    let hit = tiles(ui, previews, picked).filter(|i| picked != Some(*i));
    if let Some(i) = hit {
        *filter = i.checked_sub(1).and_then(|i| make(FILTERS[i].id));
    }
    settings_ui(ui, salt, filter, None) || hit.is_some()
}

/// The looks by name, for a view that can also switch its look off without losing it.
pub fn filter_ui_on(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, on: &mut bool) -> bool {
    let mut changed = false;
    let cur = filter.as_ref().map(|f| f.name.clone());
    ui.label(egui::RichText::new("Filter").small().strong());
    ui.weak(if crate::suite::reachable("shaders") {
        "Preview only (not exported). To use it in your game, add it in Shaders > Screen FX and export the Godot shader."
    } else {
        "Preview only (not exported)."
    });
    ui.horizontal_wrapped(|ui| {
        if theme::kit::selectable_label(ui, cur.is_none(), "None").on_hover_text(NONE_ABOUT).clicked() && cur.is_some() {
            *filter = None;
            changed = true;
        }
        for l in FILTERS {
            let picked = cur.as_deref() == Some(l.id);
            if theme::kit::selectable_label(ui, picked, l.name).on_hover_text(l.about).clicked() && !picked {
                *filter = make(l.id);
                *on = true;
                changed = true;
            }
        }
    });
    settings_ui(ui, salt, filter, Some(on)) || changed
}

/// The switch and the settings of the look in use.
fn settings_ui(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, mut stack_on: Option<&mut bool>) -> bool {
    let mut changed = false;
    if let Some(f) = filter.as_mut() {
        match stack_on.as_deref_mut() {
            Some(o) => {
                if crate::theme::kit::checkbox(ui, o, "On")
                    .on_hover_text("Turn the whole filter off / on (its effects keep their settings)")
                    .changed()
                {
                    changed = true;
                }
            }
            None => {
                let mut on = f.any_active();
                if crate::theme::kit::checkbox(ui, &mut on, "On").changed() {
                    for it in f.items.iter_mut() {
                        it.on = on;
                    }
                    changed = true;
                }
            }
        }
    }
    if let Some(f) = filter.as_mut() {
        crate::theme::kit::Fold::new("Settings").id_salt(("vfilter_set", salt)).show(ui, |ui| {
            let mut sl = None;
            let (c, _) = stack_editor(ui, f, salt, &mut NoAnim, &mut sl);
            changed |= c;
            crate::theme::kit::menu_button(ui, "Add another effect", |ui| {
                if super::ui::add_menu(ui, f).is_some() {
                    changed = true;
                }
            });
        });
    }
    changed
}
pub fn animates(f: &Option<FxStack>) -> bool {
    f.as_ref().is_some_and(|s| s.items.iter().any(|i| i.active() && i.template().is_some_and(|t| t.code.contains("TIME"))))
}
