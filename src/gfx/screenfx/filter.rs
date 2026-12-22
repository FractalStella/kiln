use super::{
    FxStack, lib,
    ui::{NoAnim, stack_editor},
};
use eframe::egui;

pub const FILTERS: &[(&str, &[&str], &str)] = &[
    ("Manga", &["manga"], "Black-and-white ink: outlines, screentone dots, hatching"),
    ("Manga + color", &["manga"], "Manga linework and tones over the original colors"),
    ("Cel / posterized", &["posterize", "outline"], "Flat color bands with an outline"),
    ("Pixel art", &["pixelate", "posterize"], "Big pixels and a reduced palette"),
    ("Retro CRT", &["crt"], "Scanlines, curvature, glow"),
    ("VHS tape", &["vhs"], "Wobble, color bleed, noise"),
    ("Film", &["grade", "grain", "vignette"], "Graded color, grain and a vignette"),
    ("Dreamy glow", &["bloom", "vignette"], "Soft bloom and darkened edges"),
    ("Glitch", &["glitch"], "RGB split and broken lines"),
];
pub fn make(label: &str) -> Option<FxStack> {
    let (_, tpls, _) = FILTERS.iter().find(|f| f.0 == label)?;
    let mut s = FxStack::new(label);
    for t in tpls.iter() {
        if lib::find(t).is_some() {
            s.add(t);
        }
    }
    if label == "Manga + color" {
        if let Some(it) = s.items.first_mut() {
            it.params.insert("color".into(), 0.85);
        }
    }
    Some(s)
}
pub fn filter_ui(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>) -> bool {
    filter_ui_ex(ui, salt, filter, None)
}
pub fn filter_ui_on(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, on: &mut bool) -> bool {
    filter_ui_ex(ui, salt, filter, Some(on))
}
fn filter_ui_ex(ui: &mut egui::Ui, salt: &str, filter: &mut Option<FxStack>, mut stack_on: Option<&mut bool>) -> bool {
    let mut changed = false;
    let cur = filter.as_ref().map_or("None".to_string(), |f| f.name.clone());
    ui.label(egui::RichText::new("Filter").small().strong());
    if stack_on.is_some() {
        ui.weak(if crate::suite::reachable("shaders") {
            "Preview only (not exported). To use it in your game, add it in Shaders > Screen FX and export the Godot shader."
        } else {
            "Preview only (not exported)."
        });
    }
    ui.horizontal_wrapped(|ui| {
        if crate::theme::kit::selectable_label(ui, filter.is_none(), "None").clicked() && filter.is_some() {
            *filter = None;
            changed = true;
        }
        for (l, _, d) in FILTERS {
            if crate::theme::kit::selectable_label(ui, cur == *l, *l).on_hover_text(*d).clicked() && cur != *l {
                *filter = make(l);
                if let Some(o) = stack_on.as_deref_mut() {
                    *o = true;
                }
                changed = true;
            }
        }
    });
    if let Some(f) = filter.as_mut() {
        match stack_on.as_deref_mut() {
            Some(o) => {
                if crate::theme::kit::checkbox(ui, o, "on")
                    .on_hover_text("Turn the whole filter off / on (its effects keep their settings)")
                    .changed()
                {
                    changed = true;
                }
            }
            None => {
                let mut on = f.any_active();
                if crate::theme::kit::checkbox(ui, &mut on, "on").changed() {
                    for it in f.items.iter_mut() {
                        it.on = on;
                    }
                    changed = true;
                }
            }
        }
    }
    if let Some(f) = filter.as_mut() {
        crate::theme::kit::Fold::new("filter settings").id_salt(("vfilter_set", salt)).show(ui, |ui| {
            let mut sl = None;
            let (c, _) = stack_editor(ui, f, salt, &mut NoAnim, &mut sl);
            changed |= c;
            crate::theme::kit::menu_button(ui, "+ add another effect", |ui| {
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
