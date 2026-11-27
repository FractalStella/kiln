use super::*;
use crate::{theme, wallpaper};
use eframe::egui::{self, vec2, Color32, RichText};

pub struct Customize { msg: String, target: Option<String> }
pub fn new() -> Box<dyn Tab> { Box::new(Customize { msg: String::new(), target: None }) }

const WHERE: [(&str, &str, &str); 9] = [
    ("home", "Home screen", "The module wall you start on"),
    ("game", "Forge, UI and Scenes", "The game engine, its code editor, settings and ship pages"),
    ("writing", "Story, Scribe and Present", "The writing tools"),
    ("planning", "Board, Notes, Mind, Database and Jams", "The planning tools"),
    ("sound", "Music, Foley and Cut", "The sound tools"),
    ("art", "Art tools", "Paint, Pixel, Fonts, Particles, Brushes and Ref. Off by default so you can judge colours"),
    ("3d", "3D tools", "Model, Animate, Rooms, Pose and Assets. Off by default so you can judge colours"),
    ("levels", "Level and tile editors", "Level and Tiles. Off by default so you can judge colours"),
    ("kiln", "This page", "Customize"),
];

impl Tab for Customize {
    fn id(&self) -> &'static str { "customize" }
    fn title(&self) -> &'static str { "CUSTOMIZE" }
    fn help(&self) -> &'static str { "Pick a background for Kiln, choose where it shows, set your own picture for single screens and tune how Kiln looks." }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        use crate::forge_ui::{self as f, Tone};
        if let Some(target) = self.target.clone() { if let Some(p) = fd::take("customize_pick") { self.msg = match wallpaper::set(&target, &p) { Ok(()) => "Wallpaper set".to_string(), Err(e) => e }; self.target = None; } }
        let mut cfg = wallpaper::config(); let before = cfg.clone();
        egui::Panel::left("customize_look").default_size(300.0).size_range(260.0..=380.0).frame(theme::card()).show_inside(ui, |ui| theme::fixed_panel(ui, |ui| {
            f::slab(ui, "Speed", "How sharp the scene views are", "gauge", |ui| {
                ui.label(RichText::new("Scene view").font(egui::FontId::new(12.5, theme::medium())).color(theme::BONE2));
                theme::segmented(ui, &mut cfg.view_quality, &[(0u8, "Fast", "Fewest pixels and softer while you move: best on slow computers"), (1u8, "Balanced", "Full detail, softer only while moving if your computer cannot keep up"), (2u8, "Sharp", "Every pixel, always, even while moving")]);
            });
            f::slab(ui, "Kiln look", "Size and effects", "flame", |ui| {
                f::toggle(ui, &mut cfg.heat, "Heat lines and embers", "The moving glow behind Kiln's screens.");
                f::field(ui, "Interface size", "Makes everything in Kiln bigger or smaller.", |ui| { ui.add(theme::slider(&mut cfg.zoom, 0.8..=1.6).show_value(false)); });
                if theme::quiet_button(ui, "Reset the look", "Back to the default size, effects and backgrounds").clicked() { let keep = cfg.hidden.clone(); cfg = wallpaper::Config::default(); cfg.hidden = keep; }
            });
            f::callout(ui, Tone::Teal, "Backgrounds sit on top of the moving heat glow. Your own pictures live in your data folder, so updates never overwrite them.");
            if !self.msg.is_empty() { f::callout(ui, Tone::Moss, &self.msg.clone()); }
        }));
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(16))).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                f::slab(ui, "Background", "A picture that comes with Kiln, faded behind everything", "layers", |ui| {
                    f::toggle(ui, &mut cfg.on, "Show backgrounds", "One switch for the built-in background and any pictures you set below.");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                        let mut choices: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
                        choices.extend(wallpaper::BUILTIN.iter().map(|b| (b.0.to_string(), b.1.to_string())));
                        for (id, name) in choices {
                            let on: bool = cfg.builtin == id;
                            let (rect, response) = ui.allocate_exact_size(vec2(240.0, 135.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, 4.0, theme::INK0);
                            if id.is_empty() { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Plain background", egui::FontId::proportional(13.0), theme::BONE3); }
                            else if let Some(tex) = wallpaper::builtin_texture(ui.ctx(), &id) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), Color32::WHITE); }
                            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::EMBER_HI } else { Color32::from_black_alpha(160) }), egui::StrokeKind::Inside);
                            ui.painter().text(rect.left_bottom() + vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, if on { format!("{name}  ✓") } else { name }, egui::FontId::proportional(12.5), Color32::WHITE);
                            if response.on_hover_text("Click to use this one").clicked() { cfg.builtin = id; }
                        }
                    });
                    f::field(ui, "Strength", "How strongly the built-in picture shows. Low keeps text easy to read.", |ui| { ui.add(theme::slider(&mut cfg.builtin_opacity, 0.02..=0.6).show_value(false)); });
                });
                f::slab(ui, "Where to show it", "Switch the built-in background off on the screens you do not want it on", "fit", |ui| {
                    for (key, label, tip) in WHERE {
                        let mut shown: bool = !cfg.builtin_off.iter().any(|g| g == key);
                        ui.horizontal(|ui| {
                            if f::toggle(ui, &mut shown, label, tip) { cfg.builtin_off.retain(|g| g != key); if !shown { cfg.builtin_off.push(key.to_string()); } }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pick_builtin(ui, &mut cfg, key, shown));
                        });
                    }
                    ui.add_space(4.0);
                    f::toggle(ui, &mut cfg.builtin_views, "Also over the scene view and the running game", "Off keeps the scene view and the game at their true colours. The 'Show here' switches below also hide the background on that Engine screen.");
                });
                let fold_id: egui::Id = ui.id().with("own_pictures_open");
                let mut open: bool = ui.data_mut(|d| d.get_temp::<bool>(fold_id)).unwrap_or(false);
                f::slab_fold(ui, &mut open, "Your own pictures", "A picture of your own for one screen; it shows as well as the background", "layers", |ui| {
                    f::field(ui, "Strength", "How strongly your own pictures show.", |ui| { ui.add(theme::slider(&mut cfg.opacity, 0.05..=1.0).show_value(false)); });
                    for (key, note) in wallpaper::SLOTS {
                        ui.add_space(6.0);
                        ui.label(RichText::new(note).font(egui::FontId::new(12.5, theme::medium())).color(theme::BONE2));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 112.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 4.0, theme::INK0);
                            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, Color32::from_black_alpha(160)), egui::StrokeKind::Inside);
                            if let Some(tex) = wallpaper::texture(ui.ctx(), key) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), Color32::WHITE); }
                            else { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No picture", egui::FontId::proportional(13.0), theme::BONE3); }
                            ui.vertical(|ui| {
                                let mut shown = !cfg.hidden.iter().any(|h| h == key);
                                if f::toggle(ui, &mut shown, "Show here", "Shows pictures on this screen. Off leaves the plain background, including the built-in one.") { cfg.hidden.retain(|h| h != key); if !shown { cfg.hidden.push(key.to_string()); } }
                                if key.starts_with("engine_") { ui.horizontal(|ui| { ui.label(RichText::new("Built-in background here").size(11.5).color(theme::BONE3)); pick_builtin(ui, &mut cfg, key, true); }); }
                                ui.add_space(4.0);
                                if theme::primary_button(ui, "", "Choose a picture…", "PNG, JPG or WebP").clicked() { self.target = Some(key.to_string()); fd::pick("customize_pick", || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])); }
                                if wallpaper::has(key) && theme::quiet_button(ui, "Remove", "Go back to no picture here").clicked() { wallpaper::remove(key); self.msg = "Picture removed".to_string(); }
                            });
                        });
                    }
                });
                ui.data_mut(|d| d.insert_temp(fold_id, open));
            });
        });
        if cfg != before { wallpaper::set_config(cfg); wallpaper::apply_look(ui.ctx()); }
    }
}

fn builtin_name(id: &str) -> String { wallpaper::BUILTIN.iter().find(|b| b.0 == id).map(|b| b.1.to_string()).unwrap_or_else(|| id.to_string()) }

fn pick_builtin(ui: &mut egui::Ui, cfg: &mut wallpaper::Config, key: &str, enabled: bool) {
    let current: String = cfg.builtin_by.get(key).cloned().unwrap_or_default();
    let shown: String = if current.is_empty() { format!("Default ({})", if cfg.builtin.is_empty() { "None".to_string() } else { builtin_name(&cfg.builtin) }) } else if current == "none" { "None".to_string() } else { builtin_name(&current) };
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(("builtin_for", key)).selected_text(shown).width(190.0).show_ui(ui, |ui| {
            if ui.selectable_label(current.is_empty(), "Default").clicked() { cfg.builtin_by.remove(key); }
            if ui.selectable_label(current == "none", "None").clicked() { cfg.builtin_by.insert(key.to_string(), "none".to_string()); }
            for (id, name, _) in wallpaper::BUILTIN {
                if ui.selectable_label(current == id, name).clicked() { cfg.builtin_by.insert(key.to_string(), id.to_string()); }
            }
        });
    });
}
