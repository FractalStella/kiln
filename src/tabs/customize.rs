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
            theme::section(ui, "Wallpaper");
            ui.checkbox(&mut cfg.on, "Show wallpapers");
            ui.add_space(6.0);
            egui::Grid::new("customize_sliders").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| { ui.label("Opacity"); ui.add(theme::slider(&mut cfg.opacity, 0.05..=1.0).show_value(false)); ui.end_row(); });
            theme::section(ui, "Speed");
            egui::Grid::new("customize_speed").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| { ui.label("Scene view"); theme::segmented(ui, &mut cfg.view_quality, &[(0u8, "Fast", "Fewest pixels: best on slow computers"), (1u8, "Balanced", "A good mix"), (2u8, "Sharp", "Every pixel of the pane")]); ui.end_row(); });
            theme::section(ui, "Kiln look");
            ui.checkbox(&mut cfg.heat, "Heat lines and embers in the background");
            egui::Grid::new("customize_look_grid").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| { ui.label("Interface size"); ui.add(theme::slider(&mut cfg.zoom, 0.8..=1.6).show_value(false)); ui.end_row(); });
            if theme::quiet_button(ui, "Reset the look", "Back to the default size, effects and opacity").clicked() { let keep = cfg.hidden.clone(); cfg = wallpaper::Config::default(); cfg.hidden = keep; }
            ui.add_space(10.0);
            ui.label(RichText::new("A wallpaper fills the whole screen behind the interface and sits on top of the moving heat background. Use a large picture; it is cropped to fit. Pictures live in your data folder, so updates never overwrite them.").size(11.5).color(theme::BONE3));
            if !self.msg.is_empty() { ui.add_space(8.0); ui.label(RichText::new(&self.msg).color(Color32::from_rgb(130, 196, 100))); }
        }));
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (key, note) in wallpaper::SLOTS {
                    theme::section(ui, note);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (rect, _) = ui.allocate_exact_size(vec2(240.0, 135.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 10.0, theme::INK0);
                        if let Some(tex) = wallpaper::texture(ui.ctx(), key) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), Color32::WHITE); }
                        else { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No wallpaper", egui::FontId::proportional(13.0), theme::BONE3); }
                        ui.vertical(|ui| {
                            let mut shown = !cfg.hidden.iter().any(|h| h == key);
                            if ui.checkbox(&mut shown, "Show here").changed() { cfg.hidden.retain(|h| h != key); if !shown { cfg.hidden.push(key.to_string()); } }
                            if theme::quiet_button(ui, "Choose a picture…", "PNG, JPG or WebP").clicked() { self.target = Some(key.to_string()); fd::pick("customize_pick", || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])); }
                            if wallpaper::has(key) && theme::quiet_button(ui, "Remove", "Go back to the plain background").clicked() { wallpaper::remove(key); self.msg = "Wallpaper removed".to_string(); }
                        });
                    });
                    ui.add_space(10.0);
                }
            });
        });
        if cfg != before { wallpaper::set_config(cfg); wallpaper::apply_look(ui.ctx()); }
    }
}
