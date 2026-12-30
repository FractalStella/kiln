//! The page "Look": the wallpaper behind Kiln, where it shows, and the pattern on Home.
use crate::Preferences;
use crate::jobs::Doing;
use crate::screen::SETTINGS;
use egui::{Align2, Context, FontId, Key, Modifiers, RichText, Ui, vec2};
use kiln_backdrop::pictures::Wallpaper;
use kiln_backdrop::{Backdrop, Choices, HOME, Pattern, Pick};
use kiln_controls::list::view::{WIDE_TILE, drawn_tile};
use kiln_controls::menu::{self, Item};
use kiln_controls::tip::group_on_if;
use kiln_controls::{Answer, Button, DropDown, Property, Slider, Tick, dialog, section};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, NO_TINT, TEXT_MUTED, TEXT_SECONDARY, WARNING};
use kiln_look::sizes::{gap, text};
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_window::{Level, Requests};
use std::ops::RangeInclusive;

/// Why wallpapers cannot be chosen, and why files cannot be changed.
const NOT_ON: &str = "Turn on Show wallpapers first";
const BUSY: &str = "Wait until the current job is done";

/// What the user is asked about.
enum Question {
    Remove(Wallpaper),
    Reset,
}

/// The page while it is open.
#[derive(Default)]
pub(crate) struct Look {
    choosing: Option<Asked>,
    asked: Option<Question>,
}

/// Changes the choices, and says so when they could not be saved.
fn change(backdrop: &Backdrop, kiln: &mut Requests, change: impl FnOnce(&mut Choices)) {
    if let Err(e) = backdrop.change(change) {
        kiln.say_more(Level::Error, "This choice could not be saved, so nothing changed", e.to_string());
    }
}

/// A tick for one of the choices.
fn tick(ui: &mut Ui, backdrop: &Backdrop, kiln: &mut Requests, name: &str, about: &str, of: fn(&mut Choices) -> &mut bool) {
    let mut on = *of(&mut backdrop.choices());
    Property::new(name).about(about).show(ui, |ui| {
        if Tick::new(&mut on, name).bare().show(ui).changed() {
            change(backdrop, kiln, |choices| *of(choices) = on);
        }
    });
}

/// A slider for how clear something is. It shows while it is dragged, and is saved when the user lets go.
fn strength(ui: &mut Ui, kiln: &mut Requests, name: &str, about: &str, range: RangeInclusive<f32>, of: fn(&mut Choices) -> &mut f32) {
    let backdrop = Backdrop::of(ui.ctx());
    let mut value = *of(&mut backdrop.choices());
    Property::new("Strength").about(about).show(ui, |ui| {
        let slider = Slider::new(&mut value, range, name).percent().bare().show(ui);
        if slider.dragged() {
            backdrop.try_out(|choices| *of(choices) = value);
        } else if slider.changed() || slider.drag_stopped() {
            change(&backdrop, kiln, |choices| *of(choices) = value);
        }
    });
}

impl Look {
    /// Another page is shown: what was asked on this one is forgotten.
    pub fn leave(&mut self) {
        self.asked = None;
    }

    pub fn show(&mut self, ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
        let backdrop = Backdrop::of(ui.ctx());
        section::heading(ui, "Wallpaper");
        tick(ui, &backdrop, kiln, "Show wallpapers", "Behind the panels of Kiln", |choices| &mut choices.on);
        let on = backdrop.choices().on;
        group_on_if(ui, on, NOT_ON, |ui| {
            self.pictures(ui, preferences, &backdrop, kiln);
            strength(ui, kiln, "Strength of the wallpaper", "At 0 % it does not show", 0.0..=1.0, |choices| &mut choices.strength);
            random(ui, preferences, &backdrop, kiln);
            tick(ui, &backdrop, kiln, "Adult pictures", "Shows them in the list above", |choices| &mut choices.adult);
        });

        section::heading(ui, "Where it shows");
        group_on_if(ui, on, NOT_ON, |ui| {
            place(ui, &backdrop, kiln, HOME, "Home");
            for module in preferences.modules() {
                place(ui, &backdrop, kiln, module.id, module.title);
            }
        });
        ui.label(RichText::new("Canvases, 3D views, colours, code and text fields are always plain.").color(TEXT_MUTED));

        section::heading(ui, "Pattern on Home");
        tick(ui, &backdrop, kiln, "Show the pattern", "Faint and warm, behind the whole page", |choices| &mut choices.has_pattern);
        group_on_if(ui, backdrop.choices().has_pattern, "Turn on Show the pattern first", |ui| {
            patterns(ui, &backdrop, kiln);
            ui.add_space(gap::S);
            strength(ui, kiln, "Strength of the pattern", "How clear it is", 0.2..=2.0, |choices| &mut choices.pattern_strength);
        });
        tick(ui, &backdrop, kiln, "Sparks", "A few rise from the bottom of Home", |choices| &mut choices.sparks);

        section::heading(ui, "Start again");
        Property::new("Reset the look").about("Everything on this page goes back to how Kiln comes. Your pictures stay").show(ui, |ui| {
            let is_changed = backdrop.choices() != Choices::default();
            let reset = Button::new("Reset…").with_icon(Icon::Reset).on_if(is_changed).why_off("Nothing is changed");
            if reset.show(ui).clicked() {
                self.asked = Some(Question::Reset);
            }
        });
        self.ask(ui.ctx(), preferences, &backdrop, kiln);
    }

    /// Goes on when the user chose pictures, also while another page shows.
    pub fn chosen(&mut self, ctx: &Context, preferences: &Preferences) {
        // While other work goes on, the answer waits.
        if preferences.doing().is_none()
            && let Some(files) = Asked::answer(&mut self.choosing).filter(|files| !files.is_empty())
        {
            let backdrop = Backdrop::of(ctx);
            preferences.start(ctx, Doing::Add, move || backdrop.add(&files).map(|()| vec![]));
        }
    }

    /// The wallpapers to click: one, or those that chance picks from.
    fn pictures(&mut self, ui: &mut Ui, preferences: &Preferences, backdrop: &Backdrop, kiln: &mut Requests) {
        let ctx = ui.ctx().clone();
        let (choices, everywhere) = (backdrop.choices(), backdrop.everywhere());
        let is_free = preferences.doing().is_none();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap::M, gap::M);
            group_on_if(ui, !choices.random, "Chance picks from the pictures. Click those it may take", |ui| {
                let is_picked = !choices.random && everywhere.is_none();
                if drawn_tile(ui, "None", WIDE_TILE, is_picked, |p, room| _ = p.rect_filled(room, 0.0, BACKGROUND)).clicked() {
                    change(backdrop, kiln, |choices| choices.picture = None);
                }
            });
            for one in backdrop.offered() {
                let is_picked = if choices.random { choices.pool.contains(&one.id) } else { everywhere.as_ref() == Some(&one.id) };
                let tile = drawn_tile(ui, &one.name, WIDE_TILE, is_picked, |p, room| {
                    if let Some(picture) = backdrop.small(&ctx, &one.id) {
                        let part = kiln_backdrop::middle_of(picture.resolution_vec2(), room.size());
                        p.image(picture.id(), room, part, NO_TINT);
                    } else if backdrop.is_broken(&one.id) {
                        p.text(room.center(), Align2::CENTER_CENTER, "Cannot be opened", FontId::proportional(text::SMALL), WARNING);
                    }
                });
                if one.is_own {
                    menu::right_click(&tile, |ui| {
                        let remove = Item::new("Remove…").keys("Delete").icon(Icon::Delete).removes();
                        if remove.on_if(is_free).why_off(BUSY).show(ui).clicked() {
                            self.asked = Some(Question::Remove(one.clone()));
                            ui.close();
                        }
                    });
                    if is_free && tile.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                        self.asked = Some(Question::Remove(one.clone()));
                    }
                }
                if tile.clicked() {
                    change(backdrop, kiln, |choices| match (choices.random, is_picked) {
                        (true, true) => choices.pool.retain(|id| *id != one.id),
                        (true, false) => choices.pool.push(one.id.clone()),
                        (false, _) => choices.picture = Some(one.id.clone()),
                    });
                }
            }
        });
        ui.add_space(gap::S);
        Property::new("Your own pictures")
            .about("Kiln copies them, and they join the ones above. Remove one with a right click or Delete")
            .show(ui, |ui| {
                let is_free = is_free && self.choosing.is_none();
                let name = if preferences.doing() == Some(Doing::Add) { "Adding…" } else { "Add pictures…" };
                if Button::new(name).with_icon(Icon::Plus).on_if(is_free).why_off(BUSY).show(ui).clicked() {
                    self.choosing = Some(Choose::files("Add wallpapers").types("Pictures", &kiln_pictures::open::EXTS).ask(&ctx));
                }
            });
    }

    /// Asks before a picture goes, or all choices.
    fn ask(&mut self, ctx: &Context, preferences: &Preferences, backdrop: &Backdrop, kiln: &mut Requests) {
        let (title, words, icon, verb) = match &self.asked {
            None => return,
            Some(Question::Remove(one)) => {
                let words = "Kiln's copy of it is deleted. This cannot be undone.";
                (format!("Remove {}?", one.name), words, Icon::Delete, "Remove")
            }
            Some(Question::Reset) => {
                let words = "Every choice on this page goes back to how Kiln comes, adult pictures and sparks too. Your pictures stay.";
                ("Reset the look?".into(), words, Icon::Reset, "Reset")
            }
        };
        match dialog::confirm(ctx, &title, words, icon, verb) {
            Answer::Waiting => return,
            Answer::Main => match self.asked.take() {
                Some(Question::Remove(one)) => {
                    let backdrop = Backdrop::of(ctx);
                    preferences.start(ctx, Doing::Delete(one.name), move || backdrop.remove(&one.id).map(|()| vec![]));
                }
                Some(Question::Reset) => change(backdrop, kiln, |choices| *choices = Choices::default()),
                None => {}
            },
            _ => {}
        }
        self.asked = None;
    }
}

/// Whether chance picks the wallpaper, and what it picks from.
fn random(ui: &mut Ui, preferences: &Preferences, backdrop: &Backdrop, kiln: &mut Requests) {
    let about = "Home and each module get one of the chosen pictures, a new one each time. Click a picture to add it or take it out";
    let mut on = backdrop.choices().random;
    Property::new("Pick by chance").about(about).show(ui, |ui| {
        if Tick::new(&mut on, "Pick by chance").bare().show(ui).changed() {
            let all = if backdrop.pool().is_empty() { backdrop.offered() } else { vec![] };
            change(backdrop, kiln, |choices| {
                choices.random = on;
                if on && !all.is_empty() {
                    choices.pool = all.into_iter().map(|one| one.id).collect();
                }
            });
        }
        if !on {
            return;
        }
        let chosen = backdrop.pool().len();
        let why = if chosen < 2 { "Choose more pictures above first" } else { "Every place has a wallpaper of its own" };
        let is_used = preferences.modules().iter().map(|module| module.id).chain([HOME]).any(|place| backdrop.pick(place) == Pick::Same);
        if Button::new("Pick new ones").on_if(chosen > 1 && is_used).why_off(why).show(ui).clicked() {
            backdrop.draw_again(SETTINGS.id);
        }
        let (words, ink) = if chosen == 0 { ("None chosen".into(), WARNING) } else { (format!("From {chosen}"), TEXT_SECONDARY) };
        ui.label(RichText::new(words).color(ink));
    });
}

/// The wallpaper of a module or of Home.
fn place(ui: &mut Ui, backdrop: &Backdrop, kiln: &mut Requests, id: &str, name: &str) {
    let offered = backdrop.offered();
    let picks: Vec<Pick> = [Pick::Same, Pick::Nothing].into_iter().chain(offered.iter().map(|one| Pick::Picture(one.id.clone()))).collect();
    let names = ["As chosen above", "None"].into_iter().chain(offered.iter().map(|one| one.name.as_str()));
    let list: Vec<(usize, &str)> = names.enumerate().collect();
    let mut at = picks.iter().position(|one| *one == backdrop.pick(id)).unwrap_or(0);
    Property::new(name).page_row().show(ui, |ui| {
        if DropDown::new(format!("Wallpaper of {name}"), "").pick(ui, &mut at, &list).changed() {
            change(backdrop, kiln, |choices| _ = choices.places.insert(id.into(), picks[at].clone()));
        }
    });
}

/// The patterns to click.
fn patterns(ui: &mut Ui, backdrop: &Backdrop, kiln: &mut Requests) {
    let now = backdrop.choices().pattern;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap::M, gap::M);
        for pattern in Pattern::ALL {
            let tile = drawn_tile(ui, pattern.name(), WIDE_TILE, pattern == now, |p, room| {
                p.rect_filled(room, 0.0, BACKGROUND);
                pattern.show_small(p, room);
            });
            if tile.clicked() {
                change(backdrop, kiln, |choices| choices.pattern = pattern);
            }
        }
    });
}
