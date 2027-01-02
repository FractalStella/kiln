//! Leaving work that is not saved: the question before something closes, the safety copies, and what a Kiln that crashed left.
use crate::disk::stamp;
use crate::files::name_of;
use crate::messages::Level;
use crate::open::OpenProject;
use crate::window::KilnWindow;
use egui::{Context, RichText, ScrollArea, Ui, ViewportCommand, ViewportId};
use kiln_base::time::{ago, unix_now};
use kiln_controls::{Answer, Dialog};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::text;
use kiln_nodes::grid;
use std::path::PathBuf;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// How often there is a safety copy of what is not saved.
const COPY_EVERY: Duration = Duration::from_secs(2 * 60);
/// The names in a question scroll from this height on.
const NAMES: f32 = 200.0;

/// What closes the project.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    /// Changes to the project in this folder, or to none.
    Project(Option<PathBuf>),
    /// Changes to this file, which is in no project.
    File(PathBuf),
    Quit,
    /// Kiln closes and starts again.
    Restart,
}

/// Something that waits until work is saved or thrown away.
pub(crate) struct Leaving {
    act: Act,
    /// The user was asked, and wants it saved first.
    saves: bool,
}

impl Leaving {
    pub fn is_asking(&self) -> bool {
        !self.saves
    }
}

impl KilnWindow {
    fn has_unsaved(&self) -> bool {
        self.open.as_ref().is_some_and(OpenProject::has_unsaved)
    }
    fn is_saving(&self) -> bool {
        self.open.as_ref().is_some_and(OpenProject::is_saving) || self.single.as_ref().is_some_and(|single| single.is_written())
    }

    /// Does `act`, after a question when work would be lost.
    pub(crate) fn leave(&mut self, act: Act, ctx: &Context) {
        if self.leaving.as_ref().is_some_and(Leaving::is_asking) {
            return;
        }
        if let Some(open) = &mut self.open {
            open.finish();
        }
        // A file that is still written must not be cut off, and when that fails the user has to hear it.
        if self.is_saving() {
            self.leaving = Some(Leaving { act, saves: true });
        } else if self.has_unsaved() {
            self.leaving = Some(Leaving { act, saves: false });
            self.over = None;
            if ctx.viewport_id() != ViewportId::ROOT {
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            }
        } else {
            self.leaving = None;
            self.perform(act, ctx);
        }
    }

    /// Something went wrong or the user cancelled: nothing closes.
    pub(crate) fn stop_leaving(&mut self) {
        if self.leaving.take().is_some() {
            self.then.clear();
        }
    }

    /// Asks what to do with work that is not saved.
    pub(crate) fn ask_leaving(&mut self, ctx: &Context) {
        let Some(act) = self.leaving.as_ref().filter(|leaving| leaving.is_asking()).map(|leaving| leaving.act.clone()) else { return };
        let Some(open) = &self.open else { return self.stop_leaving() };
        // A file without a project is in the title already.
        let names = if open.alone.is_some() { vec![] } else { open.unsaved_names() };
        let project = open.project.about.name.clone();
        let why = match &act {
            Act::Project(_) | Act::File(_) => "before it closes",
            Act::Quit => "before Kiln closes",
            Act::Restart => "before Kiln starts again",
        };
        let dialog = Dialog::new(format!("Save {project}?")).id("kiln_leaving").main("Save").icon(Icon::Save);
        let answer = dialog.show(ctx, |ui, buttons| {
            buttons.other_destroys("Don't save", "What you did since the last save is lost for good");
            ui.label(format!("This has work that is not saved. Save it {why}?"));
            list_of(ui, names.iter().map(|name| (name.clone(), String::new())));
        });
        match answer {
            Answer::Main => {
                self.leaving = Some(Leaving { act, saves: true });
                self.save(ctx);
            }
            Answer::Other(_) => {
                self.leaving = None;
                self.perform(act, ctx);
            }
            Answer::Cancel => self.stop_leaving(),
            Answer::Waiting => {}
        }
    }

    /// Does what waited once everything is saved.
    pub(crate) fn go_on_leaving(&mut self, ctx: &Context) {
        if self.is_saving() || self.leaving.as_ref().is_none_or(Leaving::is_asking) {
            return;
        }
        let Some(Leaving { act, .. }) = self.leaving.take() else { return };
        // Asks again when the user went on working meanwhile.
        self.leave(act, ctx);
        ctx.request_repaint();
    }

    /// Does what was asked, whatever is not saved.
    fn perform(&mut self, act: Act, ctx: &Context) {
        match act {
            Act::Project(folder) => self.change_project(folder, ctx),
            Act::File(file) => self.change_to_file(file, false, ctx),
            Act::Quit | Act::Restart => {
                self.keep_views(ctx, true);
                self.restarts = act == Act::Restart;
                self.may_close = true;
                if self.brought_back.is_empty()
                    && let Some(copies) = self.copies.take()
                {
                    copies.end();
                }
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            }
        }
    }

    /// Copies what is not saved, every two minutes, or `now`.
    pub(crate) fn keep_copies(&mut self, ctx: &Context, now: bool) {
        if now {
            self.copied_at = None;
        }
        // While a project is read, the work that is to come back is not there yet.
        if self.copies.is_none() || self.may_close || self.opening.is_some() {
            return;
        }
        let since = self.copied_at.map_or(COPY_EVERY, |at| at.elapsed());
        if since < COPY_EVERY {
            // Also when the user stopped working meanwhile, and nothing else draws a frame.
            return ctx.request_repaint_after(COPY_EVERY - since);
        }
        let version = self.program.version();
        let unsaved = self.open.as_mut().map(|open| open.work(&version)).unwrap_or_default();
        let project = self.project().map(|project| project.folder.clone());
        let (wake, Some(copies)) = (ctx.clone(), &mut self.copies) else { return };
        let begun = copies.keep(unsaved, project.as_deref(), move || wake.request_repaint_of(ViewportId::ROOT));
        // When the last one still runs, the next frame tries again.
        if begun {
            self.copied_at = Some(Instant::now());
            self.brought_back.iter_mut().for_each(|(_, has_copy)| *has_copy = true);
        }
        ctx.request_repaint_after(COPY_EVERY);
    }

    /// Asks about the work that a Kiln left that crashed.
    pub(crate) fn ask_left(&mut self, ctx: &Context) {
        let Some(left) = self.left.first() else { return };
        let since = ago(left.at, unix_now());
        let project = left.project.as_deref().map(name_of);
        let dialog = Dialog::new("Bring back unsaved work?").main("Bring it back").icon(Icon::History).cancel("Later");
        let answer = dialog.show(ctx, |ui, buttons| {
            buttons.other_destroys("Delete the copies", "Nothing brings this work back then");
            let of = project.map(|name| format!(" in {name}")).unwrap_or_default();
            ui.label(format!("Kiln did not close by itself, and this work{of} was not saved. The copies were made {since}."));
            list_of(
                ui,
                left.works.iter().map(|work| {
                    let kind = self.kind(&work.kind).map_or("", |kind| kind.name);
                    let saved = work.file.as_deref().and_then(stamp).and_then(|(at, _)| at.duration_since(UNIX_EPOCH).ok());
                    let is_newer = saved.is_some_and(|saved| saved.as_secs() as i64 > left.at);
                    (work.name.clone(), if is_newer { format!("{kind}, older than its file") } else { kind.into() })
                }),
            );
            ui.label(RichText::new("Your files stay as they are until you save.").size(text::SMALL).color(TEXT_MUTED));
        });
        if answer.waiting() {
            return;
        }
        let left = self.left.remove(0);
        match answer {
            Answer::Main => self.bring_back(left, ctx),
            Answer::Other(_) => left.forget(),
            // It is asked again at the next start.
            _ => {}
        }
    }

    /// Puts what a Kiln left in its project, and opens that first. The copies stay until this Kiln has its own.
    pub(crate) fn bring_back(&mut self, left: crate::copies::Left, ctx: &Context) {
        // Work of no project is that of one file.
        let file = left.works.first().and_then(|work| work.file.as_ref()).filter(|_| left.project.is_none());
        let is_here = match file {
            Some(file) => self.alone() == Some(file),
            None => left.project.as_ref() == self.project().map(|project| &project.folder),
        };
        if self.opening.is_some() || !is_here {
            if self.has_unsaved() {
                self.say(
                    Level::Warning,
                    "Save your work first: what comes back is of another project or file. Kiln asks again at its next start",
                );
                return;
            }
            if !is_here {
                match file {
                    Some(file) => self.change_to_file(file.clone(), true, ctx),
                    None => self.change_project(left.project.clone(), ctx),
                }
            }
            // When it cannot be opened, it said why. The copies stay for the next start.
            self.bringing = self.opening.is_some().then_some(left);
            return;
        }
        let Some(open) = &mut self.open else { return };
        let mut failed = Vec::new();
        // The big canvas first: then the documents find their places on it.
        let (grids, documents): (Vec<_>, Vec<_>) = left.works.iter().partition(|work| work.kind == grid::KIND);
        for work in grids {
            if let Err(e) = left.read(work).and_then(|document| open.bring_back_grid(&document)) {
                failed.push(format!("{}: {e}", work.name));
            }
        }
        for work in documents {
            let kind = self.program.kinds().iter().find(|kind| kind.id == work.kind);
            let Some(kind) = kind else {
                failed.push(format!("{}: this Kiln does not have its module", work.name));
                continue;
            };
            if let Err(e) = left.read(work).and_then(|document| open.bring_back(kind, work.file.clone(), &work.name, document, ctx)) {
                failed.push(format!("{}: {e}", work.name));
            }
        }
        self.page = crate::window::Page::Canvas;
        self.take_asks(ctx, None);
        if failed.is_empty() {
            self.say(Level::Done, "Your work is back. Save to keep it");
            self.brought_back.push((left, false));
            self.keep_copies(ctx, true);
        } else {
            // The copies stay on the disk, for the next start.
            self.fail("Not all work could be brought back. Its copies are kept", failed.join("\n"));
        }
    }
}

/// Names under each other, each with a quiet word after it.
fn list_of(ui: &mut Ui, names: impl Iterator<Item = (String, String)>) {
    ScrollArea::vertical().max_height(NAMES).show(ui, |ui| {
        for (name, word) in names {
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).color(TEXT));
                ui.label(RichText::new(word).color(TEXT_MUTED));
            });
        }
    });
}
