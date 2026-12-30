//! The page "Your settings": taking them to another computer in a file, and back.
use crate::Preferences;
use crate::jobs::{Doing, Found};
use egui::{Context, RichText, Ui};
use kiln_base::text::count;
use kiln_controls::{Answer, Button, Dialog, Property, Tick, dialog, section};
use kiln_look::Icon;
use kiln_look::colours::TEXT_SECONDARY;
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_settings::export::Coming;
use std::path::PathBuf;

/// The name of a new file.
const NAME: &str = "Kiln settings.zip";
const BUSY: &str = "Wait until the current job is done";

/// The question whether to take what is in a file.
struct Offer {
    file: PathBuf,
    coming: Found,
    with_library: bool,
}

/// The page while it is open.
#[derive(Default)]
pub(crate) struct Yours {
    leave_library: bool,
    choosing_place: Option<Asked>,
    choosing_file: Option<Asked>,
    offer: Option<Offer>,
    asks_undo: bool,
    /// Whether there is an import to undo, and after how many jobs that was looked up.
    can_undo: Option<(bool, u64)>,
}

/// How many files in an export are settings, or are the library, and how many of them replace one of the user.
fn counts(coming: &[Coming], library: bool) -> (usize, usize) {
    let of = coming.iter().filter(|file| file.path.starts_with("library") == library);
    of.fold((0, 0), |(all, there), file| (all + 1, there + usize::from(file.is_there)))
}

impl Yours {
    /// Another page is shown: what was asked on this one is forgotten.
    pub fn leave(&mut self) {
        (self.offer, self.asks_undo, self.can_undo) = (None, false, None);
    }

    pub fn show(&mut self, ui: &mut Ui, preferences: &Preferences) {
        let ctx = ui.ctx().clone();
        let doing = preferences.doing();
        let free = doing.is_none() && self.choosing_place.is_none() && self.choosing_file.is_none();
        let ended = preferences.ended();
        let can_undo = match self.can_undo {
            Some((can, at)) if at == ended => can,
            _ => preferences.folders.can_undo_import(),
        };
        self.can_undo = Some((can_undo, ended));

        section::heading(ui, "Another computer");
        Property::new("With your library").about("What you made or brought in for all projects. It can be large").show(ui, |ui| {
            let mut library = !self.leave_library;
            Tick::new(&mut library, "With your library").bare().show(ui);
            self.leave_library = !library;
        });
        let about = "Your choices, keys and favourites. Nothing private is in the file";
        Property::new("Save to a file").about(about).show(ui, |ui| {
            let name = if matches!(doing, Some(Doing::Export(_))) { "Exporting…" } else { "Export…" };
            if Button::new(name).with_icon(Icon::Export).on_if(free).why_off(BUSY).show(ui).clicked() {
                self.choosing_place = Some(Choose::save("Export your settings", NAME).types("Kiln settings", &["zip"]).ask(&ctx));
            }
        });
        Property::new("Import from a file").about("Kiln shows what is in it first").show(ui, |ui| {
            let name = if matches!(doing, Some(Doing::Look(_) | Doing::Import)) { "Importing…" } else { "Import…" };
            if Button::new(name).with_icon(Icon::Import).on_if(free).why_off(BUSY).show(ui).clicked() {
                self.choosing_file = Some(Choose::file("Import settings").types("Kiln settings", &["zip"]).ask(&ctx));
            }
        });
        Property::new("Undo the last import").about("Your settings from before it come back").show(ui, |ui| {
            let name = if doing == Some(Doing::Undo) { "Undoing…" } else { "Undo import…" };
            let why = if can_undo { BUSY } else { "There is no import to undo" };
            self.asks_undo |= Button::new(name).with_icon(Icon::Undo).on_if(free && can_undo).why_off(why).show(ui).clicked();
        });
        if let Some((file, coming)) = preferences.found() {
            self.offer = Some(Offer { file, coming, with_library: true });
        }
        self.ask(&ctx, preferences);
        self.ask_undo(&ctx, preferences);
    }

    /// Goes on when the user chose a file, also while another page shows.
    pub fn chosen(&mut self, ctx: &Context, preferences: &Preferences) {
        if let Some(file) = Asked::answer(&mut self.choosing_place).and_then(|files| files.into_iter().next()) {
            let (folders, to, with_library) = (preferences.folders.clone(), file.clone(), !self.leave_library);
            preferences.start(ctx, Doing::Export(file), move || folders.export(&to, with_library).map(|()| vec![]));
        }
        if let Some(file) = Asked::answer(&mut self.choosing_file).and_then(|files| files.into_iter().next()) {
            let (folders, from) = (preferences.folders.clone(), file.clone());
            preferences.start(ctx, Doing::Look(file), move || folders.look_into(&from));
        }
    }

    /// Shows what a file would bring, and imports it after a yes.
    fn ask(&mut self, ctx: &Context, preferences: &Preferences) {
        let Some(mut offer) = self.offer.take() else { return };
        let ((settings, replaced), (library, library_replaced)) = (counts(&offer.coming, false), counts(&offer.coming, true));
        let line = |ui: &mut Ui, all: usize, there: usize, what: &str| {
            let replaces = match there {
                0 => "none replaces yours".to_owned(),
                1 => "1 replaces yours".to_owned(),
                _ => format!("{there} replace yours"),
            };
            ui.label(RichText::new(format!("{}, {replaces}.", count(all, what))).color(TEXT_SECONDARY));
        };
        let answer = Dialog::new("Import settings").main("Import").icon(Icon::Import).show(ctx, |ui, _| {
            line(ui, settings, replaced, "file with settings");
            if library > 0 {
                line(ui, library, library_replaced, "file for your library");
                Tick::new(&mut offer.with_library, "Import the library too").show(ui);
            }
            ui.label(RichText::new("You can undo the import on this page.").color(TEXT_SECONDARY));
        });
        match answer {
            Answer::Waiting => self.offer = Some(offer),
            Answer::Main => {
                let (Offer { file, with_library, .. }, folders) = (offer, preferences.folders.clone());
                preferences.start(ctx, Doing::Import, move || folders.import(&file, with_library).map(|()| vec![]));
            }
            _ => {}
        }
    }

    /// Asks before an import is undone.
    fn ask_undo(&mut self, ctx: &Context, preferences: &Preferences) {
        if !self.asks_undo {
            return;
        }
        let question = "Settings and library go back to how they were before the import. What you changed since then is lost.";
        match dialog::confirm(ctx, "Undo the last import?", question, Icon::Undo, "Undo import") {
            Answer::Waiting => return,
            Answer::Main => {
                let folders = preferences.folders.clone();
                preferences.start(ctx, Doing::Undo, move || folders.undo_import().map(|()| vec![]));
            }
            _ => {}
        }
        self.asks_undo = false;
    }
}
