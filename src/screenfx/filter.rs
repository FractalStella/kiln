//! View filters: a whole-picture look (Manga, cel shading, pixel art, CRT, VHS, film...) picked from a short list and run over a finished frame.
//! The 3D viewports (Build / Animate / World) apply it after rendering; Rig 2D adds it as a top effect layer. Same templates as Screen FX.
use super::{lib, ui::{stack_editor, NoAnim}, FxStack};
use eframe::egui;

/// (label, template ids layered in order, one-line description)
pub const FILTERS: &[(&str, &[&str], &str)] = &[
    ("Manga", &["manga"], "Black-and-white ink: outlines, screentone dots, hatching"),
    ("Manga + colour", &["manga"], "Manga linework and tones over the original colours"),
    ("Cel / posterized", &["posterize", "outline"], "Flat colour bands with an outline"),
    ("Pixel art", &["pixelate", "posterize"], "Big pixels and a reduced palette"),
    ("Retro CRT", &["crt"], "Scanlines, curvature, glow"),
    ("VHS tape", &["vhs"], "Wobble, colour bleed, noise"),
    ("Film", &["grade", "grain", "vignette"], "Graded colour, grain and a vignette"),
    ("Dreamy glow", &["bloom", "vignette"], "Soft bloom and darkened edges"),
    ("Glitch", &["glitch"], "RGB split and broken lines"),
];
pub fn make(label: &str) -> Option<FxStack> {
    let (_, tpls, _) = FILTERS.iter().find(|f| f.0 == label)?; let mut s = FxStack::new(label);
    for t in tpls.iter() { if lib::find(t).is_some() { s.add(t); } }
    if label == "Manga + colour" { if let Some(it) = s.items.first_mut() { it.params.insert("color".into(), 0.85); } }
    Some(s)
}
/// Filter picker + its settings. Returns true when the filter changed. The "on" toggle switches every effect of the stack (Rig 2D).
pub fn filter_ui(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>) -> bool { filter_ui_ex(ui, salt, filter, None) }
/// 3D viewports: same picker with a stack-level enable `on` (the effects keep their own on/off) and the preview-only note.
pub fn filter_ui_on(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, on: &mut bool) -> bool { filter_ui_ex(ui, salt, filter, Some(on)) }
fn filter_ui_ex(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, mut stack_on: Option<&mut bool>) -> bool {
    let mut changed = false; let cur = filter.as_ref().map_or("None".to_string(), |f| f.name.clone());
    // a flat list, not a ComboBox: these menus open inside popups, and a dropdown inside a popup closes it
    ui.label(egui::RichText::new("Filter").small().strong());
    if stack_on.is_some() { ui.weak("Preview only (not exported). To use it in your game, add it in SHADERS > Screen FX and export the Godot shader."); }
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(filter.is_none(), "None").clicked() && filter.is_some() { *filter = None; changed = true; }
        for (l, _, d) in FILTERS { if ui.selectable_label(cur == *l, *l).on_hover_text(*d).clicked() && cur != *l { *filter = make(l); if let Some(o) = stack_on.as_deref_mut() { *o = true; } changed = true; } }
    });
    if let Some(f) = filter.as_mut() { match stack_on.as_deref_mut() {
        Some(o) => { if ui.checkbox(o, "on").on_hover_text("Turn the whole filter off / on (its effects keep their settings)").changed() { changed = true; } }
        None => { let mut on = f.any_active(); if ui.checkbox(&mut on, "on").changed() { for it in f.items.iter_mut() { it.on = on; } changed = true; } } } }
    if let Some(f) = filter.as_mut() { egui::CollapsingHeader::new("filter settings").id_salt(("vfilter_set", salt)).show(ui, |ui| { let mut sl = None; let (c, _) = stack_editor(ui, f, salt, &mut NoAnim, &mut sl); changed |= c;
        ui.menu_button("+ add another effect", |ui| { if super::ui::add_menu(ui, f).is_some() { changed = true; } }); }); }
    changed
}
/// Does the filter change over time (needs continuous repaints)?
pub fn animates(f: &Option<FxStack>) -> bool { f.as_ref().is_some_and(|s| s.items.iter().any(|i| i.active() && i.template().is_some_and(|t| t.code.contains("TIME")))) }
