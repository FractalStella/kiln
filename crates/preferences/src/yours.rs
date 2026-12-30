//! The page "Your settings": taking them to another computer in a file, and back.
use crate::Preferences;
use egui::{Context, RichText, Ui};
use kiln_base::text::count;
use kiln_controls::{Answer, Button, Dialog, Property, Tick, section};
use kiln_look::Icon;
use kiln_look::colours::TEXT_SECONDARY;
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_settings::export::Coming;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Requests};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// The name of a new file.
const NAME: &str = "Kiln settings.zip";
const BUSY: &str = "Wait until the current job is done";

/// Work on the disk that is going on.
enum Doing {
    Export(PathBuf),
    Look(PathBuf),
    Import,
    Undo,
}

/// What such work found, for `Look`.
type Found = Vec<Coming>;

/// A file that was looked into: the question whether to take it is open.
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
    job: Option<Job<Result<Found>>>,
    doing: Option<Doing>,
    offer: Option<Offer>,
}

/// How many files in an export are settings, or are the library, and how many of them replace one of the user.
fn counts(coming: &[Coming], library: bool) -> (usize, usize) {
    let of = coming.iter().filter(|file| file.path.starts_with("library") == library);
    of.fold((0, 0), |(all, there), file| (all + 1, there + usize::from(file.is_there)))
}

impl Yours {
    pub fn show(&mut self, ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
        let ctx = ui.ctx().clone();
        self.take(&ctx, preferences, kiln);
        let free = self.job.is_none() && self.choosing_place.is_none() && self.choosing_file.is_none();
        section::heading(ui, "Take them along");
        let about = "Your choices, keys and favourites, for another computer. Nothing private is in the file";
        Property::new("Save to a file").about(about).show(ui, |ui| {
            if Button::new("Export…").with_icon(Icon::Export).on_if(free).why_off(BUSY).show(ui).clicked() {
                self.choosing_place = Some(Choose::save("Export your settings", NAME).types("Kiln settings", &["zip"]).ask(&ctx));
            }
            let mut library = !self.leave_library;
            Tick::new(&mut library, "With your library").tip("What you made or brought in for all projects. It can be large").show(ui);
            self.leave_library = !library;
        });
        Property::new("Bring from a file").about("Kiln shows what is in it first").show(ui, |ui| {
            if Button::new("Import…").with_icon(Icon::Import).on_if(free).why_off(BUSY).show(ui).clicked() {
                self.choosing_file = Some(Choose::file("Import settings").types("Kiln settings", &["zip"]).ask(&ctx));
            }
        });
        if preferences.folders.can_undo_import() {
            let about = "Your settings from before it come back. What you changed since then is lost";
            Property::new("Undo the last import").about(about).show(ui, |ui| {
                if Button::new("Undo import").with_icon(Icon::Undo).on_if(free).why_off(BUSY).show(ui).clicked() {
                    self.start(&ctx, preferences, Doing::Undo, |folders| folders.undo_import().map(|()| vec![]));
                }
            });
        }
        self.ask(&ctx, preferences);
    }

    /// Goes on when the user chose a file, or when work ended.
    fn take(&mut self, ctx: &Context, preferences: &Preferences, kiln: &mut Requests) {
        if let Some(file) = Asked::answer(&mut self.choosing_place).and_then(|files| files.into_iter().next()) {
            let (to, with_library) = (file.clone(), !self.leave_library);
            self.start(ctx, preferences, Doing::Export(file), move |folders| folders.export(&to, with_library).map(|()| vec![]));
        }
        if let Some(file) = Asked::answer(&mut self.choosing_file).and_then(|files| files.into_iter().next()) {
            let from = file.clone();
            self.start(ctx, preferences, Doing::Look(file), move |folders| folders.look_into(&from));
        }
        let Some(ended) = background::take(&mut self.job) else { return };
        let ended = ended.unwrap_or_else(|| Err(Error::other("it broke off")));
        let Some(doing) = self.doing.take() else { return };
        let name = |file: &Path| file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match (doing, ended) {
            (Doing::Export(file), Ok(_)) => {
                kiln.say_more(Level::Done, format!("Your settings are in {}", name(&file)), file.display().to_string());
            }
            (Doing::Look(file), Ok(coming)) => self.offer = Some(Offer { file, coming, with_library: true }),
            (Doing::Import, Ok(_)) => self.changed(ctx, preferences, kiln, "The settings were imported"),
            (Doing::Undo, Ok(_)) => self.changed(ctx, preferences, kiln, "The import was undone"),
            (Doing::Export(_), Err(e)) => kiln.say_more(Level::Error, "Your settings were not exported", e.to_string()),
            (Doing::Look(file), Err(e)) => {
                kiln.say_more(Level::Error, format!("{} has no settings of Kiln, or is damaged", name(&file)), e.to_string());
            }
            (Doing::Import, Err(e)) => kiln.say_more(Level::Error, "The settings were not imported. Nothing changed", e.to_string()),
            (Doing::Undo, Err(e)) => kiln.say_more(Level::Error, "The import could not be undone", e.to_string()),
        }
    }

    /// Uses what is in the files now.
    fn changed(&self, ctx: &Context, preferences: &Preferences, kiln: &mut Requests, words: &str) {
        match preferences.look_again(ctx) {
            Ok(damaged) if damaged.is_empty() => {
                kiln.say(Level::Done, format!("{words}. Modules that are open use theirs when Kiln starts again"));
            }
            Ok(damaged) => {
                let files: Vec<_> = damaged.iter().map(|file| file.display().to_string()).collect();
                kiln.say_more(Level::Warning, format!("{words}, but a part could not be read"), files.join("\n"));
            }
            Err(e) => kiln.say_more(Level::Warning, format!("{words}. Start Kiln again to use them"), e.to_string()),
        }
    }

    /// Works on a thread. Kiln waits for it before it closes.
    fn start(
        &mut self,
        ctx: &Context,
        preferences: &Preferences,
        doing: Doing,
        work: impl FnOnce(kiln_settings::folders::Folders) -> Result<Found> + Send + 'static,
    ) {
        let (wake, folders, stay) = (ctx.clone(), preferences.folders.clone(), background::stay_open());
        self.doing = Some(doing);
        self.job = Some(background::start(
            move || wake.request_repaint(),
            move || {
                let _stay = stay;
                work(folders)
            },
        ));
    }

    /// Shows what a file would bring, and imports it after a yes.
    fn ask(&mut self, ctx: &Context, preferences: &Preferences) {
        let Some(mut offer) = self.offer.take() else { return };
        let ((settings, replaced), (library, library_replaced)) = (counts(&offer.coming, false), counts(&offer.coming, true));
        let line = |ui: &mut Ui, all: usize, there: usize, what: &str| {
            let replaces = if there == 0 { "none replaces yours".to_owned() } else { format!("{there} replace yours") };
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
                let Offer { file, with_library, .. } = offer;
                self.start(ctx, preferences, Doing::Import, move |folders| folders.import(&file, with_library).map(|()| vec![]));
            }
            _ => {}
        }
    }
}
