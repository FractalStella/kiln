//! Leaving work that is not saved: the question before something closes, the safety copies, and what a Kiln that crashed left.
use crate::copies::Unsaved;
use crate::files::name_of;
use crate::messages::Level;
use crate::open::{OpenId, stamp};
use crate::window::KilnWindow;
use egui::{Context, RichText, ScrollArea, Ui, ViewportCommand, ViewportId};
use kiln_base::text::count;
use kiln_base::time::{ago, unix_now};
use kiln_controls::{Answer, Dialog};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::text;
use std::path::PathBuf;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// How often there is a safety copy of what is not saved.
const COPY_EVERY: Duration = Duration::from_secs(2 * 60);
/// The names in a question scroll from this height on.
const NAMES: f32 = 200.0;

/// What closes open files.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    Close(Vec<OpenId>),
    /// Changes to the project in this folder, or to none.
    Project(Option<PathBuf>),
    Quit,
    /// Kiln closes and starts again.
    Restart,
    /// Nothing closes: all is only saved.
    Stay,
}

/// Something that waits until work is saved or thrown away.
pub(crate) struct Leaving {
    act: Act,
    /// None while the user is asked. Then what is still to save.
    left: Option<Vec<OpenId>>,
}

impl Leaving {
    pub fn is_asking(&self) -> bool {
        self.left.is_none()
    }
}

impl KilnWindow {
    /// The open files with work that `act` would lose.
    fn unsaved_in(&self, act: &Act) -> Vec<OpenId> {
        let closes = |id: &OpenId| if let Act::Close(ids) = act { ids.contains(id) } else { true };
        self.open.all().iter().filter(|opened| closes(&opened.id) && opened.is_unsaved()).map(|opened| opened.id).collect()
    }

    /// Does `act`, after a question when work would be lost.
    pub(crate) fn leave(&mut self, act: Act, ctx: &Context) {
        if self.leaving.as_ref().is_some_and(Leaving::is_asking) {
            return;
        }
        if self.unsaved_in(&act).is_empty() {
            // A file that is still written, or a copy of one, must not be cut off.
            let waits = matches!(act, Act::Quit | Act::Restart) && !self.saving.is_empty();
            self.leaving = waits.then(|| Leaving { act: act.clone(), left: Some(vec![]) });
            if !waits {
                self.perform(act, ctx);
            }
            return;
        }
        if let Act::Close(ids) = &act {
            // The user sees what the question is about.
            if let [id] = ids[..] {
                self.over = self.window_of(ctx).filter(|window| *window == id);
                self.show_tab(Some(id), ctx);
            }
        } else {
            self.over = None;
            if ctx.viewport_id() != ViewportId::ROOT {
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            }
        }
        self.leaving = Some(Leaving { act, left: None });
    }

    /// Saves every file with work that is not saved, one after the other. It asks where one goes that is in no file yet.
    pub(crate) fn save_all(&mut self) {
        if self.leaving.is_none() {
            self.leaving = Some(Leaving { act: Act::Stay, left: Some(self.unsaved_in(&Act::Stay)) });
        }
    }

    /// Something went wrong or the user cancelled: nothing closes.
    pub(crate) fn stop_leaving(&mut self) {
        self.leaving = None;
    }

    /// Asks what to do with work that is not saved.
    pub(crate) fn ask_leaving(&mut self, ctx: &Context) {
        let Some(act) = self.leaving.as_ref().filter(|leaving| leaving.is_asking()).map(|leaving| leaving.act.clone()) else { return };
        let ids = self.unsaved_in(&act);
        let names: Vec<String> = ids.iter().filter_map(|id| self.open.get(*id)).map(|opened| opened.name()).collect();
        let why = match &act {
            Act::Close(_) => "before it closes",
            Act::Project(_) => "before the project closes",
            Act::Quit | Act::Stay => "before Kiln closes",
            Act::Restart => "before Kiln starts again",
        };
        let title = if let [name] = &names[..] { format!("Save {name}?") } else { format!("Save {}?", count(names.len(), "file")) };
        let dialog = Dialog::new(title).id("kiln_leaving").main("Save").icon(Icon::Save);
        let answer = dialog.show(ctx, |ui, buttons| {
            buttons.other_destroys("Don't save", "What you did since the last save is lost for good");
            ui.label(match &names[..] {
                [name] => format!("{name} has work that is not saved. Save it {why}?"),
                _ => format!("These have work that is not saved. Save it {why}?"),
            });
            if names.len() > 1 {
                list_of(ui, names.iter().map(|name| (name.clone(), String::new())));
            }
        });
        match answer {
            Answer::Main => self.leaving = Some(Leaving { act, left: Some(ids) }),
            Answer::Other(_) => {
                self.leaving = None;
                self.perform(act, ctx);
            }
            Answer::Cancel => self.leaving = None,
            Answer::Waiting => {}
        }
    }

    /// Saves one file after the other, and then does what waited for that.
    pub(crate) fn go_on_leaving(&mut self, ctx: &Context) {
        if !self.saving.is_empty() || self.placing.is_some() {
            return;
        }
        let Some(left) = self.leaving.as_mut().and_then(|leaving| leaving.left.as_mut()) else { return };
        if let Some(id) = left.pop() {
            if self.open.get(id).is_some_and(|opened| opened.broke.is_some()) {
                self.stop_leaving();
            }
            return self.save(id, false, ctx);
        }
        let Some(Leaving { act, .. }) = self.leaving.take() else { return };
        // Asks again when the user went on working meanwhile.
        if act != Act::Stay {
            self.leave(act, ctx);
        }
        ctx.request_repaint();
    }

    /// Does what was asked, whatever is not saved.
    fn perform(&mut self, act: Act, ctx: &Context) {
        match act {
            Act::Close(ids) => {
                for id in ids {
                    self.close_now(id);
                }
            }
            Act::Project(folder) => self.change_project(folder, ctx),
            Act::Stay => {}
            Act::Quit | Act::Restart => {
                self.remember_session();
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
        if self.copies.is_none() || self.may_close {
            return;
        }
        let since = self.copied_at.map_or(COPY_EVERY, |at| at.elapsed());
        if since < COPY_EVERY {
            // Also when the user stopped working meanwhile, and nothing else draws a frame.
            return ctx.request_repaint_after(COPY_EVERY - since);
        }
        let ids: Vec<OpenId> = self.open.all().iter().filter(|opened| opened.is_unsaved()).map(|opened| opened.id).collect();
        let mut unsaved = Vec::new();
        for id in ids {
            // One that broke is asked too: most often only what it draws is wrong.
            let Some(opened) = self.open.get_mut(id) else { continue };
            let work = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| opened.module.work()));
            // Then the copy from before stays.
            let work = work.unwrap_or_else(|_| Box::new(|| Err(std::io::Error::other("its module stopped"))));
            let (kind, name, file) = (opened.kind.id.into(), opened.name(), opened.file.clone());
            unsaved.push(Unsaved { id, changes: opened.changes, kind, name, file, work });
        }
        let project = self.project.as_ref().map(|project| project.folder.clone());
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

    /// Opens what a Kiln left. Its copies stay until this Kiln has its own.
    fn bring_back(&mut self, left: crate::copies::Left, ctx: &Context) {
        if left.project.is_some() && left.project != self.project.as_ref().map(|project| project.folder.clone()) {
            if self.open.all().iter().any(|opened| opened.is_unsaved()) {
                self.say(Level::Warning, "Save your work first: what comes back is of another project. Kiln asks again at its next start");
                return;
            }
            self.change_project(left.project.clone(), ctx);
            if left.project != self.project.as_ref().map(|project| project.folder.clone()) {
                // It said why. The copies stay for the next start.
                return;
            }
        }
        let mut failed = Vec::new();
        for work in &left.works {
            let Some(kind) = self.kind(&work.kind) else {
                failed.push(format!("{}: this Kiln does not have its module", work.name));
                continue;
            };
            let open = work.file.as_deref().and_then(|file| self.open.with_file(file)).map(|opened| opened.id);
            let empty = || self.open.of(kind.id).find(|opened| opened.is_empty() && opened.broke.is_none()).map(|opened| opened.id);
            let Some(id) = open.or_else(empty).or_else(|| self.open_empty(kind.id, ctx)) else { continue };
            let put = left.read(work).and_then(|document| {
                let put = self.ask_module(id, ctx, |module, kiln| module.put(document, kiln));
                put.unwrap_or_else(|| Err(std::io::Error::other("the module stopped")))
            });
            match (put, self.open.get_mut(id)) {
                (Ok(()), Some(opened)) => {
                    (opened.saved, opened.gone) = (None, false);
                    opened.stamp = work.file.as_deref().and_then(stamp);
                    opened.file = work.file.clone();
                    self.show_tab(Some(id), ctx);
                }
                (put, _) => {
                    failed.push(format!("{}: {}", work.name, put.err().map(|e| e.to_string()).unwrap_or_default()));
                    if open.is_none() {
                        self.close_now(id);
                    }
                }
            }
        }
        if failed.is_empty() {
            self.say(Level::Done, "Your work is back. Save each file to keep it");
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
