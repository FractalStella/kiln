use super::*;
use crate::{theme, wallpaper};
use eframe::egui::{self, vec2, Color32, RichText};

pub struct Customize { msg: String, target: Option<String> }
pub fn new() -> Box<dyn Tab> { Box::new(Customize { msg: String::new(), target: None }) }

impl Tab for Customize {
    fn id(&self) -> &'static str { "customize" }
    fn title(&self) -> &'static str { "CUSTOMIZE" }
    fn help(&self) -> &'static str { "Choose wallpapers for Kiln's screens and tune how Kiln looks." }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(target) = self.target.clone() { if let Some(p) = fd::take("customize_pick") { self.msg = match wallpaper::set(&target, &p) { Ok(()) => "Wallpaper set".to_string(), Err(e) => e }; self.target = None; } }
        let mut cfg = wallpaper::config(); let before = cfg.clone();
        egui::Panel::left("customize_look").default_size(300.0).size_range(260.0..=380.0).frame(theme::card()).show_inside(ui, |ui| theme::fixed_panel(ui, |ui| {
            use crate::forge_ui::{self as f, Tone};
            f::slab(ui, "Wallpaper", "A picture behind the screens", "layers", |ui| {
                f::toggle(ui, &mut cfg.on, "Show wallpapers", "Turns every wallpaper on or off at once.");
                f::field(ui, "Opacity", "How strongly the picture shows through the interface.", |ui| { ui.add(theme::slider(&mut cfg.builtin_opacity, 0.02..=0.6).show_value(false)); });
            });
            f::slab(ui, "Speed", "How sharp the scene views are", "gauge", |ui| {
                ui.label(RichText::new("Scene view").font(egui::FontId::new(12.5, theme::medium())).color(theme::BONE2));
                theme::segmented(ui, &mut cfg.view_quality, &[(0u8, "Fast", "Fewest pixels and softer while you move: best on slow computers"), (1u8, "Balanced", "Full detail, softer only while moving if your computer cannot keep up"), (2u8, "Sharp", "Every pixel, always, even while moving")]);
            });
            f::slab(ui, "Kiln look", "Size and effects", "flame", |ui| {
                f::toggle(ui, &mut cfg.heat, "Heat lines and embers", "The moving glow in the background of Kiln.");
                f::field(ui, "Interface size", "Makes everything in Kiln bigger or smaller.", |ui| { ui.add(theme::slider(&mut cfg.zoom, 0.8..=1.6).show_value(false)); });
                if theme::quiet_button(ui, "Reset the look", "Back to the default size, effects and opacity").clicked() { let keep = cfg.hidden.clone(); cfg = wallpaper::Config::default(); cfg.hidden = keep; }
            });
            f::callout(ui, Tone::Teal, "A wallpaper fills the whole screen behind the interface and sits on top of the moving heat background. Use a large picture; it is cropped to fit. Pictures live in your data folder, so updates never overwrite them.");
            if !self.msg.is_empty() { f::callout(ui, Tone::Moss, &self.msg.clone()); }
        }));
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                crate::forge_ui::slab(ui, "Built-in backgrounds", "Pictures that come with Kiln. Pick one and it stays on; a picture you set for a screen below wins over it", "layers", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                        let mut choices: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
                        choices.extend(wallpaper::BUILTIN.iter().map(|b| (b.0.to_string(), b.1.to_string())));
                        for (id, name) in choices {
                            let on: bool = cfg.builtin == id;
                            let (rect, response) = ui.allocate_exact_size(vec2(240.0, 135.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, 4.0, theme::INK0);
                            if id.is_empty() { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Plain background", egui::FontId::proportional(13.0), theme::BONE3); }
                            else if let Some(tex) = wallpaper::builtin_texture(ui.ctx(), &id) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), Color32::WHITE); }
                            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::EMBER_HI } else { Color32::from_black_alpha(160) }), egui::StrokeKind::Inside);
                            ui.painter().text(rect.left_bottom() + vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, if on { format!("{name}  ✓") } else { name }, egui::FontId::proportional(12.5), Color32::WHITE);
                            if response.on_hover_text("Click to use this one everywhere that has no picture of its own").clicked() { cfg.builtin = id; }
                        }
                    });
                    crate::forge_ui::field(ui, "Strength", "How strongly the picture shows through the interface.", |ui| { ui.add(theme::slider(&mut cfg.opacity, 0.05..=1.0).show_value(false)); });
                });
                for (key, note) in wallpaper::SLOTS {
                    crate::forge_ui::slab(ui, note, if wallpaper::has(key) { "A picture is set" } else { "No picture yet" }, "layers", |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (rect, _) = ui.allocate_exact_size(vec2(240.0, 135.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 10.0, theme::INK0);
                            ui.painter().rect_stroke(rect, 10.0, egui::Stroke::new(1.0, Color32::from_black_alpha(160)), egui::StrokeKind::Inside);
                            if let Some(tex) = wallpaper::texture(ui.ctx(), key) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), Color32::WHITE); }
                            else { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No wallpaper", egui::FontId::proportional(13.0), theme::BONE3); }
                            ui.vertical(|ui| {
                                let mut shown = !cfg.hidden.iter().any(|h| h == key);
                                if crate::forge_ui::toggle(ui, &mut shown, "Show here", "Shows this screen's wallpaper. Off leaves the plain background.") { cfg.hidden.retain(|h| h != key); if !shown { cfg.hidden.push(key.to_string()); } }
                                ui.add_space(4.0);
                                if theme::primary_button(ui, "", "Choose a picture…", "PNG, JPG or WebP").clicked() { self.target = Some(key.to_string()); fd::pick("customize_pick", || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])); }
                                if wallpaper::has(key) && theme::quiet_button(ui, "Remove", "Go back to the plain background").clicked() { wallpaper::remove(key); self.msg = "Wallpaper removed".to_string(); }
                            });
                        });
                    });
                }
            });
        });
        if cfg != before { wallpaper::set_config(cfg); wallpaper::apply_look(ui.ctx()); }
    }
}
