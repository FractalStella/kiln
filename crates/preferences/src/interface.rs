//! The choices for the whole interface, and what the program tells the settings.
use crate::about::About;
use crate::jobs::Jobs;
use egui::{Context, Id, Ui};
use kiln_backdrop::Backdrop;
use kiln_commands::help::Chapter;
use kiln_commands::{Fixed, Keys};
use kiln_controls::choice::{self, Choice};
use kiln_controls::{DropDown, Property, Tick, section};
use kiln_look::{Density, Icon, fonts};
use kiln_panels::Fit;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use kiln_window::{Level, Requests, zoom};
use serde::{Deserialize, Serialize};
use std::io::{Error, Result};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The file in `settings/`.
const FILE: &str = "interface.json";

/// What the user chose for all of Kiln.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub density: Density,
    /// Joins pairs such as `->` into one sign.
    pub ligatures: bool,
    pub fit: Fit,
    /// Whether to hear of new betas of Kiln. Nothing leaves it to the Kiln that runs: a beta does.
    pub betas: Option<bool>,
}

impl Default for Interface {
    fn default() -> Self {
        Interface { density: Density::default(), ligatures: true, fit: Fit::default(), betas: None }
    }
}

impl Interface {
    /// Uses these choices from now on. `before` is what was used until now: loading the fonts takes a moment.
    fn apply(self, before: Interface, ctx: &Context) {
        self.density.apply(ctx);
        self.fit.apply(ctx);
        if self.ligatures != before.ligatures {
            fonts::load(ctx, self.ligatures);
        }
    }
}

/// What the settings work with. The program makes it once and shares it with every window.
#[derive(Debug)]
pub struct Preferences {
    pub(crate) folders: Folders,
    pub(crate) about: About,
    /// The modules, for the page with the keys.
    modules: Vec<Chapter>,
    /// None when the file could not even be opened: the choices cannot be saved then.
    interface: Option<Kept<Interface>>,
    /// The page with the keys was asked for: those of this module, or of all.
    keys_of: Mutex<Option<Option<&'static str>>>,
    jobs: Mutex<Jobs>,
}

impl Preferences {
    /// Reads the choices, uses them, and lets the screen find them. `kiln_look::apply` and `Backdrop::share` come first. The second value is what went
    /// wrong, in words and as the system said it.
    pub fn share(ctx: &Context, folders: Folders, about: About, modules: Vec<Chapter>) -> (Arc<Preferences>, Option<(String, String)>) {
        let (interface, trouble) = match Kept::<Interface>::open(folders.settings.join(FILE)) {
            Ok(Loaded { value, damaged: None }) => (Some(value), None),
            Ok(Loaded { value, damaged: Some(old) }) => (Some(value), Some((damaged_words(), old.display().to_string()))),
            Err(e) => (None, Some(("Your choices for text and panels cannot be read".into(), e.to_string()))),
        };
        let shared = Arc::new(Preferences { folders, about, modules, interface, keys_of: Mutex::default(), jobs: Mutex::default() });
        shared.interface().apply(Interface::default(), ctx);
        ctx.data_mut(|d| d.insert_temp(Id::NULL, shared.clone()));
        (shared, trouble)
    }

    /// The one that was shared.
    pub(crate) fn of(ctx: &Context) -> Arc<Preferences> {
        ctx.data(|d| d.get_temp(Id::NULL)).expect("the program shares the preferences when it starts")
    }

    /// Shows the keys of a module, or of all, when the screen is drawn next.
    pub fn turn_to_keys(&self, of: Option<&'static str>) {
        *lock(&self.keys_of) = Some(of);
    }

    /// Whose keys were asked for, once.
    pub(crate) fn asked_keys(&self) -> Option<Option<&'static str>> {
        lock(&self.keys_of).take()
    }

    /// The modules whose keys can be changed.
    pub fn modules(&self) -> &[Chapter] {
        &self.modules
    }

    /// The choices in use.
    pub fn interface(&self) -> Interface {
        self.interface.as_ref().map(|kept| *kept.get()).unwrap_or_default()
    }

    /// Whether the user hears of new betas, and not only of finished versions.
    pub fn hears_of_betas(&self) -> bool {
        self.interface().betas.unwrap_or(self.is_beta())
    }

    /// Whether the Kiln that runs is one.
    fn is_beta(&self) -> bool {
        self.about.version.contains('-')
    }

    /// Chooses that. What this Kiln does by itself is no choice.
    pub(crate) fn hear_of_betas(&self, ctx: &Context, betas: bool) -> Result<()> {
        let chosen = (betas != self.is_beta()).then_some(betas);
        self.change(ctx, |interface| interface.betas = chosen)
    }

    pub(crate) fn jobs(&self) -> MutexGuard<'_, Jobs> {
        lock(&self.jobs)
    }

    /// Changes a choice, saves it and uses it. Nothing changes when it cannot be saved.
    fn change(&self, ctx: &Context, change: impl FnOnce(&mut Interface)) -> Result<()> {
        let kept = self.interface.as_ref().ok_or_else(|| Error::other(format!("{FILE} could not be read when Kiln started")))?;
        let before = *kept.get();
        kept.change(change)?;
        kept.get().apply(before, ctx);
        Ok(())
    }

    /// Reads again what this folder and the keys keep, after an import. Gives what could not be read: why, or where the damaged
    /// file is now.
    pub(crate) fn look_again(&self, ctx: &Context) -> Vec<String> {
        let before = self.interface();
        let read = [self.interface.as_ref().map_or(Ok(None), Kept::look_again), Keys::of(ctx).look_again(), Backdrop::of(ctx).look_again()];
        self.interface().apply(before, ctx);
        let trouble = read.into_iter().filter_map(|read| match read {
            Ok(damaged) => damaged.map(|file| file.display().to_string()),
            Err(e) => Some(e.to_string()),
        });
        trouble.collect()
    }
}

/// What the user reads when the file was damaged.
fn damaged_words() -> String {
    "Your choices for text and panels could not be read, so Kiln starts without them. The old file is kept".into()
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Says that a choice was not saved.
pub(crate) fn say(result: Result<()>, kiln: &mut Requests) {
    if let Err(e) = result {
        kiln.say_more(Level::Error, "This choice could not be saved, so nothing changed", e.to_string());
    }
}

/// The page "Text and size".
pub(crate) fn text_page(ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
    let ctx = ui.ctx().clone();
    let Interface { mut density, mut ligatures, .. } = preferences.interface();
    section::heading(ui, "Size");
    Property::new("Density").about("How close rows and controls stand").show(ui, |ui| {
        let list = [
            Choice::new(Density::Compact, "Compact").with_icon(Icon::RowsCompact).tip("Tighter rows, so more fits on the screen"),
            Choice::new(Density::Comfortable, "Comfortable").with_icon(Icon::Rows).tip("The usual room between things"),
            Choice::new(Density::Large, "Large").with_icon(Icon::RowsLarge).tip("More room between things"),
        ];
        if choice::even_row(ui, &mut density, &list) {
            say(preferences.change(&ctx, |interface| interface.density = density), kiln);
        }
    });
    let keys = format!("Text and controls. {} and {} also change it", Fixed::Larger.keys(), Fixed::Smaller.keys());
    Property::new("Interface size").about(&keys).show(ui, |ui| {
        // The window keeps it: it is right for the screen of this computer, so it does not go into an export.
        let now = zoom::percent(&ctx);
        let names: Vec<(u32, String)> = zoom::sizes().map(|size| (size, format!("{size}%"))).collect();
        let list: Vec<(u32, &str)> = names.iter().map(|(size, name)| (*size, name.as_str())).collect();
        let mut picked = now;
        if DropDown::new("Interface size", format!("{now}%")).pick(ui, &mut picked, &list).changed() {
            zoom::set(&ctx, picked);
        }
    });
    section::heading(ui, "Text");
    Property::new("Ligatures").about("Join pairs such as -> and != into one sign, everywhere").show(ui, |ui| {
        if Tick::new(&mut ligatures, "Ligatures").bare().tip("Turn it off to see every character you typed").show(ui).changed() {
            say(preferences.change(&ctx, |interface| interface.ligatures = ligatures), kiln);
        }
    });
}

/// The page "Panels and layout".
pub(crate) fn panels_page(ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
    let ctx = ui.ctx().clone();
    let mut fit = preferences.interface().fit;
    section::heading(ui, "Window");
    Property::new("Panels in a small window").about("What they do when there is little room").show(ui, |ui| {
        let list = Fit::ALL.map(|fit| Choice::new(fit, fit.name()).tip(fit.tip()));
        if choice::even_row(ui, &mut fit, &list) {
            say(preferences.change(&ctx, |interface| interface.fit = fit), kiln);
        }
    });
}
