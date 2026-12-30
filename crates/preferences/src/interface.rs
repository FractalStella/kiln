//! The choices for the whole interface, and what the program tells the settings.
use crate::about::About;
use egui::{Context, Id, Ui};
use kiln_commands::help::Chapter;
use kiln_commands::{Fixed, Keys};
use kiln_controls::choice::{self, Choice};
use kiln_controls::{DropDown, Property, Tick, section};
use kiln_look::{Density, Icon, fonts};
use kiln_panels::Fit;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{self, Loaded};
use kiln_window::{Level, Requests, zoom};
use serde::{Deserialize, Serialize};
use std::io::Result;
use std::path::PathBuf;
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
}

impl Default for Interface {
    fn default() -> Self {
        Interface { density: Density::default(), ligatures: true, fit: Fit::default() }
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
    interface: Mutex<Interface>,
    /// The page with the keys was asked for: those of this module, or of all.
    keys_of: Mutex<Option<Option<&'static str>>>,
}

impl Preferences {
    /// Reads the choices, uses them, and lets the screen find them. `kiln_look::apply` comes first. The second value is what went
    /// wrong, in words and as the system said it.
    pub fn share(ctx: &Context, folders: Folders, about: About, modules: Vec<Chapter>) -> (Arc<Preferences>, Option<(String, String)>) {
        let (interface, trouble) = match kept::load::<Interface>(&folders.settings.join(FILE)) {
            Ok(Loaded { value, damaged: None }) => (value, None),
            Ok(Loaded { value, damaged: Some(old) }) => (value, Some((damaged_words(), old.display().to_string()))),
            Err(e) => (Interface::default(), Some(("Your choices for text and panels cannot be read".into(), e.to_string()))),
        };
        interface.apply(Interface::default(), ctx);
        let shared = Arc::new(Preferences { folders, about, modules, interface: Mutex::new(interface), keys_of: Mutex::default() });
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
        *lock(&self.interface)
    }

    /// Changes a choice, uses it and saves it. When it cannot be saved it is still used until Kiln closes.
    fn change(&self, ctx: &Context, change: impl Fn(&mut Interface)) -> Result<()> {
        let before = self.interface();
        let mut now = before;
        change(&mut now);
        *lock(&self.interface) = now;
        now.apply(before, ctx);
        kept::change(&self.folders.settings.join(FILE), change).map(|_| ())
    }

    /// Reads again what this folder and the keys keep, after an import. Gives where damaged files are now.
    pub(crate) fn look_again(&self, ctx: &Context) -> Result<Vec<PathBuf>> {
        let Loaded { value, damaged } = kept::load::<Interface>(&self.folders.settings.join(FILE))?;
        let before = std::mem::replace(&mut *lock(&self.interface), value);
        value.apply(before, ctx);
        Ok(damaged.into_iter().chain(Keys::of(ctx).look_again()?).collect())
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
fn say(result: Result<()>, kiln: &mut Requests) {
    if let Err(e) = result {
        kiln.say_more(Level::Error, "This choice was not saved. Kiln uses it until it closes", e.to_string());
    }
}

/// The page "Text and size".
pub(crate) fn text_page(ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
    let ctx = ui.ctx().clone();
    let Interface { mut density, mut ligatures, .. } = preferences.interface();
    section::heading(ui, "Size");
    Property::new("Density").about("How close rows and controls stand").show(ui, |ui| {
        let list = [
            Choice::icon(Density::Compact, Icon::RowsCompact, "Compact").tip("Tighter rows, so more fits on the screen"),
            Choice::icon(Density::Comfortable, Icon::Rows, "Comfortable").tip("The usual room between things"),
            Choice::icon(Density::Large, Icon::RowsLarge, "Large").tip("More room between things"),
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
    Property::new("Panels in a small window").about(fit.tip()).show(ui, |ui| {
        let list = Fit::ALL.map(|fit| Choice::new(fit, fit.name()).tip(fit.tip()));
        if choice::even_row(ui, &mut fit, &list) {
            say(preferences.change(&ctx, |interface| interface.fit = fit), kiln);
        }
    });
}
