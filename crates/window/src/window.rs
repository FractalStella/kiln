//! All of Kiln's window: what it holds, what happens in a frame, and what a request does.
use crate::copies::{Copies, Left};
use crate::files::Saving;
use crate::keys::Where;
use crate::leave::{Act, Leaving};
use crate::messages::{Level, Messages};
use crate::module::{Kind, Request, Requests, Said};
use crate::open::words_of;
use crate::open::{OpenId, OpenList};
use crate::order::Order;
use egui::{Color32, Context, Rect, Ui, UiBuilder, ViewportCommand, ViewportId, vec2};
use kiln_commands::help::{Help, Topic};
use kiln_commands::search::{Entry, Search};
use kiln_controls::message::Card;
use kiln_look::colours::*;
use kiln_look::sizes::{HEADER, TOP_BAR};
use kiln_look::{Icon, see_through};
use kiln_project::project::Project;
use kiln_project::session::Session;
use kiln_saving::{Asked, SaveInto};
use kiln_settings::favourites::Favourites;
use kiln_settings::folders::Folders;
use kiln_settings::kept::Kept;
use kiln_system::background::Job;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What only the program knows.
pub trait Program {
    /// Its name, on every window.
    fn name(&self) -> &str {
        "Kiln"
    }
    /// Every kind of module.
    fn kinds(&self) -> &[&'static Kind];
    /// Draws Home.
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests);
    /// The buttons at the right of the top bar that lead to a module (Team, Git), from the left.
    fn places(&self) -> Vec<Place> {
        vec![]
    }
    /// The id of the module with the settings. None while this Kiln has none: what leads there is off then.
    fn settings(&self) -> Option<&'static str> {
        None
    }
    /// Turns the settings to the keys of a module, or of all. They are shown next.
    fn turn_to_keys(&mut self, _of: Option<&'static str>) {}
    /// Draws the wallpaper of a module, or of Home, behind everything in the window of `ctx`. False when it has none.
    fn behind(&mut self, _ctx: &Context, _kind: Option<&'static Kind>) -> bool {
        false
    }
    /// The last file of a module closed.
    fn closed(&mut self, _kind: &'static Kind) {}
    /// Goes on with work of its own, in every frame.
    fn go_on(&mut self, _ctx: &Context, _kiln: &mut Requests) {}
    /// Draws what is in the top bar only at times: new work of the team, an update. Laid out from the right.
    fn passing(&mut self, _ui: &mut Ui, _kiln: &mut Requests) {}
    /// The help texts of a module, or of Kiln itself.
    fn topics(&self, _kind: Option<&'static str>) -> Vec<Topic> {
        vec![]
    }
    /// What the search finds besides modules, actions and files, such as projects.
    fn found(&self) -> Vec<(Entry, Request)> {
        vec![]
    }
    /// A file was saved: the moment to put it in the game.
    fn saved(&mut self, _kind: &'static Kind, _file: &Path, _kiln: &mut Requests) {}
    /// The user gave a file another name: the moment to do the same in the game.
    fn renamed(&mut self, _kind: &'static Kind, _from: &Path, _to: &Path, _kiln: &mut Requests) {}
    /// Another project is open, or none.
    fn project_changed(&mut self, _project: Option<&Project>) {}
    /// Shows the settings of the open project. The menu of the project leads there.
    fn set_up(&mut self, _project: &Project) {}
}

/// Why the ways to the settings are off.
pub(crate) const NO_SETTINGS: &str = "This Kiln has no settings yet";

/// A button of the top bar that leads to a module.
#[derive(Clone, Debug)]
pub struct Place {
    /// The id of the module.
    pub kind: &'static str,
    pub icon: Icon,
    /// The colour of its icon, which can say how things are.
    pub ink: Color32,
    /// Beside the icon: how much waits there.
    pub count: usize,
    pub tip: String,
}

/// What Kiln's window remembers on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Remembered {
    /// The order and the groups of the tabs.
    pub order: Order,
    /// The files that were open last, newest first.
    pub recent: Vec<PathBuf>,
    /// The size of a module's own window, by its id.
    pub sizes: BTreeMap<String, [f32; 2]>,
    /// The size of the interface; 0 for as the screen says.
    pub zoom: f32,
}

/// Kiln's window with everything in it. The program that shows it calls `kiln_system::background::wait` when it is closed:
/// a file can still be written then.
pub struct KilnWindow {
    pub(crate) program: Box<dyn Program>,
    pub(crate) folders: Folders,
    pub open: OpenList,
    pub messages: Messages,
    pub(crate) project: Option<Project>,
    /// The colour of the project, in the list of projects.
    pub(crate) project_colour: Color32,
    pub(crate) remembered: Remembered,
    /// None when its file cannot be used: then nothing is remembered.
    pub(crate) kept: Option<Kept<Remembered>>,
    pub(crate) favourites: Option<Favourites>,
    pub(crate) session: Session,

    pub(crate) search: Option<Search>,
    pub(crate) help: Option<Help>,
    pub(crate) page_of_messages: bool,
    /// The window that the search, the help and the questions are in: the one the user was in when they opened.
    pub(crate) over: Where,

    /// The system's window for opening files.
    pub(crate) choosing: Option<Asked>,
    /// Asks where a file goes.
    pub(crate) placing: Option<(OpenId, SaveInto)>,
    pub(crate) saving: Vec<Saving>,
    /// The system's window asks where the single file of this one goes.
    pub(crate) placing_single: Option<(OpenId, Option<Asked>)>,
    /// Another name for a file, while it is typed.
    pub(crate) naming: Option<(OpenId, String)>,
    pub(crate) leaving: Option<Leaving>,
    /// A file that several modules open: which one?
    pub(crate) which: Option<PathBuf>,
    pub(crate) renaming: Option<(usize, String)>,

    pub(crate) copies: Option<Copies>,
    /// When the last copies were begun; None when they are due now.
    pub(crate) copied_at: Option<Instant>,
    /// Work of Kilns that crashed, newest first. The first is asked about.
    pub(crate) left: Vec<Left>,
    /// Brought back, and kept until this Kiln has copies of its own: whether those are being made.
    pub(crate) brought_back: Vec<(Left, bool)>,
    pub(crate) looked_at: Instant,
    pub(crate) stamps: Option<Job<Vec<(OpenId, crate::open::Stamp)>>>,

    /// The user said yes to closing.
    pub(crate) may_close: bool,
    pub(crate) restarts: bool,
    pub(crate) title: String,
    /// How wide the middle of the top bar was.
    pub(crate) middle: f32,
}

impl KilnWindow {
    /// The project that is open.
    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }
    /// The kind with this id.
    pub(crate) fn kind(&self, id: &str) -> Option<&'static Kind> {
        self.program.kinds().iter().copied().find(|kind| kind.id == id)
    }
    /// Shows a message.
    pub fn say(&mut self, level: Level, words: impl Into<String>) {
        self.messages.say(level, words, None);
    }
    /// Shows that something failed. The page Messages has what the system said.
    pub fn fail(&mut self, words: impl Into<String>, why: impl ToString) {
        self.messages.say(Level::Error, words, Some(why.to_string()));
    }

    /// Warns about something that happened in this window. `why` is what the system said, for the page Messages.
    pub fn warn_in(&mut self, window: ViewportId, words: impl Into<String>, why: Option<String>) {
        self.messages.say_in(window, Level::Warning, words.into(), why);
    }

    /// Does something from outside a frame: the file that Kiln was started with.
    pub fn do_it(&mut self, request: Request, ctx: &Context) {
        self.run(request, ctx, None);
    }
    /// Whether it closes to be started again. The program does that once the window is gone.
    pub fn restarts(&self) -> bool {
        self.restarts
    }
    /// Makes safety copies in the next frame, without waiting for their time.
    pub fn copy_now(&mut self) {
        self.copied_at = None;
    }

    /// Something is in front that has to be answered first.
    pub(crate) fn is_busy(&self, ctx: &Context) -> bool {
        let asks = self.leaving.as_ref().is_some_and(Leaving::is_asking) || !self.left.is_empty();
        asks || self.placing.is_some()
            || self.which.is_some()
            || self.renaming.is_some()
            || self.naming.is_some()
            || ctx.memory(|m| m.top_modal_layer().is_some_and(|layer| layer.id != crate::messages::page_id()))
    }

    /// Draws one frame of Kiln.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.finish_jobs(&ctx);
        let mut kiln = Requests::new(self.project.as_ref(), None, false);
        kiln.closing = self.leaving.is_some();
        self.program.go_on(&ctx, &mut kiln);
        let taken = kiln.taken();
        self.answer(taken, &ctx, None);
        self.look_at_files(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.leave(Act::Quit, &ctx);
        }
        self.dropped(&ctx, None);
        self.keys(&ctx, None);
        self.wallpaper(ui, self.open.shown().map(|opened| opened.kind));
        let whole = ui.max_rect();
        let (bar, mut below) = whole.split_top_bottom_at_y(whole.top() + TOP_BAR);
        self.top_bar(ui, bar);
        let kind = self.open.shown().filter(|opened| opened.kind.files.is_some()).map(|opened| opened.kind);
        if let Some(kind) = kind {
            let (tabs, rest) = below.split_top_bottom_at_y(below.top() + HEADER);
            self.file_tabs(ui, tabs, kind);
            below = rest;
        }
        self.content(ui, below);
        self.own_windows(&ctx);
        self.hide_others(&ctx);
        self.over(&ctx, None);
        self.go_on_leaving(&ctx);
        let fell: Vec<_> = self.open.all().iter().filter_map(|opened| Some((opened.id, opened.fell.take()?))).collect();
        fell.into_iter().for_each(|(id, why)| self.breaks(id, why, &ctx));
        self.keep_copies(&ctx, false);
        self.remember(&ctx);
        self.set_title(&ctx);
    }

    /// Draws the wallpaper of a module, or of Home, in the window of `ui`, and lets it through the panels there.
    pub(crate) fn wallpaper(&mut self, ui: &mut Ui, kind: Option<&'static Kind>) {
        let ctx = ui.ctx().clone();
        see_through::set(&ctx, self.program.behind(&ctx, kind));
        // This window has its look since before that.
        ui.visuals_mut().panel_fill = see_through::fill(&ctx, DOCK);
    }

    /// Draws what is under the bars: Home, or the module.
    fn content(&mut self, ui: &mut Ui, rect: Rect) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("kiln_content"));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        match self.open.shown() {
            None => {
                ui.painter().rect_filled(rect, 0.0, see_through::fill(ui.ctx(), BACKGROUND));
                let mut kiln = Requests::new(self.project.as_ref(), None, false);
                kiln.recent = &self.remembered.recent;
                self.program.home(&mut ui, &mut kiln);
                let taken = kiln.taken();
                self.answer(taken, &ui.ctx().clone(), None);
            }
            Some(opened) if opened.away => {
                ui.painter().rect_filled(rect, 0.0, see_through::fill(ui.ctx(), BACKGROUND));
                let (id, title) = (opened.id, format!("{} is in its own window", opened.name()));
                let card = Card::new(Icon::PopOut, INFO, &title, "Work on it there. The other tabs stay here.");
                match card.action("Show that window").action("Move it back here").show(&mut ui, rect) {
                    Some(0) => ui.ctx().send_viewport_cmd_to(crate::own_window::viewport(id), ViewportCommand::Focus),
                    Some(_) => self.move_back(id),
                    None => {}
                }
            }
            Some(opened) => {
                let id = opened.id;
                self.show_module(&mut ui, rect, id);
            }
        }
    }

    /// Draws a module, or that it broke. The same code for Kiln's window and a window of its own.
    pub(crate) fn show_module(&mut self, ui: &mut Ui, rect: Rect, id: OpenId) {
        let ctx = ui.ctx().clone();
        // Over a wallpaper its panels are the ground: two of them would hide it.
        if !see_through::is_on(&ctx) {
            ui.painter().rect_filled(rect, 0.0, BACKGROUND);
        }
        let Some(opened) = self.open.get_mut(id) else { return };
        if let Some(why) = opened.broke.clone() {
            let title = format!("{} stopped", opened.kind.name);
            let about = "Your work was copied, as far as it could be read. Everything else in Kiln goes on.";
            match Card::error(&title, about, &why).action("Close it").show(ui, rect) {
                Some(0) => opened.broke = None,
                Some(_) => self.leave(Act::Close(vec![id]), &ctx),
                None => {}
            }
            return;
        }
        self.ask_module(id, &ctx, |module, kiln| {
            ui.push_id(("kiln_module", id), |ui| module.show(ui, kiln));
        });
    }

    /// Calls a module, does what it asks, and notes whether its work is another one. When it breaks, the rest of Kiln goes
    /// on. None then, or when it is not open.
    pub(crate) fn ask_module<R>(
        &mut self,
        id: OpenId,
        ctx: &Context,
        ask: impl FnOnce(&mut dyn crate::Module, &mut Requests) -> R,
    ) -> Option<R> {
        let opened = self.open.get_mut(id).filter(|opened| opened.broke.is_none())?;
        let mut kiln = Requests::new(self.project.as_ref(), opened.file.as_deref(), opened.away);
        let asked = catch_unwind(AssertUnwindSafe(|| {
            let answer = ask(&mut *opened.module, &mut kiln);
            (answer, opened.module.changes())
        }));
        let taken = kiln.taken();
        let out = match asked {
            Ok((answer, changes)) => {
                opened.changes = changes;
                Some(answer)
            }
            Err(why) => {
                self.breaks(id, words_of(why), ctx);
                None
            }
        };
        self.answer(taken, ctx, Some(id));
        out
    }

    /// A module broke: it is not drawn or asked any more until the user says so, and its work is copied.
    fn breaks(&mut self, id: OpenId, why: String, ctx: &Context) {
        let Some(opened) = self.open.get_mut(id) else { return };
        // It can have changed its work just before. When it does not even say that, it counts as changed.
        let changes = catch_unwind(AssertUnwindSafe(|| opened.module.changes()));
        opened.changes = changes.unwrap_or(opened.changes.wrapping_add(1));
        opened.broke = Some(why.clone());
        let words = format!("{} stopped. The rest of Kiln goes on", opened.kind.name);
        self.fail(words, why);
        self.keep_copies(ctx, true);
    }

    /// Lets the modules that are not on the screen go on with what they do.
    fn hide_others(&mut self, ctx: &Context) {
        let shown = self.open.shown().map(|opened| opened.id);
        let hidden: Vec<_> =
            self.open.all().iter().filter(|opened| !opened.away && Some(opened.id) != shown).map(|opened| opened.id).collect();
        for id in hidden {
            self.ask_module(id, ctx, |module, kiln| module.hidden(ctx, kiln));
        }
    }

    /// Says and does what a module (`from`) or a page asked.
    pub(crate) fn answer(&mut self, (asked, said): (Vec<Request>, Vec<Said>), ctx: &Context, from: Option<OpenId>) {
        for (level, words, details) in said {
            self.messages.say(level, words, details);
        }
        for request in asked {
            self.run(request, ctx, from);
        }
    }

    /// Does what was asked. `from` is the open file it is about; None for the one in Kiln's window.
    pub(crate) fn run(&mut self, request: Request, ctx: &Context, from: Option<OpenId>) {
        let about = from.or_else(|| self.open.shown().map(|opened| opened.id));
        // Where the user is: in the window of that file, when it has one.
        let here = about.filter(|id| Some(crate::own_window::viewport(*id)) == Some(ctx.viewport_id()));
        match request {
            Request::Home => self.show_tab(None, ctx),
            Request::Show(kind) => {
                self.show_kind(kind, ctx);
            }
            Request::Run(kind, list, action) => {
                let Some(id) = self.show_kind(kind, ctx) else { return };
                let action =
                    self.kind(kind).and_then(|kind| kind.actions.iter().find(|other| other.id == list)).map(|list| list.get(action));
                if let Some(action) = action {
                    self.ask_module(id, ctx, |module, kiln| module.run(action, kiln));
                }
            }
            Request::New(kind) => self.new_file(kind, ctx),
            Request::Example(kind) => {
                self.new_file(kind, ctx);
                if let Some(id) = self.open.shown().filter(|opened| opened.kind.id == kind).map(|opened| opened.id) {
                    self.ask_module(id, ctx, |module, kiln| module.example(kiln));
                }
            }
            Request::Open(file) => self.open_file(&file, ctx),
            Request::ChooseFile => self.choose_file(ctx),
            Request::ForgetRecent(of) => {
                let of = of.and_then(|id| self.kind(id));
                self.remembered.recent.retain(|file| of.is_some_and(|kind| !kind.opens(file)));
            }
            Request::Save | Request::SaveAs => {
                let Some(id) = about else { return };
                self.over = here;
                self.save(id, request == Request::SaveAs, ctx);
            }
            Request::SaveAll => self.save_all(),
            Request::SaveSingle => {
                if let Some(id) = about {
                    self.choose_single(id, ctx);
                }
            }
            Request::Rename => {
                let name = about.and_then(|id| Some((id, self.open.get(id)?.file.as_ref()?.file_stem()?.to_string_lossy().into_owned())));
                (self.naming, self.over) = (name, here);
            }
            Request::Close => {
                let Some(id) = about else { return };
                self.over = here;
                self.leave(Act::Close(vec![id]), ctx);
            }
            Request::OwnWindow => {
                let Some(id) = about else { return };
                match self.open.get(id) {
                    Some(opened) if opened.away => self.move_back(id),
                    _ => self.move_out(id),
                }
            }
            Request::Fullscreen => {
                let is_full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_full));
            }
            Request::Undo | Request::Redo => {
                let Some(id) = about else { return };
                let redo = request == Request::Redo;
                self.ask_module(id, ctx, |module, _| {
                    if module.next_step(redo).is_some() {
                        module.step(redo);
                    }
                });
            }
            Request::Search => (self.search, self.over) = (Some(Search::default()), here),
            Request::Help => {
                let kind = about.and_then(|id| self.open.get(id)).map(|opened| opened.kind.id);
                (self.help, self.over) = (Some(Help::about(kind)), here);
            }
            Request::Settings => match self.program.settings() {
                Some(kind) => _ = self.show_kind(kind, ctx),
                None => self.say(Level::Info, NO_SETTINGS),
            },
            Request::Messages => (self.page_of_messages, self.over) = (true, here),
            Request::LookAgain => {
                if let Some(Err(e)) = self.favourites.as_ref().map(Favourites::look_again) {
                    self.fail("Your favourite modules could not be read", e.to_string());
                }
                self.look_at_project();
            }
            Request::Project(folder) => self.leave(Act::Project(folder), ctx),
            Request::Quit => self.leave(Act::Quit, ctx),
            Request::Restart => self.leave(Act::Restart, ctx),
        }
    }

    /// Shows an open file, or Home, in the window it is in.
    pub(crate) fn show_tab(&mut self, id: Option<OpenId>, ctx: &Context) {
        self.open.show(id);
        let away = id.filter(|id| self.open.get(*id).is_some_and(|opened| opened.away));
        let window = away.map_or(ViewportId::ROOT, crate::own_window::viewport);
        if ctx.viewport_id() != window {
            ctx.send_viewport_cmd_to(window, ViewportCommand::Focus);
        }
    }

    /// Shows a kind of module, and opens it first when it is not open. None when this Kiln does not have it.
    pub(crate) fn show_kind(&mut self, kind: &str, ctx: &Context) -> Option<OpenId> {
        let id = match self.open.front_of(kind) {
            Some(opened) => opened.id,
            None => self.open_empty(kind, ctx)?,
        };
        self.show_tab(Some(id), ctx);
        Some(id)
    }

    /// Opens an empty one, without showing it.
    pub(crate) fn open_empty(&mut self, kind: &str, ctx: &Context) -> Option<OpenId> {
        let Some(kind) = self.kind(kind) else {
            self.say(Level::Info, "This edition of Kiln does not have that module");
            return None;
        };
        match catch_unwind(AssertUnwindSafe(|| (kind.make)(ctx))) {
            Ok(module) => {
                self.remembered.order.add(kind.id);
                Some(self.open.add(kind, module))
            }
            Err(_) => {
                self.say(Level::Error, format!("{} could not start", kind.name));
                None
            }
        }
    }

    /// Draws what is over the window `place`: messages, questions, the search and the help.
    pub(crate) fn over(&mut self, ctx: &Context, place: Where) {
        // The window it was in is closed.
        if self.over.is_some_and(|id| self.open.get(id).is_none_or(|opened| !opened.away)) {
            self.over = None;
        }
        if self.over == place {
            if self.page_of_messages && self.messages.show_page(ctx) {
                self.page_of_messages = false;
            }
            self.show_help(ctx);
            self.show_search(ctx);
            self.show_placing(ctx);
            self.show_naming(ctx);
            self.ask_leaving(ctx);
        }
        if place.is_none() {
            self.show_which(ctx);
            self.show_renaming(ctx);
            self.ask_left(ctx);
        }
        if !self.page_of_messages && self.messages.is_here(ctx) {
            match self.messages.show_note(ctx) {
                Some(crate::messages::Pressed::OpenPage) => (self.page_of_messages, self.over) = (true, place),
                Some(crate::messages::Pressed::Close) | None => {}
            }
        }
    }

    /// Writes down what changed of what is remembered.
    fn remember(&mut self, ctx: &Context) {
        self.remembered.zoom = ctx.zoom_factor();
        self.remember_session();
        if let Some(kept) = self.kept.as_ref().filter(|kept| *kept.get() != self.remembered && !ctx.input(|i| i.pointer.any_down()))
            && let Err(e) = kept.change(|kept| *kept = self.remembered.clone())
        {
            // Once is enough: it would fail in every frame.
            self.kept = None;
            self.fail("Kiln cannot remember its tabs and windows", e);
        }
    }

    /// Names the window after the file and the project.
    fn set_title(&mut self, ctx: &Context) {
        let file = self.open.shown().map(|opened| if opened.is_unsaved() { format!("• {}", opened.name()) } else { opened.name() });
        let parts = [file, self.project.as_ref().map(|project| project.about.name.clone()), Some(self.program.name().into())];
        let title = parts.into_iter().flatten().collect::<Vec<_>>().join(" - ");
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// The least a window of Kiln can be.
pub const LEAST: egui::Vec2 = vec2(640.0, 400.0);
