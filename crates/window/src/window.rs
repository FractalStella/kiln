//! All of Kiln's window: what it holds, what happens in a frame, and what a request does.
use crate::copies::{Copies, Left};
use crate::disk::Stamp;
use crate::files::Single;
use crate::fresh::Wanted;
use crate::leave::{Act, Leaving};
use crate::messages::{Level, Messages};
use crate::module::{Asks, Kind, New, Now, Request, Requests, Said, Screen, ScreenKind};
use crate::open::OpenProject;
use crate::project::Opening;
use crate::templates::Templates;
use crate::views::{KeptViews, View, Where, viewport};
use egui::{Color32, Context, Rect, Ui, UiBuilder, ViewportCommand, ViewportId, vec2};
use kiln_commands::help::{Help, Topic};
use kiln_commands::search::{Entry, Search};
use kiln_commands::{Action, ActionList};
use kiln_look::colours::*;
use kiln_look::sizes::TOP_BAR;
use kiln_look::{Icon, see_through};
use kiln_nodes::id::Id;
use kiln_project::project::Project;
use kiln_saving::Asked;
use kiln_settings::favourites::Favourites;
use kiln_settings::folders::Folders;
use kiln_settings::kept::Kept;
use kiln_system::background::Job;
use kiln_work::board::{self, Thing};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What only the program knows.
pub trait Program {
    /// Its name, on every window.
    fn name(&self) -> &str {
        "Kiln"
    }
    /// Its version: files say which one saved them.
    fn version(&self) -> Version;
    /// Every kind of module.
    fn kinds(&self) -> &[&'static Kind];
    /// Every screen that is no module.
    fn screens(&self) -> &[&'static ScreenKind] {
        &[]
    }
    /// Draws Home.
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests);
    /// The user wants to work in this module, and there is no project yet: offers to make one on Home. Once it is made, it
    /// asks for the project and for the module.
    fn make_project(&mut self, _kind: &'static str) {}
    /// The buttons at the right of the top bar that lead to a module or a screen (Team, Git), from the left.
    fn places(&self) -> Vec<Place> {
        vec![]
    }
    /// The id of the screen with the settings. None while this Kiln has none: what leads there is off then.
    fn settings(&self) -> Option<&'static str> {
        None
    }
    /// Turns the settings to the keys of a module, or of all. They are shown next.
    fn turn_to_keys(&mut self, _of: Option<&'static str>) {}
    /// Draws the wallpaper of a module or a screen, by its id, or of Home, behind everything in the window of `ctx`. False
    /// when it has none.
    fn behind(&mut self, _ctx: &Context, _of: Option<&'static str>) -> bool {
        false
    }
    /// The project with this module closed.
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
    /// The id of the module or the screen.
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
    /// The files that were open last, newest first.
    pub recent: Vec<PathBuf>,
    /// The size of the interface; 0 for as the screen says.
    pub zoom: f32,
}

/// What shows in Kiln's own window. The project stays open behind Home and the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    /// The big canvas of the project.
    Canvas,
    /// A screen, by its id.
    Screen(&'static str),
}

/// What an action is of: what its lists are, and who does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    Board,
    Module(&'static str),
    Screen(&'static str),
}

/// The lists of the big canvas.
pub(crate) const BOARD: &[&ActionList] = &[&board::ACTIONS, &board::ROOM];
/// What [`Request::Run`] calls the big canvas. No module has this id.
pub(crate) const BOARD_ID: &str = "big_canvas";

/// Kiln's window with everything in it. The program that shows it calls `kiln_system::background::wait` when it is closed:
/// a file can still be written then.
pub struct KilnWindow {
    pub(crate) program: Box<dyn Program>,
    pub(crate) folders: Folders,
    pub page: Page,
    /// What the screen covers.
    pub(crate) before: Page,
    pub(crate) screens: Vec<(&'static ScreenKind, Box<dyn Screen>)>,
    /// The open project.
    pub open: Option<OpenProject>,
    pub(crate) opening: Option<Opening>,
    /// What was asked about a project that is not open yet.
    pub(crate) then: Vec<(Request, Where)>,
    /// The views of its big canvas. The first is the one in Kiln's own window.
    pub views: Vec<View>,
    /// The id of the view that was opened last.
    pub(crate) last_view: u64,
    /// The closed groups, the same in every view.
    pub closed: BTreeSet<(Id, Id)>,
    /// What was written down of the views, and when.
    pub(crate) kept_views: (KeptViews, Instant),
    pub(crate) keeps_views: bool,
    pub messages: Messages,
    /// The colour of the project, in the list of projects.
    pub(crate) project_colour: Color32,
    pub(crate) remembered: Remembered,
    /// None when its file cannot be used: then nothing is remembered.
    pub(crate) kept: Option<Kept<Remembered>>,
    pub(crate) favourites: Option<Favourites>,

    /// Something new that its module asks about.
    pub(crate) wanted: Option<Wanted>,
    pub(crate) templates: Templates,
    pub(crate) search: Option<Search>,
    pub(crate) help: Option<Help>,
    pub(crate) page_of_messages: bool,
    /// The window that the search, the help and the questions are in: the one the user was in when they opened.
    pub(crate) over: Where,

    /// The system's window for opening files.
    pub(crate) choosing: Option<Asked>,
    /// A copy of a document as one file.
    pub(crate) single: Option<Single>,
    pub(crate) leaving: Option<Leaving>,

    pub(crate) copies: Option<Copies>,
    /// When the last copies were begun; None when they are due now.
    pub(crate) copied_at: Option<Instant>,
    /// Work of Kilns that crashed, newest first. The first is asked about.
    pub(crate) left: Vec<Left>,
    /// The one that comes back once its project is open.
    pub(crate) bringing: Option<Left>,
    /// Brought back, and kept until this Kiln has copies of its own: whether those are being made.
    pub(crate) brought_back: Vec<(Left, bool)>,
    pub(crate) looked_at: Instant,
    pub(crate) stamps: Option<Job<Vec<(Id, Stamp)>>>,
    /// Files that were added to the project since it opened.
    pub(crate) finding: Option<Job<Vec<crate::disk::Found>>>,
    /// Kiln's window was the one in front.
    pub(crate) was_in_front: bool,

    /// The user said yes to closing.
    pub(crate) may_close: bool,
    pub(crate) restarts: bool,
    pub(crate) title: String,
    /// How wide the middle of the top bar was.
    pub(crate) middle: f32,
}

impl KilnWindow {
    /// The project that is open, or that is being opened. None for a file that is in no project.
    pub fn project(&self) -> Option<&Project> {
        project_of(&self.open, &self.opening)
    }
    /// The file that is open, or being opened, without a project.
    pub(crate) fn alone(&self) -> Option<&PathBuf> {
        self.open.as_ref().map_or_else(|| self.opening.as_ref()?.alone.as_ref(), |open| open.alone.as_ref())
    }
    /// What the user calls that which is open: the name of the project, or of the file.
    pub(crate) fn open_name(&self) -> Option<&str> {
        let project = self.open.as_ref().map(|open| &open.project).or(self.opening.as_ref().map(|opening| &opening.project));
        project.map(|project| project.about.name.as_str())
    }
    /// The kind of module with this id.
    pub(crate) fn kind(&self, id: &str) -> Option<&'static Kind> {
        self.program.kinds().iter().copied().find(|kind| kind.id == id)
    }
    /// The screen with this id.
    pub(crate) fn screen(&self, id: &str) -> Option<&'static ScreenKind> {
        self.program.screens().iter().copied().find(|screen| screen.id == id)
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
        asks || ctx.memory(|m| m.top_modal_layer().is_some_and(|layer| layer.id != crate::messages::page_id()))
    }

    /// Whether a view of the big canvas is drawn here.
    pub(crate) fn shows_canvas(&self, place: Where) -> bool {
        place.is_some() || self.page == Page::Canvas
    }
    /// What the user works in, in this window: whose actions are in the menus.
    pub(crate) fn here(&self, place: Where) -> Option<Who> {
        match self.page {
            Page::Screen(id) if place.is_none() => Some(Who::Screen(id)),
            _ if self.shows_canvas(place) => self.views[self.at(place)].module.map(Who::Module),
            _ => None,
        }
    }

    /// Draws one frame of Kiln.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.finish_jobs(&ctx);
        let mut kiln = Requests::new(None);
        (kiln.project, kiln.closing) = (project_of(&self.open, &self.opening), self.leaving.is_some());
        self.program.go_on(&ctx, &mut kiln);
        let asks = kiln.taken();
        self.answer(asks, &ctx, None);
        self.look_at_files(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.leave(Act::Quit, &ctx);
        }
        self.dropped(&ctx, None);
        self.keys(&ctx, None);
        let of = match self.page {
            Page::Home => None,
            Page::Canvas => self.views[0].module.or(Some(BOARD_ID)),
            Page::Screen(id) => Some(id),
        };
        self.wallpaper(ui, of);
        let whole = ui.max_rect();
        let (bar, below) = whole.split_top_bottom_at_y(whole.top() + TOP_BAR);
        self.top_bar(ui, bar);
        self.content(ui, below);
        self.show_views(&ctx);
        self.go_on(&ctx);
        self.over(&ctx, None);
        self.go_on_leaving(&ctx);
        self.keep_copies(&ctx, false);
        self.remember(&ctx);
        self.set_title(&ctx);
    }

    /// Draws the wallpaper of a module, a screen or Home in the window of `ui`, and lets it through the panels there.
    pub(crate) fn wallpaper(&mut self, ui: &mut Ui, of: Option<&'static str>) {
        let ctx = ui.ctx().clone();
        see_through::set(&ctx, self.program.behind(&ctx, of));
        // This window has its look since before that.
        ui.visuals_mut().panel_fill = see_through::fill(&ctx, DOCK);
    }

    /// Draws what is under the bar: Home, the big canvas or a screen.
    fn content(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("kiln_content"));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        if self.page == Page::Canvas && (self.open.is_some() || self.opening.is_some()) {
            return self.show_canvas(&mut ui, rect, None);
        }
        ui.painter().rect_filled(rect, 0.0, see_through::fill(&ctx, BACKGROUND));
        let mut kiln = Requests::new(project_of(&self.open, &self.opening));
        kiln.recent = &self.remembered.recent;
        match self.page {
            Page::Screen(id) => {
                if let Some((_, screen)) = self.screens.iter_mut().find(|(kind, _)| kind.id == id) {
                    ui.push_id(("kiln_screen", id), |ui| screen.show(ui, &mut kiln));
                }
            }
            // The project closed while its canvas showed.
            Page::Canvas | Page::Home => {
                self.page = Page::Home;
                self.program.home(&mut ui, &mut kiln);
            }
        }
        let asks = kiln.taken();
        self.answer(asks, &ctx, None);
    }

    /// Lets everything that is not on the screen go on, and tells what broke.
    fn go_on(&mut self, ctx: &Context) {
        let mut kiln = Requests::new(project_of(&self.open, &self.opening));
        for (_, screen) in self.screens.iter_mut().filter(|(kind, _)| self.page != Page::Screen(kind.id)) {
            screen.hidden(ctx, &mut kiln);
        }
        let asks = kiln.taken();
        self.answer(asks, ctx, None);
        let shows = self.page == Page::Canvas;
        let views = self.views.iter().filter(|view| view.id != 0 || shows);
        let (mut in_sight, mut into, mut shown) = (vec![], vec![], BTreeSet::new());
        for view in views {
            in_sight.extend_from_slice(view.board.in_sight());
            into.extend(view.board.open());
            shown.extend(view.module);
        }
        let Some(open) = &mut self.open else { return };
        shown.extend(in_sight.iter().filter_map(|place| open.kind_of(place.document)).map(|kind| kind.id));
        open.go_on(&in_sight, &into, ctx);
        open.hide(&shown, ctx);
        let news = std::mem::take(&mut open.modules.news);
        for (kind, why) in news {
            self.fail(format!("{} stopped. The rest of Kiln goes on", kind.name), why);
            self.keep_copies(ctx, true);
        }
        self.take_asks(ctx, None);
    }

    /// Says and does what the modules asked in this window.
    pub(crate) fn take_asks(&mut self, ctx: &Context, place: Where) {
        let at = self.at(place);
        let Some(open) = &mut self.open else { return };
        // A step from a panel or a key is work in the canvas too, so Undo is about it from then on.
        let board = &mut self.views[at].board;
        if board.open().is_some_and(|canvas| open.has_done_in(canvas)) {
            board.go_into(board.open());
        }
        let (asked, said) = open.take_asks();
        self.do_all(asked, said, ctx, place);
    }

    /// Says and does what Home, a screen or the program asked.
    pub(crate) fn answer(&mut self, asks: Asks, ctx: &Context, place: Where) {
        self.do_all(asks.asked, asks.said, ctx, place);
    }

    fn do_all(&mut self, asked: Vec<Request>, said: Vec<Said>, ctx: &Context, place: Where) {
        for Said { level, words, details } in said {
            self.messages.say(level, words, details);
        }
        for request in asked {
            self.run(request, ctx, place);
        }
    }

    /// Whether this has to wait until a project is open, or until the user said what happens with the one before.
    fn waits(&self, request: &Request) -> bool {
        let is_about_one = matches!(
            request,
            Request::Canvas
                | Request::Show(_)
                | Request::Go(_)
                | Request::Run(..)
                | Request::New(_)
                | Request::Example(_)
                | Request::Part(_)
                | Request::Open(_)
        );
        let of_screen = matches!(request, Request::Show(id) | Request::Run(id, ..) if self.screen(id).is_some());
        is_about_one && !of_screen && (self.opening.is_some() || self.leaving.is_some())
    }

    /// Does what was asked in this window.
    pub(crate) fn run(&mut self, request: Request, ctx: &Context, place: Where) {
        if self.waits(&request) {
            if matches!(request, Request::Canvas) && self.opening.is_some() {
                self.page = Page::Canvas;
            }
            return self.then.push((request, place));
        }
        let at = self.at(place);
        match request {
            Request::Home => {
                self.page = Page::Home;
                self.focus(ctx, None);
            }
            Request::Canvas => {
                if self.open.is_some() && place.is_none() {
                    self.page = Page::Canvas;
                }
            }
            Request::Show(id) => match self.screen(id) {
                Some(screen) => self.show_screen(screen, ctx),
                None => self.show_module(id, ctx, place),
            },
            Request::Go(thing) => {
                self.run(Request::Canvas, ctx, place);
                self.go_to(thing, place);
            }
            Request::EditedOn(at) => {
                let board = self.open.as_ref().and_then(|open| open.boards.get(&at.document)).filter(|board| board.has(at.item));
                match board.map(|board| board.name(at.item)) {
                    Some(name) => self.messages.lead(format!("Edited on {name}"), format!("Go to {name}"), Request::Go(Thing::Item(at))),
                    None => self.say(Level::Info, "What this comes from is not in this project now"),
                }
            }
            Request::Run(id, list, action) => self.run_action(id, list, action, ctx, place),
            Request::New(kind) => self.new_document(kind, false, ctx, place),
            Request::Example(kind) => self.new_document(kind, true, ctx, place),
            Request::Part(id) => self.add_part(id, ctx, place),
            Request::Open(file) => self.open_file(&file, ctx, place),
            Request::ChooseFile => self.choose_file(ctx),
            Request::ForgetRecent(of) => {
                let of = of.and_then(|id| self.kind(id));
                self.remembered.recent.retain(|file| of.is_some_and(|kind| !kind.opens(file)));
            }
            Request::Add => {
                if self.open.is_some() && self.alone().is_none() && self.shows_canvas(place) {
                    self.views[at].board.open_add();
                }
            }
            Request::Save => self.save(ctx),
            Request::SaveSingle => self.choose_single(ctx, place),
            Request::NewView => {
                if self.open.is_some() {
                    self.new_view(place);
                }
            }
            Request::Close => match (place, self.page) {
                (Some(id), _) => self.close_view(id),
                (None, Page::Screen(_)) => self.page = self.before,
                (None, Page::Canvas) if self.alone().is_some() => self.leave(Act::Project(None), ctx),
                _ => {}
            },
            Request::Fullscreen => {
                let is_full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_full));
            }
            Request::Undo | Request::Redo => {
                if self.shows_canvas(place)
                    && let Some(open) = &mut self.open
                {
                    open.step(&mut self.views[at].board, request == Request::Redo);
                    self.take_asks(ctx, place);
                }
            }
            Request::GoTo(canvas, done) => {
                if let Some(open) = &mut self.open {
                    open.go_to(canvas, done);
                    self.take_asks(ctx, place);
                }
            }
            Request::Search => (self.search, self.over) = (Some(Search::default()), place),
            Request::Help => {
                let id = match self.here(place) {
                    Some(Who::Module(id) | Who::Screen(id)) => Some(id),
                    Some(Who::Board) => Some(BOARD_ID),
                    None => self.shows_canvas(place).then_some(BOARD_ID),
                };
                (self.help, self.over) = (Some(Help::about(id)), place);
            }
            Request::Settings => match self.program.settings().and_then(|id| self.screen(id)) {
                Some(screen) => self.show_screen(screen, ctx),
                None => self.say(Level::Info, NO_SETTINGS),
            },
            Request::Messages => (self.page_of_messages, self.over) = (true, place),
            Request::LookAgain => {
                if let Some(Err(e)) = self.favourites.as_ref().map(Favourites::look_again) {
                    self.fail("Your favourite modules could not be read", e.to_string());
                }
                self.look_at_project();
                self.find_new(ctx);
            }
            Request::Project(folder) => self.leave(Act::Project(folder), ctx),
            Request::Quit => self.leave(Act::Quit, ctx),
            Request::Restart => self.leave(Act::Restart, ctx),
        }
    }

    /// Shows a screen in Kiln's own window.
    fn show_screen(&mut self, kind: &'static ScreenKind, ctx: &Context) {
        if !self.screens.iter().any(|(there, _)| there.id == kind.id) {
            self.screens.push((kind, (kind.make)(ctx)));
        }
        if !matches!(self.page, Page::Screen(_)) {
            self.before = self.page;
        }
        self.page = Page::Screen(kind.id);
        self.focus(ctx, None);
    }

    /// Goes to the group of a module on the big canvas, and adds it when it is not there. Without a project it opens the last
    /// one, or offers to make one.
    fn show_module(&mut self, id: &'static str, ctx: &Context, place: Where) {
        let Some(kind) = self.kind(id) else {
            return self.say(Level::Info, "This edition of Kiln does not have that module");
        };
        let is_of_file = self.alone().is_some_and(|file| kind.opens(file));
        if is_of_file {
            return self.run(Request::Canvas, ctx, place);
        }
        let Some(open) = self.open.as_mut().filter(|open| open.alone.is_none()) else {
            return self.in_last_project(id, [Request::Show(id)], ctx, place);
        };
        let (grid, group) = (open.grid, open.add_module(kind, None, ctx));
        let Some(group) = group else { return };
        self.run(Request::Canvas, ctx, place);
        self.go_to(board::Thing::Group(grid, group), place);
    }

    /// Opens the project that was open last and does this there, or offers to make one for this module.
    fn in_last_project(&mut self, id: &'static str, what: impl IntoIterator<Item = Request>, ctx: &Context, place: Where) {
        let Some(folder) = self.latest_project() else {
            self.page = Page::Home;
            return self.program.make_project(id);
        };
        self.leave(Act::Project(Some(folder)), ctx);
        if self.opening.is_some() || self.leaving.is_some() {
            self.then.extend(what.into_iter().map(|request| (request, place)));
        }
    }

    /// Begins a new document in a module. One that is new has its place in a project.
    fn new_document(&mut self, id: &'static str, is_example: bool, ctx: &Context, place: Where) {
        if self.open.is_none() || self.alone().is_some() {
            let new = if is_example { Request::Example(id) } else { Request::New(id) };
            return self.in_last_project(id, [Request::Show(id), new], ctx, place);
        }
        let Some(kind) = self.kind(id) else { return };
        let new = if is_example { New::Example } else { New::Document };
        self.begin(Wanted { kind, new, at: None, place }, ctx);
    }

    /// The lists of what does things, by its id.
    pub(crate) fn lists(&self, id: &str) -> &'static [&'static ActionList] {
        if id == BOARD_ID {
            return BOARD;
        }
        self.kind(id).map(|kind| kind.actions).or(self.screen(id).map(|screen| screen.actions)).unwrap_or_default()
    }

    /// Shows a module, a screen or the big canvas, and does one of its actions.
    fn run_action(&mut self, id: &'static str, list: &str, action: &str, ctx: &Context, place: Where) {
        let Some(list) = self.lists(id).iter().find(|other| other.id == list) else { return };
        let action = list.get(action);
        if id == BOARD_ID {
            self.run(Request::Canvas, ctx, place);
            return self.act(Who::Board, action, ctx, place);
        }
        if let Some(screen) = self.screen(id) {
            self.show_screen(screen, ctx);
            return self.act(Who::Screen(id), action, ctx, place);
        }
        if !self.shows_canvas(place) || self.here(place) != Some(Who::Module(id)) {
            self.show_module(id, ctx, place);
            if self.open.is_none() {
                return;
            }
        }
        self.act(Who::Module(id), action, ctx, place);
    }

    /// Does an action of what is on the screen, unless it says that it cannot now.
    pub(crate) fn act(&mut self, who: Who, action: &'static Action, ctx: &Context, place: Where) {
        if self.now(who, action.id, place).off.is_some() {
            return;
        }
        let at = self.at(place);
        match who {
            Who::Board => self.views[at].board.run(action.id),
            Who::Module(id) => {
                let Some(open) = &mut self.open else { return };
                let canvas = self.views[at].canvas_of(open, id);
                open.ask(id, |module, kiln| module.run(action, canvas, kiln));
                self.take_asks(ctx, place);
            }
            Who::Screen(id) => {
                let mut kiln = Requests::new(project_of(&self.open, &self.opening));
                if let Some((_, screen)) = self.screens.iter_mut().find(|(kind, _)| kind.id == id) {
                    screen.run(action, &mut kiln);
                }
                let asks = kiln.taken();
                self.answer(asks, ctx, place);
            }
        }
    }

    /// How an action stands now.
    pub(crate) fn now(&self, who: Who, action: &str, place: Where) -> Now {
        let view = &self.views[self.at(place)];
        match (who, &self.open) {
            (Who::Board, Some(_)) if self.shows_canvas(place) => Now { on: None, off: view.board.off(action).map(Into::into) },
            (Who::Board, _) => Now { on: None, off: Some("Open the big canvas first".into()) },
            (Who::Module(id), Some(open)) => {
                let now = open.modules.peek(id, |module| module.now(action, view.canvas_of(open, id)));
                now.unwrap_or_else(|| Now { on: None, off: Some("It stopped. Press Try again in its group".into()) })
            }
            (Who::Module(_), None) => Now::default(),
            (Who::Screen(id), _) => {
                self.screens.iter().find(|(kind, _)| kind.id == id).map(|(_, screen)| screen.now(action)).unwrap_or_default()
            }
        }
    }

    /// Draws what is over this window: messages, questions, the search and the help.
    pub(crate) fn over(&mut self, ctx: &Context, place: Where) {
        // The window it was in is closed.
        if self.over.is_some_and(|id| !self.views.iter().any(|view| view.id == id)) {
            self.over = None;
        }
        if self.over == place {
            if self.page_of_messages && self.messages.show_page(ctx) {
                self.page_of_messages = false;
            }
            self.show_help(ctx);
            self.show_search(ctx);
        }
        self.ask_wanted(ctx, place);
        self.ask_template(ctx, place);
        if place.is_none() {
            self.ask_leaving(ctx);
            self.ask_left(ctx);
        }
        if !self.page_of_messages && self.messages.is_here(ctx) {
            match self.messages.show_note(ctx) {
                Some(crate::messages::Pressed::OpenPage) => (self.page_of_messages, self.over) = (true, place),
                Some(crate::messages::Pressed::Go(request)) => self.run(request, ctx, place),
                Some(crate::messages::Pressed::Close) | None => {}
            }
        }
    }

    /// Writes down what changed of what is remembered.
    fn remember(&mut self, ctx: &Context) {
        self.remembered.zoom = ctx.zoom_factor();
        self.keep_views(ctx, false);
        if let Some(kept) = self.kept.as_ref().filter(|kept| *kept.get() != self.remembered && !ctx.input(|i| i.pointer.any_down()))
            && let Err(e) = kept.change(|kept| *kept = self.remembered.clone())
        {
            // Once is enough: it would fail in every frame.
            self.kept = None;
            self.fail("Kiln cannot remember its files and its size", e);
        }
    }

    /// Names the window after the screen and the project.
    fn set_title(&mut self, ctx: &Context) {
        let mark = if self.open.as_ref().is_some_and(OpenProject::has_unsaved) { "• " } else { "" };
        let project = self.open_name().map(|name| format!("{mark}{name}"));
        let screen = if let Page::Screen(id) = self.page { self.screen(id).map(|screen| screen.name.into()) } else { None };
        let parts = [screen, project, Some(self.program.name().into())];
        let title = parts.into_iter().flatten().collect::<Vec<_>>().join(" - ");
        if title != self.title {
            ctx.send_viewport_cmd_to(viewport(0), ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// The project that is open or being opened, for what asks about it while the rest of the window is in use.
pub(crate) fn project_of<'a>(open: &'a Option<OpenProject>, opening: &'a Option<Opening>) -> Option<&'a Project> {
    match (open, opening) {
        (Some(open), _) => open.alone.is_none().then_some(&open.project),
        (None, Some(opening)) => opening.alone.is_none().then_some(&opening.project),
        (None, None) => None,
    }
}

/// The least a window of Kiln can be.
pub const LEAST: egui::Vec2 = vec2(640.0, 400.0);
