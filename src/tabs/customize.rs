use super::*;
use crate::{mascot, theme};
use eframe::egui::{self, vec2, Color32, RichText};

const GROUPS: [(&str, &str, &str); 4] = [
    ("Full body", "Home, start page, About, loading, errors, empty wall", ""),
    ("Expressions", "Toasts: happy, sad, surprised, thinking, working, sleeping, angry, wink", "expr_"),
    ("Screen states", "Empty library, no scene, empty output, build ok / failed, first run", "state_"),
    ("Chibi icons", "Tab icon, notification, busy, done, favourite, help", "chibi_"),
];

pub struct Customize { msg: String, target: Option<String> }
pub fn new() -> Box<dyn Tab> { Box::new(Customize { msg: String::new(), target: None }) }

fn group_of(key: &str) -> usize { if key.starts_with("expr_") { 1 } else if key.starts_with("state_") { 2 } else if key.starts_with("chibi_") { 3 } else { 0 } }
fn nice(key: &str) -> String { let k = key.trim_start_matches("expr_").trim_start_matches("state_").trim_start_matches("chibi_"); let mut c = k.replace('_', " "); if let Some(f) = c.get(0..1) { c = f.to_uppercase() + &c[1..]; } c }

impl Tab for Customize {
    fn id(&self) -> &'static str { "customize" }
    fn title(&self) -> &'static str { "CUSTOMIZE" }
    fn help(&self) -> &'static str { "Replace the mascot's pictures, hide the ones you do not want, and tune how Kiln looks and feels." }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(target) = self.target.clone() { if let Some(p) = fd::take("customize_pick") { self.msg = match mascot::set_custom(&target, &p) { Ok(()) => format!("{} replaced", nice(&target)), Err(e) => e }; self.target = None; } }
        let mut cfg = mascot::config(); let before = (cfg.on, cfg.talk, cfg.hidden.clone(), cfg.heat);
        let (opacity0, scale0, zoom0) = (cfg.opacity, cfg.scale, cfg.zoom);
        egui::Panel::left("customize_look").default_size(300.0).size_range(260.0..=380.0).frame(theme::card()).show_inside(ui, |ui| theme::fixed_panel(ui, |ui| {
            theme::section(ui, "Mascot");
            ui.checkbox(&mut cfg.on, "Show the mascot");
            ui.checkbox(&mut cfg.talk, "Speech bubbles and greetings");
            ui.add_space(6.0);
            egui::Grid::new("customize_sliders").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label("Opacity"); ui.add(theme::slider(&mut cfg.opacity, 0.2..=1.0).show_value(false)); ui.end_row();
                ui.label("Size"); ui.add(theme::slider(&mut cfg.scale, 0.5..=1.5).show_value(false)); ui.end_row();
            });
            theme::section(ui, "Kiln look");
            ui.checkbox(&mut cfg.heat, "Heat lines and embers in the background");
            egui::Grid::new("customize_look_grid").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| { ui.label("Interface size"); ui.add(theme::slider(&mut cfg.zoom, 0.8..=1.6).show_value(false)); ui.end_row(); });
            if theme::quiet_button(ui, "Reset the look", "Back to the default size and effects").clicked() { cfg.zoom = 1.0; cfg.heat = true; cfg.opacity = 1.0; cfg.scale = 1.0; }
            ui.add_space(10.0);
            ui.label(RichText::new("Pictures go in your data folder, so updates never overwrite them. Use transparent PNGs; the drawings are anchored flush to the bottom and right of their space.").size(11.5).color(theme::BONE3));
            if !self.msg.is_empty() { ui.add_space(8.0); ui.label(RichText::new(&self.msg).color(Color32::from_rgb(130, 196, 100))); }
        }));
        let changed = before != (cfg.on, cfg.talk, cfg.hidden.clone(), cfg.heat) || opacity0 != cfg.opacity || scale0 != cfg.scale || zoom0 != cfg.zoom;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let keys = mascot::keys();
                for (gi, (name, note, _)) in GROUPS.iter().enumerate() {
                    theme::section(ui, name); ui.label(RichText::new(*note).size(11.5).color(theme::BONE3)); ui.add_space(4.0);
                    for key in keys.iter().filter(|k| group_of(k) == gi) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 8.0, theme::INK0);
                            if let Some(tex) = mascot::texture(ui.ctx(), key) { let s = tex.size_vec2(); let k = (rect.width() / s.x).min(rect.height() / s.y); let r = egui::Rect::from_min_size(rect.right_bottom() - s * k, s * k); ui.painter().with_clip_rect(rect).image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE); }
                            ui.vertical(|ui| {
                                ui.add_space(4.0); ui.label(RichText::new(nice(key)).strong().color(theme::BONE));
                                ui.label(RichText::new(if mascot::has_custom(key) { "your picture" } else { "default picture" }).size(11.5).color(theme::BONE3));
                            });
                            ui.add_space(8.0);
                            let mut shown = !cfg.hidden.iter().any(|h| h == key);
                            if ui.checkbox(&mut shown, "Show").changed() { cfg.hidden.retain(|h| h != key); if !shown { cfg.hidden.push(key.to_string()); } }
                            if theme::quiet_button(ui, "Replace…", "Pick a PNG, JPG or WebP picture").clicked() { self.target = Some(key.to_string()); fd::pick("customize_pick", || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])); }
                            if mascot::has_custom(key) && theme::quiet_button(ui, "Reset", "Go back to the built-in picture").clicked() { mascot::reset(key); self.msg = format!("{} reset", nice(key)); }
                        });
                        ui.add_space(6.0);
                    }
                }
            });
        });
        let changed = changed || cfg.hidden != mascot::config().hidden || cfg.opacity != mascot::config().opacity;
        if changed { mascot::set_config(cfg); mascot::apply_look(ui.ctx()); }
    }
}
