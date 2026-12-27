//! Settings' "Look" page: the picture and the pattern behind Kiln, and where each shows.
use super::edit_look;
use crate::suite;
use crate::theme::{self, Tone, kit};
use crate::wallpaper::{self, Config};
use eframe::egui::{self, RichText, vec2};

/// The dialog that adds pictures to the list, and the one that picks a screen's own.
const ADD_KEY: &str = "customize_own";
const PICK_KEY: &str = "customize_pick";
/// A picture to choose, a pattern to choose, and the picture of one screen.
const PICTURE: egui::Vec2 = vec2(176.0, 99.0);
const PATTERN: egui::Vec2 = vec2(176.0, 104.0);
const OWN_PICTURE: egui::Vec2 = vec2(200.0, 112.0);
const TILE_ROUND: f32 = 4.0;
/// How strongly a tile shows its pattern: stronger than on Home, as it is small.
const PATTERN_SHOWN: f32 = 1.6;
const PICK_W: f32 = 190.0;
/// The room the controls beside a screen's own picture need; with less they stand under it.
const OWN_CONTROLS_W: f32 = 260.0;

// Group names, not module names: a list of names goes stale and names hidden modules.
const WHERE: [(&str, &str, &str); 9] = [
    ("home", "Home screen", "The module wall you start on"),
    ("game", "Game tools", "The game engine, its settings and ship pages"),
    ("writing", "Writing tools", "Stories and dialogue"),
    ("planning", "Planning tools", "Boards and notes"),
    ("sound", "Sound tools", "The sound tools"),
    ("art", "Art tools", "Off by default so you can judge colours"),
    ("3d", "3D tools", "Off by default so you can judge colours"),
    ("levels", "Level editors", "Off by default so you can judge colours"),
    ("kiln", "This page", "Settings"),
];

#[derive(Default)]
pub(super) struct Look {
    /// What the last change did.
    msg: String,
    /// The screen whose own picture is being picked.
    target: Option<String>,
}

fn shown(off: &[String], group: &str, id: &str) -> bool {
    !off.iter().any(|o| o == group || o == id)
}

fn set_shown(off: &mut Vec<String>, group: &str, ids: &[&str], id: &str, on: bool) {
    if on {
        if off.iter().any(|o| o == group) {
            off.retain(|o| o != group);
            for other in ids {
                if *other != id && !off.iter().any(|o| o == other) {
                    off.push(other.to_string());
                }
            }
        }
        off.retain(|o| o != id);
    } else if !off.iter().any(|o| o == id) {
        off.push(id.to_string());
    }
}

fn modules_in(group: &str) -> Vec<(&'static str, &'static str)> {
    suite::MODULES.iter().filter(|m| m.group == group && suite::built(m.id) && m.id != "customize").map(|m| (m.id, m.title)).collect()
}

impl Look {
    /// Takes the pictures that were picked in a file dialog. Called on every page, as the dialog may outlast this one.
    pub(super) fn take_pictures(&mut self) {
        if let Some(list) = crate::ui::files::take_many(ADD_KEY) {
            let mut added = 0;
            for p in list {
                match wallpaper::add_own(&p) {
                    Ok(id) => {
                        added += 1;
                        let mut cfg = wallpaper::config();
                        if cfg.builtin_random {
                            cfg.builtin_pool.push(id);
                        } else {
                            cfg.builtin = id;
                        }
                        wallpaper::set_config(cfg);
                    }
                    Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
                }
            }
            if added > 0 {
                self.msg = format!("Added {added} of your pictures");
            }
        }
        if let Some(target) = self.target.clone()
            && let Some(p) = crate::ui::files::take(PICK_KEY)
        {
            match wallpaper::set(&target, &p) {
                Ok(()) => self.msg = "Wallpaper set".to_string(),
                Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
            }
            self.target = None;
        }
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        if !self.msg.is_empty() {
            theme::note(ui, Tone::Moss, &self.msg);
        }
        edit_look(ui, |ui, cfg| {
            theme::section(ui, "Picture");
            self.picture(ui, cfg);
            theme::section(ui, "Where the picture shows");
            places(ui, cfg);
            never(ui);
            self.own_pictures(ui, cfg);
            theme::section(ui, "Pattern");
            pattern(ui, cfg);
        });
    }

    fn picture(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        kit::setting_row(ui, "Show backgrounds", "The built-in picture and your own", |ui| {
            kit::switch(ui, &mut cfg.on, "", "Show backgrounds");
        });
        self.choices(ui, cfg);
        ui.add_space(theme::SPACE_M);
        if cfg.builtin_random {
            random_row(ui, cfg);
        }
        kit::setting_row(ui, "Strength", "How much the built-in picture shows. Left is off", |ui| {
            ui.add(theme::slider(&mut cfg.builtin_strength, 0.0..=1.0).percent());
        });
        kit::setting_row(ui, "Pick one at random", "From the ones you choose above, anew each time a module is opened", |ui| {
            let random = kit::switch(ui, &mut cfg.builtin_random, "", "Pick one at random");
            if random.changed() && cfg.builtin_random && wallpaper::usable_pool(&cfg.builtin_pool).is_empty() {
                cfg.builtin_pool = wallpaper::choices_for(cfg.show_adult).into_iter().map(|c| c.0).collect();
            }
        });
        kit::setting_row(ui, "Show adult pictures", "In the pictures offered above. Off puts a picked one back to the default", |ui| {
            kit::switch(ui, &mut cfg.show_adult, "", "Show adult pictures");
        });
    }

    /// The pictures to choose from.
    fn choices(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let mut remove: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::SPACE_M, theme::SPACE_M);
            let mut choices = wallpaper::choices_for(cfg.show_adult);
            if !cfg.builtin_random {
                choices.insert(0, (String::new(), "None".to_string()));
            }
            for (id, name) in choices {
                let on = if cfg.builtin_random { cfg.builtin_pool.contains(&id) } else { cfg.builtin == id };
                let texture = if id.is_empty() { None } else { wallpaper::builtin_texture(ui.ctx(), &id) };
                let resp = tile(ui, PICTURE, &name, on, |ui, rect| {
                    if let Some(tex) = &texture {
                        cover(ui, rect, tex);
                    }
                });
                if id.starts_with("own:") {
                    crate::ui::menu::right_click(&resp, |ui| {
                        if crate::ui::menu::item(ui, "delete", "Remove this picture").clicked() {
                            remove = Some(id.clone());
                            ui.close();
                        }
                    });
                }
                let tip = if cfg.builtin_random { "Click to add it to the random ones, or take it out" } else { "Click to use this one" };
                if resp.on_hover_text(tip).clicked() {
                    match (cfg.builtin_random, on) {
                        (true, true) => cfg.builtin_pool.retain(|p| *p != id),
                        (true, false) => cfg.builtin_pool.push(id),
                        (false, _) => cfg.builtin = id,
                    }
                }
            }
            let add = tile(ui, PICTURE, "Add your own", false, |ui, rect| {
                theme::glyph(ui.painter(), "plus", rect.center(), theme::TEXT);
            });
            let add_tip = "Copies pictures into Kiln so they can be a background or one of the random ones. Right-click one to remove it";
            if add.on_hover_text(add_tip).clicked() {
                crate::ui::files::pick_many(ADD_KEY, || {
                    crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS).outside_projects()
                });
            }
        });
        if let Some(id) = remove {
            wallpaper::remove_own(&id);
            let fresh = wallpaper::config();
            cfg.builtin_pool = fresh.builtin_pool;
            cfg.builtin = fresh.builtin;
            cfg.builtin_by = fresh.builtin_by;
            self.msg = "Picture removed".to_string();
        }
    }

    /// A picture of the user's own for one screen.
    fn own_pictures(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let help = "A picture of your own for one screen; it shows as well as the background";
        kit::Fold::new("Your own pictures").help(help).reveal().show(ui, |ui| {
            kit::setting_row(ui, "Strength", "How much your own pictures show. Left is off", |ui| {
                ui.add(theme::slider(&mut cfg.opacity, 0.0..=1.0).percent());
            });
            for (key, note) in wallpaper::SLOTS {
                ui.add_space(theme::SPACE_S);
                ui.label(RichText::new(note).color(theme::TEXT));
                if ui.available_width() >= OWN_PICTURE.x + OWN_CONTROLS_W {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_M;
                        own_thumb(ui, key);
                        ui.vertical(|ui| self.own_picture(ui, cfg, key));
                    });
                } else {
                    own_thumb(ui, key);
                    self.own_picture(ui, cfg, key);
                }
            }
        });
    }

    fn own_picture(&mut self, ui: &mut egui::Ui, cfg: &mut Config, key: &str) {
        let mut shown = !cfg.hidden.iter().any(|h| h == key);
        let tip = "Shows pictures on this screen. Off leaves the plain background, including the built-in one.";
        if kit::switch(ui, &mut shown, "Show here", tip).changed() {
            cfg.hidden.retain(|h| h != key);
            if !shown {
                cfg.hidden.push(key.to_string());
            }
        }
        if key.starts_with("engine_") {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Built-in background here").color(theme::TEXT_MUTED));
                pick_builtin(ui, cfg, key, true);
            });
        }
        ui.horizontal_wrapped(|ui| {
            if theme::btn(ui, "Choose a picture…").on_hover_text("PNG, JPG or WebP").clicked() {
                self.target = Some(key.to_string());
                crate::ui::files::pick(PICK_KEY, || crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS));
            }
            if wallpaper::has(key) && theme::quiet_button(ui, "Remove", "Go back to no picture here").clicked() {
                wallpaper::remove(key);
                self.msg = "Picture removed".to_string();
            }
        });
    }
}

/// The picture one screen has.
fn own_thumb(ui: &mut egui::Ui, key: &str) {
    let (rect, _) = ui.allocate_exact_size(OWN_PICTURE, egui::Sense::hover());
    ui.painter().rect_filled(rect, TILE_ROUND, theme::BACKGROUND);
    match wallpaper::texture(ui.ctx(), key) {
        Some(tex) => cover(ui, rect, &tex),
        None => {
            let font = egui::FontId::proportional(theme::text::BODY);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No picture", font, theme::TEXT_MUTED);
        }
    }
}

/// Puts the picture and the pattern back to how Kiln comes.
pub(super) fn reset(ui: &mut egui::Ui) {
    edit_look(ui, |_, cfg| {
        *cfg = Config {
            hidden: cfg.hidden.clone(),
            // These stand on other pages.
            ligatures: cfg.ligatures,
            view_quality: cfg.view_quality,
            ..Config::default()
        };
    });
}

/// How many pictures are in the draw, and drawing again.
fn random_row(ui: &mut egui::Ui, cfg: &Config) {
    let pool = wallpaper::usable_pool(&cfg.builtin_pool);
    ui.horizontal_wrapped(|ui| {
        if pool.is_empty() {
            ui.label(RichText::new("Click pictures above to choose them").color(theme::WARNING));
            return;
        }
        let now = wallpaper::builtin_name(&wallpaper::current_builtin(cfg, "customize"));
        ui.label(RichText::new(format!("{} chosen. Showing now: {now}", pool.len())).color(theme::TEXT_SECONDARY));
        if theme::btn_if(ui, pool.len() > 1, "Pick new ones now").on_disabled_hover_text("There is nothing else to pick").clicked() {
            wallpaper::draw_another(cfg, "customize");
        }
    });
}

/// A choice shown as a picture with its name on it. `draw` fills it.
fn tile(ui: &mut egui::Ui, size: egui::Vec2, name: &str, on: bool, draw: impl FnOnce(&egui::Ui, egui::Rect)) -> egui::Response {
    let (rect, resp) = kit::hand_drawn_selected(ui, size, egui::Sense::click(), name, on);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    ui.painter().rect_filled(rect, TILE_ROUND, theme::BACKGROUND);
    draw(ui, rect);
    let p = ui.painter();
    let font = egui::FontId::proportional(theme::text::BODY);
    let shown = theme::elide(p, name, &font, size.x - 2.0 * theme::SPACE_M, false);
    let text = p.layout_no_wrap(shown, font, theme::TEXT);
    let at = rect.left_bottom() + vec2(theme::SPACE_M, -theme::SPACE_M - text.size().y);
    // The name reads on any picture.
    let plate = egui::Rect::from_min_size(at, text.size()).expand2(vec2(theme::SPACE_S, theme::SPACE_XS));
    p.rect_filled(plate, TILE_ROUND, theme::a(theme::SHADOW, 205));
    p.galley(at, text, theme::TEXT);
    theme::look::tile_edge(p, rect, theme::look::State::of(&resp, on));
    theme::focus_ring(ui, &resp);
    resp
}

/// Fills `rect` with the middle of a picture.
fn cover(ui: &egui::Ui, rect: egui::Rect, tex: &egui::TextureHandle) {
    let size = tex.size_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let seen = vec2(rect.width() / (size.x * scale), rect.height() / (size.y * scale));
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), seen);
    ui.painter().image(tex.id(), rect, uv, theme::NO_TINT);
}

/// Which groups of modules show the picture, and which one each has.
fn places(ui: &mut egui::Ui, cfg: &mut Config) {
    for (key, label, tip) in WHERE {
        let modules = modules_in(key);
        if !matches!(key, "home" | "kiln") && modules.is_empty() {
            continue;
        }
        let ids: Vec<&str> = modules.iter().map(|m| m.0).collect();
        let mut all = !cfg.builtin_off.iter().any(|g| g == key || ids.iter().any(|i| i == g));
        kit::setting_row(ui, label, tip, |ui| {
            if kit::switch(ui, &mut all, "", label).changed() {
                cfg.builtin_off.retain(|g| g != key && !ids.iter().any(|i| i == g));
                if !all {
                    cfg.builtin_off.push(key.to_string());
                }
            }
            pick_builtin(ui, cfg, key, all);
        });
        if ids.len() < 2 {
            continue;
        }
        kit::Fold::new(format!("One by one ({})", ids.len())).id_salt(("where_modules", key)).plain().reveal().show(ui, |ui| {
            for (id, title) in &modules {
                let mut on = shown(&cfg.builtin_off, key, id);
                ui.horizontal_wrapped(|ui| {
                    if kit::checkbox(ui, &mut on, *title).changed() {
                        set_shown(&mut cfg.builtin_off, key, &ids, id, on);
                    }
                    if *id != "engine" {
                        pick_builtin(ui, cfg, id, on);
                    }
                });
            }
        });
    }
    let about = "Off keeps both at their true colours. 'Show here' under Your own pictures also hides it on that Forge screen";
    kit::setting_row(ui, "Scene view and game", about, |ui| {
        kit::switch(ui, &mut cfg.builtin_views, "", "Also show the picture over the scene view and the running game");
    });
}

/// The places that are always plain.
fn never(ui: &mut egui::Ui) {
    let help = "The picture shows only on panel backgrounds and the gaps between panels. Colour and pixels must be exact in these, so they are always solid.";
    kit::Fold::new("Where the picture never shows").help(help).reveal().show(ui, |ui| {
        for (kind, label) in wallpaper::SOLIDS {
            ui.horizontal(|ui| {
                let (swatch, _) = ui.allocate_exact_size(vec2(24.0, 16.0), egui::Sense::hover());
                wallpaper::solid(ui, swatch, kind);
                ui.label(label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    kit::chip(ui, "Always solid", Tone::Plain);
                });
            });
        }
    });
}

/// The pattern in the empty parts of Home, and the sparks.
fn pattern(ui: &mut egui::Ui, cfg: &mut Config) {
    kit::setting_row(ui, "Show the pattern", "Only in the empty parts of the Home screen", |ui| {
        kit::switch(ui, &mut cfg.heat, "", "Show the pattern");
    });
    if cfg.heat {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(theme::SPACE_M, theme::SPACE_M);
            for (id, name, moves) in crate::backdrop::PATTERNS {
                let resp = tile(ui, PATTERN, name, cfg.pattern == id, |ui, rect| {
                    let clip = rect.shrink(1.0).intersect(ui.clip_rect());
                    if let Some(still) = crate::backdrop::still(rect, id, PATTERN_SHOWN) {
                        ui.painter().with_clip_rect(clip).add(still);
                    }
                });
                let tip = if moves { "This one moves slowly" } else { "This one stays still, which saves a little power" };
                if resp.on_hover_text(tip).clicked() {
                    cfg.pattern = id.to_string();
                }
            }
        });
        kit::setting_row(ui, "Strength", "How clear the pattern is", |ui| {
            ui.add(theme::slider(&mut cfg.pattern_strength, 0.2..=2.0).percent());
        });
    }
    kit::setting_row(ui, "Sparks on the Home screen", "A few sparks drifting up from the bottom", |ui| {
        kit::switch(ui, &mut cfg.sparks, "", "Sparks on the Home screen");
    });
}

/// Which built-in picture a group or a module has.
fn pick_builtin(ui: &mut egui::Ui, cfg: &mut Config, key: &str, enabled: bool) {
    let current: String = cfg.builtin_by.get(key).cloned().unwrap_or_default();
    let shown = match current.as_str() {
        "" if cfg.builtin_random => "Default (random)".to_string(),
        "" if cfg.builtin.is_empty() => "Default (None)".to_string(),
        "" => format!("Default ({})", wallpaper::builtin_name(&cfg.builtin)),
        "none" => "None".to_string(),
        id => wallpaper::builtin_name(id),
    };
    let width = PICK_W.min(ui.available_width());
    theme::enabled_group(ui, enabled, "This choice is not available here", |ui| {
        kit::ComboBox::from_id_salt(("builtin_for", key)).selected_text(shown).width(width).truncate().show_ui(ui, |ui| {
            if kit::selectable_label(ui, current.is_empty(), "Default").clicked() {
                cfg.builtin_by.remove(key);
            }
            if kit::selectable_label(ui, current == "none", "None").clicked() {
                cfg.builtin_by.insert(key.to_string(), "none".to_string());
            }
            for (id, name) in wallpaper::choices_for(cfg.show_adult) {
                if kit::selectable_label(ui, current == id, name).clicked() {
                    cfg.builtin_by.insert(key.to_string(), id);
                }
            }
        });
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/settings/tabs/customize/look/tests.rs"]
mod tests;
