//! Work on the disk that the settings started: exporting, importing, deleting. It goes on, and the user hears how it ended, also
//! when another page or module shows by then.
use crate::Preferences;
use egui::Context;
use kiln_backdrop::Backdrop;
use kiln_settings::export::Coming;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Request, Requests};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// What such work found, for `Look`.
pub(crate) type Found = Vec<Coming>;

/// What is being done.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Doing {
    /// Into this file.
    Export(PathBuf),
    /// Looks into this file, to ask before it is imported.
    Look(PathBuf),
    Import,
    Undo,
    /// Copies pictures of the user into Kiln.
    Add,
    /// The name of what is deleted.
    Delete(String),
}

/// One at a time, because they work on the same folders.
#[derive(Debug, Default)]
pub(crate) struct Jobs {
    now: Option<(Doing, Option<Job<Result<Found>>>)>,
    /// A file that was looked into: the question whether to take it is open.
    found: Option<(PathBuf, Found)>,
    ended: u64,
}

impl Preferences {
    /// Works on a thread. Kiln waits for it before it closes. Nothing happens while other work goes on.
    pub(crate) fn start(&self, ctx: &Context, doing: Doing, work: impl FnOnce() -> Result<Found> + Send + 'static) {
        let mut jobs = self.jobs();
        if jobs.now.is_some() {
            return;
        }
        let (wake, stay) = (ctx.clone(), background::stay_open());
        let work = move || {
            let _stay = stay;
            work()
        };
        jobs.now = Some((doing, Some(background::start(move || wake.request_repaint(), work))));
    }

    /// What goes on now.
    pub(crate) fn doing(&self) -> Option<Doing> {
        self.jobs().now.as_ref().map(|(doing, _)| doing.clone())
    }

    /// Another number after each work that ended: what a page read from the disk may be old then.
    pub(crate) fn ended(&self) -> u64 {
        self.jobs().ended
    }

    /// A file that was looked into, once.
    pub(crate) fn found(&self) -> Option<(PathBuf, Found)> {
        self.jobs().found.take()
    }

    /// Says how work ended, and uses what was imported. The program calls it in every frame.
    pub fn go_on(&self, ctx: &Context, kiln: &mut Requests) {
        let mut jobs = self.jobs();
        let Some((_, job)) = &mut jobs.now else { return };
        let Some(ended) = background::take(job) else { return };
        let Some((doing, _)) = jobs.now.take() else { return };
        jobs.ended += 1;
        let name = |file: &Path| file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match (doing, ended.unwrap_or_else(|| Err(Error::other("it broke off")))) {
            (Doing::Export(file), Ok(_)) => {
                kiln.say_more(Level::Done, format!("Your settings are in {}", name(&file)), file.display().to_string());
            }
            (Doing::Look(file), Ok(coming)) => jobs.found = Some((file, coming)),
            (Doing::Import, Ok(_)) => self.imported(ctx, kiln, "The settings were imported"),
            (Doing::Undo, Ok(_)) => self.imported(ctx, kiln, "The import was undone"),
            (Doing::Add, Ok(_)) => kiln.say(Level::Done, "Your pictures are in Kiln now"),
            (Doing::Delete(what), Ok(_)) => {
                // It can have been a wallpaper.
                if let Err(e) = Backdrop::of(ctx).look_again() {
                    kiln.say_more(Level::Warning, "The choices for the wallpaper could not be read", e.to_string());
                }
                kiln.say(Level::Done, format!("{what} was removed"));
            }
            (Doing::Export(_), Err(e)) => kiln.say_more(Level::Error, "Your settings were not exported", e.to_string()),
            (Doing::Look(file), Err(e)) => {
                kiln.say_more(Level::Error, format!("{} has no settings of Kiln, or is damaged", name(&file)), e.to_string());
            }
            (Doing::Import, Err(e)) => kiln.say_more(Level::Error, "The settings were not imported. Nothing changed", e.to_string()),
            (Doing::Undo, Err(e)) => kiln.say_more(Level::Error, "The import could not be undone", e.to_string()),
            (Doing::Add, Err(e)) => kiln.say_more(Level::Error, "Not every picture could be added", e.to_string()),
            (Doing::Delete(what), Err(e)) => {
                kiln.say_more(Level::Error, format!("{what} could not be removed. Something may still use it"), e.to_string());
            }
        }
    }

    /// Uses what is in the files now.
    fn imported(&self, ctx: &Context, kiln: &mut Requests, words: &str) {
        kiln.ask(Request::LookAgain);
        let trouble = self.look_again(ctx);
        if trouble.is_empty() {
            kiln.say(Level::Done, format!("{words}. Modules that are open use theirs when Kiln starts again"));
        } else {
            kiln.say_more(Level::Warning, format!("{words}, but a part could not be read"), trouble.join("\n"));
        }
    }
}
