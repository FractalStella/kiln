use crate::modules::*;
use crate::{theme, wallpaper};
use eframe::egui::{self, RichText, vec2};
#[allow(unused_imports)]
use eframe::egui_wgpu;
#[allow(unused_imports)]
use std::{
    any::Any,
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

mod storage;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Look,
    Accounts,
    Storage,
}
pub struct Customize {
    msg: String,
    target: Option<String>,
    page: Page,
    storage: storage::Storage,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Customize { msg: String::new(), target: None, page: Page::Look, storage: Default::default() })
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
    crate::suite::MODULES
        .iter()
        .filter(|m| m.group == group && crate::suite::built(m.id) && m.id != "customize")
        .map(|m| (m.id, m.title))
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/settings/tabs/customize/tests.rs"]
mod tests;

fn pattern_name(id: &str) -> &'static str {
    crate::backdrop::PATTERNS.iter().find(|p| p.0 == id).map_or("Heat lines", |p| p.1)
}

fn pattern_slab(ui: &mut egui::Ui, cfg: &mut wallpaper::Config) {
    use crate::forge_ui as f;
    crate::theme::kit::section_card(ui, "Pattern", "", "flame", |ui| {
        f::toggle(
            ui,
            &mut cfg.ligatures,
            "Ligatures",
            "Join pairs such as -> and != into one symbol, in every module. Turn off to see every character you typed.",
        );
        f::toggle(ui, &mut cfg.sparks, "Rising sparks", "A few sparks drifting up from the bottom of the home screen.");
        f::toggle(
            ui,
            &mut cfg.heat,
            "Show the pattern",
            "One switch for the pattern everywhere. Drawing areas such as canvases and 3D views always stay clean.",
        );
        if !cfg.heat {
            return;
        }
        f::toggle(
            ui,
            &mut cfg.pattern_inside,
            "Also inside modules",
            "Draws the pattern faintly over each module. Off keeps it on Home, loading and welcome screens only.",
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (id, name, moves) in crate::backdrop::PATTERNS {
                let on = cfg.pattern == id;
                let (rect, response) = crate::theme::kit::hand_drawn(ui, vec2(176.0, 104.0), egui::Sense::click(), "Wallpaper");
                ui.painter().rect_filled(rect, 4.0, theme::BACKGROUND);
                if ui.is_rect_visible(rect) {
                    crate::backdrop::paint(
                        &ui.painter().with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect())),
                        ui.ctx(),
                        rect,
                        id,
                        1.6,
                    );
                }
                let label = if on { format!("{name}  ✓") } else { name.to_string() };
                let text = ui.painter().layout_no_wrap(label, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT);
                let at = rect.left_bottom() + vec2(8.0, -8.0 - text.size().y);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(at, text.size()).expand2(vec2(5.0, 2.0)),
                    3.0,
                    theme::a(theme::SHADOW, 205),
                );
                ui.painter().galley(at, text, theme::TEXT);
                ui.painter().rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::SELECTED_EDGE } else { theme::a(theme::SHADOW, 160) }),
                    egui::StrokeKind::Inside,
                );
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
                if response
                    .on_hover_text(if moves { "This one moves slowly" } else { "This one stays still, which saves a little power" })
                    .clicked()
                {
                    cfg.pattern = id.to_string();
                }
            }
        });
        crate::theme::kit::form_row(ui, "Pattern strength", "How strongly the pattern shows.", |ui| {
            ui.add(theme::slider(&mut cfg.pattern_strength, 0.2..=2.0).show_value(false));
        });
        crate::theme::kit::Fold::new(
            RichText::new("A different pattern for one module").size(crate::theme::text::BODY).color(theme::TEXT_MUTED),
        )
        .id_salt("pattern_by_module")
        .show(ui, |ui| {
            for m in crate::suite::MODULES.iter().filter(|m| m.id != "home" && crate::suite::built(m.id)) {
                ui.horizontal(|ui| {
                    ui.label(m.title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mine = cfg.pattern_by.get(m.id).cloned();
                        let shown = mine.as_deref().map_or_else(|| "Same as above".to_string(), |id| pattern_name(id).to_string());
                        crate::theme::kit::ComboBox::from_id_salt(("module_pattern", m.id)).selected_text(shown).width(150.0).show_ui(
                            ui,
                            |ui| {
                                if crate::theme::kit::selectable_label(ui, mine.is_none(), "Same as above").clicked() {
                                    cfg.pattern_by.remove(m.id);
                                }
                                for (id, name, _) in crate::backdrop::PATTERNS {
                                    if crate::theme::kit::selectable_label(ui, mine.as_deref() == Some(id), name).clicked() {
                                        cfg.pattern_by.insert(m.id.to_string(), id.to_string());
                                    }
                                }
                            },
                        );
                    });
                });
            }
        });
    });
}

const LOOK_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "flame", name: "Look", colour: theme::GROUP_2 }];
const PICTURES_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "layers", name: "Pictures", colour: theme::GROUP_1 }];
const LAYOUT_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "fit", name: "Layout", colour: theme::GROUP_5 }];

fn layout_slab(ui: &mut egui::Ui) {
    use crate::ui::dock::adaptive::{self, Fit};
    let ctx = ui.ctx().clone();
    let mut fit: Fit = adaptive::fit(&ctx);
    crate::theme::kit::section_card(ui, "Window layout", "Kiln-wide", "fit", |ui| {
        let items: Vec<(Fit, &str, &str, &str)> = Fit::ALL.iter().map(|f| (*f, f.glyph(), f.name(), f.hint())).collect();
        if theme::segmented_icons(ui, &mut fit, &items) {
            adaptive::set_fit(&ctx, fit);
        }
        ui.label(RichText::new(fit.hint()).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
    });
}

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

impl Tab for Customize {
    fn id(&self) -> &'static str {
        "customize"
    }
    fn help(&self) -> &'static str {
        "Look: pick a background, choose for every module whether it shows and which picture, set your own pictures and tune how Kiln looks.\nStorage: what you brought into Kiln, how much space it takes, and removing it."
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        use crate::forge_ui as f;
        use crate::theme::Tone;
        if let Some(list) = crate::ui::files::take_many("customize_own") {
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
                    Err(e) => self.msg = format!("{e:#}"),
                }
            }
            if added > 0 {
                self.msg = format!("Added {added} of your pictures");
            }
        }
        if let Some(target) = self.target.clone() {
            if let Some(p) = crate::ui::files::take("customize_pick") {
                self.msg = match wallpaper::set(&target, &p) {
                    Ok(()) => "Wallpaper set".to_string(),
                    Err(e) => format!("{e:#}"),
                };
                self.target = None;
            }
        }
        let mut page = self.page;
        theme::module_bar(
            ui,
            "settings",
            |ui| {
                theme::segmented(
                    ui,
                    &mut page,
                    &[
                        (Page::Look, "Look", "Effects and backgrounds"),
                        (Page::Accounts, "Accounts", "Your GitHub account"),
                        (Page::Storage, "Storage", "What you imported and the space it takes"),
                    ],
                );
            },
            |_| {},
        );
        self.page = page;
        if self.page == Page::Accounts {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
                theme::kit::section_card(ui, "GitHub", "Optional: Kiln works without it", "user", |ui| {
                    if let Some(name) = crate::github_login::who() {
                        ui.label(format!("Signed in as {name}"));
                        if theme::btn(ui, "Account…").on_hover_text("See who is signed in, or sign out").clicked() {
                            crate::github_login::account();
                        }
                    } else {
                        crate::github_login::sign_in_note(ui, "To publish projects, see issues, and list your repositories.");
                    }
                });
            });
            return;
        }
        if self.page == Page::Storage {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::DOCK).inner_margin(egui::Margin::same(16)))
                .show(ui, |ui| self.storage.ui(ui));
            return;
        }
        let mut cfg = wallpaper::config();
        let before = cfg.clone();
        let spec = crate::ui::dock::PanelSpec {
            id: "customize_look",
            tabs: LOOK_TAB,
            active: 0,
            menu: false,
            fold: false,
            control_rows: 0,
            footer: false,
        };
        crate::ui::dock::movable::movable(
            ui,
            "customize_look",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_MEDIUM,
            &spec,
            Default::default(),
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    crate::theme::kit::section_card(ui, "Speed", "", "gauge", |ui| {
                        ui.label(
                            RichText::new("Scene view")
                                .font(egui::FontId::new(crate::theme::text::BODY, theme::medium()))
                                .color(theme::TEXT_SECONDARY),
                        );
                        theme::segmented(
                            ui,
                            &mut cfg.view_quality,
                            &[
                                (0u8, "Fast", "Fewest pixels and softer while you move: best on slow computers"),
                                (1u8, "Balanced", "Full detail, softer only while moving if your computer cannot keep up"),
                                (2u8, "Sharp", "Every pixel, always, even while moving"),
                            ],
                        );
                    });
                    crate::theme::kit::section_card(ui, "Updates", "", "import", |ui| {
                        use crate::update::{self, Channel};
                        let now = update::channel();
                        ui.horizontal_wrapped(|ui| {
                            for c in Channel::ALL {
                                if theme::icon_text_button(ui, c.glyph(), c.label(), now == c, c.about()).clicked() && now != c {
                                    update::set_channel(if c == update::build_channel() { None } else { Some(c) });
                                    update::check(ui.ctx());
                                }
                            }
                        });
                        ui.label(RichText::new(now.about()).color(now.colour()));
                        if update::chosen().is_some() {
                            ui.label(
                                RichText::new(format!("This build is {} ({}).", update::build_channel().label(), update::VERSION))
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                    crate::theme::kit::section_card(ui, "Kiln look", "", "flame", |ui| {
                        if theme::quiet_button(ui, "Reset the look", "Back to the default effects and backgrounds").clicked() {
                            let keep = cfg.hidden.clone();
                            cfg = wallpaper::Config::default();
                            cfg.hidden = keep;
                        }
                    });
                    if !self.msg.is_empty() {
                        crate::theme::note(ui, Tone::Moss, &self.msg.clone());
                    }
                })
            },
        );
        let spec = crate::ui::dock::PanelSpec {
            id: "customize_layout",
            tabs: LAYOUT_TAB,
            active: 0,
            menu: false,
            fold: false,
            control_rows: 0,
            footer: false,
        };
        crate::ui::dock::movable::movable(
            ui,
            "customize_layout",
            crate::ui::dock::Edge::Right,
            crate::theme::size::DOCK_MEDIUM,
            &spec,
            Default::default(),
            layout_slab,
        );
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK)).show(ui, |ui| {
            let spec = crate::ui::dock::PanelSpec { id: "customize_pictures", tabs: PICTURES_TAB, active: 0, menu: false, fold: false, control_rows: 0, footer: false };
            crate::ui::dock::show(ui, &spec, Default::default(), |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                pattern_slab(ui, &mut cfg);
                crate::theme::kit::section_card(ui, "Background", "", "layers", |ui| {
                    f::toggle(ui, &mut cfg.on, "Show backgrounds", "One switch for the built-in background and any pictures you set below.");
                    f::toggle(ui, &mut cfg.show_adult, "Show adult backgrounds", "Shows adult backgrounds in the list. Off resets a picked one to the default.");
                    if f::toggle(ui, &mut cfg.builtin_random, "Random from the ones you choose", "Each module gets one of your chosen pictures when you open it, and keeps it until you close it.") && cfg.builtin_random && wallpaper::usable_pool(&cfg.builtin_pool).is_empty() {
                        cfg.builtin_pool = wallpaper::choices_for(cfg.show_adult).into_iter().map(|c| c.0).collect();
                    }
                    if cfg.builtin_random {
                        ui.horizontal_wrapped(|ui| {
                            let pool = wallpaper::usable_pool(&cfg.builtin_pool);
                            if pool.is_empty() { ui.label(RichText::new("Click pictures below to choose them").color(theme::WARNING)); return; }
                            ui.label(RichText::new(format!("{} chosen. Showing now: {}", pool.len(), builtin_name(&wallpaper::current_builtin(&cfg, "customize")))).color(theme::TEXT_SECONDARY));
                            if theme::btn_if(ui, pool.len() > 1, "Pick new ones now").on_disabled_hover_text("There is nothing else to pick").clicked() { wallpaper::draw_another(&cfg, "customize"); }
                        });
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                        let mut choices: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
                        choices.extend(wallpaper::choices_for(cfg.show_adult));
                        if cfg.builtin_random { choices.retain(|c| !c.0.is_empty()); }
                        let mut remove_own: Option<String> = None;
                        for (id, name) in choices {
                            let on: bool = if cfg.builtin_random { cfg.builtin_pool.contains(&id) } else { cfg.builtin == id };
                            let (rect, response) = ui.allocate_exact_size(vec2(240.0, 135.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, 4.0, theme::BACKGROUND);
                            if id.is_empty() { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Plain background", egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED); }
                            else if let Some(tex) = wallpaper::builtin_texture(ui.ctx(), &id) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), theme::NO_TINT); }
                            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::SELECTED_EDGE } else { theme::a(theme::SHADOW, 160) }), egui::StrokeKind::Inside);
                            ui.painter().text(rect.left_bottom() + vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, if on { format!("{name}  ✓") } else { name }, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT);
                            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, if id.is_empty() { "None".to_string() } else { wallpaper::builtin_name(&id) }));
                            if id.starts_with("own:") { crate::ui::menu::right_click(&response, |ui| { if crate::ui::menu::item(ui, "delete", "Remove this picture").clicked() { remove_own = Some(id.clone()); ui.close(); } }); }
                            if response.on_hover_text(if cfg.builtin_random { "Click to add it to the random ones, or take it out" } else { "Click to use this one" }).clicked() {
                                if cfg.builtin_random { if on { cfg.builtin_pool.retain(|p| *p != id); } else { cfg.builtin_pool.push(id); } } else { cfg.builtin = id; }
                            }
                        }
                        if let Some(id) = remove_own { wallpaper::remove_own(&id); let fresh = wallpaper::config(); cfg.builtin_pool = fresh.builtin_pool; cfg.builtin = fresh.builtin; cfg.builtin_by = fresh.builtin_by; self.msg = "Picture removed".to_string(); }
                    });
                    if theme::quiet_button(ui, "Add your own pictures…", "Copies them into Kiln so they can be a background or one of the random ones. Right-click one to remove it").clicked() { crate::ui::files::pick_many("customize_own", || crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS).outside_projects()); }
                    crate::theme::kit::form_row(ui, "Strength", "How strongly the built-in picture shows. Left is off.", |ui| { ui.add(theme::slider(&mut cfg.builtin_strength, 0.0..=1.0).show_value(false)); });
                });
                crate::theme::kit::section_card(ui, "Where to show it", "", "fit", |ui| {
                    for (key, label, tip) in WHERE {
                        if !matches!(key, "home" | "kiln") && modules_in(key).is_empty() { continue; }
                        let modules = modules_in(key); let ids: Vec<&str> = modules.iter().map(|m| m.0).collect();
                        let mut all: bool = !cfg.builtin_off.iter().any(|g| g == key || ids.iter().any(|i| i == g));
                        ui.horizontal(|ui| {
                            if f::toggle(ui, &mut all, label, tip) { cfg.builtin_off.retain(|g| g != key && !ids.iter().any(|i| i == g)); if !all { cfg.builtin_off.push(key.to_string()); } }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pick_builtin(ui, &mut cfg, key, all));
                        });
                        if ids.len() > 1 {
                            crate::theme::kit::Fold::new(RichText::new(format!("One by one ({})", ids.len())).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)).id_salt(("where_modules", key)).show(ui, |ui| {
                                for (id, title) in &modules {
                                    let mut on = shown(&cfg.builtin_off, key, id);
                                    ui.horizontal(|ui| {
                                        if crate::theme::kit::checkbox(ui, &mut on, *title).changed() { set_shown(&mut cfg.builtin_off, key, &ids, id, on); }
                                        if *id != "engine" { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pick_builtin(ui, &mut cfg, id, on)); }
                                    });
                                }
                            });
                        }
                    }
                    ui.add_space(4.0);
                    f::toggle(ui, &mut cfg.builtin_views, "Also over the scene view and the running game", "Off keeps the scene view and the game at their true colours. The 'Show here' switches below also hide the background on that Engine screen.");
                });
                crate::theme::kit::section_card(ui, "Where the picture never shows", "The picture shows only on panel backgrounds and the gaps between panels. Colour and pixels must be exact in these, so they are always solid.", "lock", |ui| {
                    for (kind, label) in wallpaper::SOLIDS {
                        ui.horizontal(|ui| {
                            let (swatch, _) = ui.allocate_exact_size(vec2(24.0, 16.0), egui::Sense::hover());
                            wallpaper::solid(ui, swatch, kind);
                            ui.label(label);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                crate::theme::kit::chip(ui, "Always solid", crate::theme::Tone::Plain);
                            });
                        });
                    }
                });
                let fold_id: egui::Id = ui.scope_id().with("own_pictures_open");
                let mut open: bool = ui.data_mut(|d| d.get_temp::<bool>(fold_id)).unwrap_or(false);
                crate::theme::kit::section_card_fold(ui, &mut open, "Your own pictures", "A picture of your own for one screen; it shows as well as the background", "layers", |ui| {
                    crate::theme::kit::form_row(ui, "Strength", "How strongly your own pictures show. Left is off.", |ui| { ui.add(theme::slider(&mut cfg.opacity, 0.0..=1.0).show_value(false)); });
                    for (key, note) in wallpaper::SLOTS {
                        ui.add_space(6.0);
                        ui.label(RichText::new(note).font(egui::FontId::new(crate::theme::text::BODY, theme::medium())).color(theme::TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 112.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 4.0, theme::BACKGROUND);
                            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, theme::a(theme::SHADOW, 160)), egui::StrokeKind::Inside);
                            if let Some(tex) = wallpaper::texture(ui.ctx(), key) { let s = tex.size_vec2(); let k = (rect.width() / s.x).max(rect.height() / s.y); let uw = rect.width() / (s.x * k); let uh = rect.height() / (s.y * k); ui.painter().with_clip_rect(rect).image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2((1.0 - uw) * 0.5, (1.0 - uh) * 0.5), egui::pos2((1.0 + uw) * 0.5, (1.0 + uh) * 0.5)), theme::NO_TINT); }
                            else { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No picture", egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_MUTED); }
                            ui.vertical(|ui| {
                                let mut shown = !cfg.hidden.iter().any(|h| h == key);
                                if f::toggle(ui, &mut shown, "Show here", "Shows pictures on this screen. Off leaves the plain background, including the built-in one.") { cfg.hidden.retain(|h| h != key); if !shown { cfg.hidden.push(key.to_string()); } }
                                if key.starts_with("engine_") { ui.horizontal(|ui| { ui.label(RichText::new("Built-in background here").size(crate::theme::text::BODY).color(theme::TEXT_MUTED)); pick_builtin(ui, &mut cfg, key, true); }); }
                                ui.add_space(4.0);
                                if theme::primary_button(ui, "", "Choose a picture…", "PNG, JPG or WebP").clicked() { self.target = Some(key.to_string()); crate::ui::files::pick("customize_pick", || crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS)); }
                                if wallpaper::has(key) && theme::quiet_button(ui, "Remove", "Go back to no picture here").clicked() { wallpaper::remove(key); self.msg = "Picture removed".to_string(); }
                            });
                        });
                    }
                });
                ui.data_mut(|d| d.insert_temp(fold_id, open));
            });
            });
            });
        });
        if cfg != before {
            wallpaper::set_config(cfg);
            wallpaper::apply_look(ui.ctx());
        }
    }
}

fn builtin_name(id: &str) -> String {
    wallpaper::builtin_name(id)
}

fn pick_builtin(ui: &mut egui::Ui, cfg: &mut wallpaper::Config, key: &str, enabled: bool) {
    let current: String = cfg.builtin_by.get(key).cloned().unwrap_or_default();
    let shown: String = if current.is_empty() {
        format!(
            "Default ({})",
            if cfg.builtin_random {
                "random".to_string()
            } else if cfg.builtin.is_empty() {
                "None".to_string()
            } else {
                builtin_name(&cfg.builtin)
            }
        )
    } else if current == "none" {
        "None".to_string()
    } else {
        builtin_name(&current)
    };
    crate::theme::enabled_group(ui, enabled, "This choice is not available here", |ui| {
        crate::theme::kit::ComboBox::from_id_salt(("builtin_for", key)).selected_text(shown).width(190.0).show_ui(ui, |ui| {
            if crate::theme::kit::selectable_label(ui, current.is_empty(), "Default").clicked() {
                cfg.builtin_by.remove(key);
            }
            if crate::theme::kit::selectable_label(ui, current == "none", "None").clicked() {
                cfg.builtin_by.insert(key.to_string(), "none".to_string());
            }
            for (id, name) in wallpaper::choices_for(cfg.show_adult) {
                if crate::theme::kit::selectable_label(ui, current == id, name).clicked() {
                    cfg.builtin_by.insert(key.to_string(), id.clone());
                }
            }
        });
    });
}
