//! The views of the big canvas: the one in Kiln's window, and more windows that each have a place and a zoom of their own. All
//! show the same canvas. What they looked at is kept in the project, on this computer.
use crate::fresh::Wanted;
use crate::module::{Kind, New, Part, Request};
use crate::open::OpenProject;
use crate::window::{BOARD_ID, KilnWindow, LEAST};
use egui::{Context, Id as WidgetId, Pos2, Rect, Ui, UiBuilder, ViewportBuilder, ViewportCommand, ViewportId, pos2};
use kiln_base::files::save_json;
use kiln_controls::message::Card;
use kiln_look::colours::BACKGROUND;
use kiln_look::{see_through, sizes::TOP_BAR};
use kiln_nodes::board::{Item, Place};
use kiln_nodes::id::Id;
use kiln_project::project::Project;
use kiln_work::board::{BoardView, Offer, Thing};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The size of a window that was never open before.
const SIZE: [f32; 2] = [1200.0, 800.0];
/// The file in `state/project/`, and how often it is written at most.
const FILE: &str = "views.json";
const KEEP_EVERY: Duration = Duration::from_secs(2);

/// A window: that of this view, or Kiln's own.
pub(crate) type Where = Option<u64>;

/// A view of the big canvas.
pub struct View {
    /// Names its window. 0 for Kiln's own. Never given twice.
    pub(crate) id: u64,
    pub board: BoardView,
    /// The module that the user works in here: the top bar and the panels are those of it.
    pub module: Option<&'static str>,
    size: [f32; 2],
    /// Where it begins: it has no other place before it was drawn.
    start: Option<(Pos2, f32)>,
}

impl View {
    pub(crate) fn new(id: u64) -> View {
        View { id, board: BoardView::new(), module: None, size: SIZE, start: None }
    }
    /// The canvas of this module that the user is in.
    pub(crate) fn canvas_of(&self, open: &OpenProject, module: &str) -> Option<Place> {
        self.board.open().filter(|canvas| open.kind_of(canvas.document).is_some_and(|kind| kind.id == module))
    }
    /// Lets it begin at this place, with this zoom.
    fn starts_at(&mut self, at: (Pos2, f32)) {
        self.board.go_back_to(at);
        self.start = Some(at);
    }
    fn place(&self) -> Option<(Pos2, f32)> {
        self.board.place().or(self.start)
    }
    pub(crate) fn viewport(&self) -> ViewportId {
        viewport(self.id)
    }
}

/// The window of a view.
pub(crate) fn viewport(id: u64) -> ViewportId {
    if id == 0 { ViewportId::ROOT } else { ViewportId(WidgetId::unique(("kiln_view", id))) }
}

/// What the views looked at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct KeptViews {
    /// The first is the one in Kiln's window.
    views: Vec<KeptView>,
    /// The closed groups, each by its document and its id. They are closed in every view.
    closed: Vec<(Id, Id)>,
}

/// What one view looked at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct KeptView {
    /// What was in the middle. None when all of it was in sight, as at the beginning.
    at: Option<[f32; 2]>,
    zoom: f32,
    /// The canvas that the user was in, by its document and its id.
    into: Option<(Id, Id)>,
    module: Option<String>,
    size: Option<[f32; 2]>,
}

impl KeptViews {
    fn file(project: &Project) -> std::io::Result<PathBuf> {
        Ok(project.state("project").map_err(std::io::Error::other)?.join(FILE))
    }
    /// What a project was left with. All of the canvas in one view when that is not there or cannot be read.
    fn read(project: &Project) -> KeptViews {
        let bytes = KeptViews::file(project).ok().and_then(|file| fs::read(file).ok());
        bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }
}

/// What the add menu offers of Kiln: a module that is not there yet, or a new document of one.
#[derive(Clone, Copy)]
enum Offers {
    Module(&'static Kind),
    Document(&'static Kind),
    /// A part of this document, which the user is in.
    Part(&'static Kind, &'static Part, Id),
}

impl KilnWindow {
    /// What can be added to the big canvas of the open project.
    fn offers(&self, place: Where) -> Vec<(Offers, Offer)> {
        let Some(open) = self.open.as_ref().filter(|open| open.alone.is_none()) else { return vec![] };
        let is_there = |kind: &Kind| open.boards[&open.grid].module_group(kind.id).is_some();
        let kinds = self.program.kinds().iter().copied();
        let (there, others): (Vec<_>, Vec<_>) = kinds.partition(|kind| is_there(kind));
        let new = there.into_iter().filter_map(|kind| {
            let name = format!("New {}", kind.files?.name.to_lowercase());
            let tip = format!("In {}", kind.name);
            Some((Offers::Document(kind), Offer { heading: "New", name, icon: kind.icon, colour: kind.colour, tip }))
        });
        let modules = others.into_iter().map(|kind| {
            let (name, tip) = (kind.name.into(), kind.about.into());
            (Offers::Module(kind), Offer { heading: "Modules", name, icon: kind.icon, colour: kind.colour, tip })
        });
        let parts = self.document_here(place).into_iter().flat_map(|(id, kind)| {
            let offer = |part: &'static Part| Offer {
                heading: kind.name,
                name: part.name.into(),
                icon: kind.icon,
                colour: kind.colour,
                tip: part.tip.into(),
            };
            kind.parts.iter().map(move |part| (Offers::Part(kind, part, id), offer(part)))
        });
        parts.chain(new).chain(modules).collect()
    }

    /// Which of the views this is. Kiln's own when its window is gone.
    pub(crate) fn at(&self, place: Where) -> usize {
        place.and_then(|id| self.views.iter().position(|view| view.id == id)).unwrap_or_default()
    }

    /// Draws the big canvas in a view, with the panels of the module that the user is in round it.
    pub(crate) fn show_canvas(&mut self, ui: &mut Ui, rect: Rect, place: Where) {
        let ctx = ui.ctx().clone();
        // Over a wallpaper its panels are the ground: two of them would hide it.
        if !see_through::is_on(&ctx) {
            ui.painter().rect_filled(rect, 0.0, BACKGROUND);
        }
        self.read_templates();
        let (at, offers) = (self.at(place), self.offers(place));
        if !self.fill_with_file(at) {
            return self.run(Request::Project(None), &ctx, None);
        }
        let Some(open) = &mut self.open else {
            let name = self.open_name().unwrap_or("the project");
            _ = Card::loading(&format!("Opening {name}"), "Kiln looks at all that is in it.").show(ui, rect);
            return;
        };
        let view = &mut self.views[at];
        view.module = view.module.filter(|module| open.boards[&open.grid].module_group(module).is_some());
        (view.board.project, view.board.closed) = (Some(open.grid), self.closed.clone());
        let (offers, rows): (Vec<Offers>, Vec<Offer>) = offers.into_iter().unzip();
        view.board.offers = rows;
        view.board.templates = self.templates.all.clone();
        let free = view.module.and_then(|module| {
            let canvas = view.canvas_of(open, module);
            open.ask(module, |module, kiln| ui.push_id(("kiln_module", view.id), |ui| module.panels(ui, canvas, kiln)).inner)
        });
        let free = free.unwrap_or(rect).intersect(rect);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(free).id_salt("kiln_board"));
        inside.set_clip_rect(free.intersect(ui.clip_rect()));
        let done = open.show(&mut inside, &mut view.board, "Big canvas");
        self.closed.clone_from(&view.board.closed);
        let entered = view.board.works_in().and_then(|canvas| open.kind_of(canvas.document)).map(|kind| kind.id);
        if let Some(module) = done.module.and_then(|key| self.program.kinds().iter().find(|kind| kind.id == key)).map(|kind| kind.id) {
            view.module = Some(module);
        } else if entered.is_some() {
            view.module = entered;
        }
        if let Some(picked) = done.offered {
            match offers[picked.offer] {
                Offers::Module(kind) => {
                    // It can have gone beside another module, out of sight.
                    let (grid, group) = (open.grid, open.add_module(kind, Some(picked.at), &ctx));
                    if let Some(group) = group {
                        self.go_to(Thing::Group(grid, group), place);
                    }
                }
                Offers::Document(kind) => {
                    self.begin(Wanted { kind, new: New::Document, at: Some((picked.at, picked.group)), place }, &ctx);
                }
                Offers::Part(kind, part, document) => {
                    let new = New::Part(part.id, document);
                    self.begin(Wanted { kind, new, at: Some((picked.at, picked.group)), place }, &ctx);
                }
            }
        }
        if let Some(wanted) = done.template {
            self.template(wanted, place);
        }
        self.take_asks(&ctx, place);
    }

    /// Lets a view show only the canvas of the file that is open without a project: the one that the user went to, or the first.
    /// False when that is gone.
    fn fill_with_file(&mut self, at: usize) -> bool {
        let Some(open) = self.open.as_ref().filter(|open| open.alone.is_some()) else { return true };
        let view = &mut self.views[at];
        let canvases = || open.documents.keys().filter_map(|id| Some((*id, open.boards.get(id)?)));
        let first = || canvases().find_map(|(id, board)| Some(Place::canvas(id, *board.canvases.keys().next()?)));
        let now = view.board.open().filter(|canvas| open.boards.get(&canvas.document).is_some_and(|board| board.has(canvas.item)));
        let Some(canvas) = now.or_else(first) else { return false };
        view.board.alone = true;
        view.board.show_full_screen(Some(canvas));
        view.module = open.kind_of(canvas.document).map(|kind| kind.id);
        true
    }

    /// Goes into the first canvas of a document. It fills the work area when `goes`, else the view moves only to bring it in
    /// sight.
    pub(crate) fn enter_document(&mut self, id: Option<Id>, place: Where, goes: bool) {
        let at = self.at(place);
        let (Some(id), Some(open)) = (id, &self.open) else { return };
        let Some(first) = open.boards.get(&id).and_then(|board| board.canvases.keys().next()) else { return };
        let (canvas, view) = (Place::canvas(id, *first), &mut self.views[at]);
        view.board.go_into(Some(canvas));
        view.module = open.kind_of(id).map(|kind| kind.id);
        if goes {
            view.board.go_to(Thing::Item(canvas));
        } else {
            view.board.reveal(canvas);
        }
    }

    /// Goes to something on the big canvas, and into it when it is a canvas.
    pub(crate) fn go_to(&mut self, thing: Thing, place: Where) {
        let at = self.at(place);
        let (Some(open), view) = (&self.open, &mut self.views[at]) else { return };
        let grid = &open.boards[&open.grid];
        view.module = match thing {
            Thing::Group(document, id) if document == open.grid => {
                let module = grid.module_round(Some(id)).and_then(|id| grid.groups.get(&id)?.module.clone());
                module.and_then(|module| self.program.kinds().iter().find(|kind| kind.id == module)).map(|kind| kind.id)
            }
            thing => open.kind_of(thing.document()).map(|kind| kind.id),
        }
        .or(view.module);
        // Out of the canvas of before too: the bar and the panels are those of what was gone to.
        view.board.go_into(match thing {
            Thing::Item(canvas) if matches!(canvas.item, Item::Canvas(_)) => Some(canvas),
            _ => None,
        });
        view.board.go_to(thing);
    }

    /// Opens one more window on the big canvas, at the same place as this one.
    pub(crate) fn new_view(&mut self, place: Where) {
        let from = &self.views[self.at(place)];
        self.last_view += 1;
        let mut new = View::new(self.last_view);
        new.module = from.module;
        if self.alone().is_some() {
            new.board.go_into(from.board.open());
        }
        if let Some(at) = from.place() {
            new.starts_at(at);
        }
        self.views.push(new);
    }

    /// Closes the window of a view.
    pub(crate) fn close_view(&mut self, id: u64) {
        for view in self.views.iter_mut().filter(|view| view.id == id) {
            // A slider that is still held.
            let steps = view.board.end();
            if let Some(open) = &mut self.open {
                steps.into_iter().for_each(|(name, change)| open.keep(&name, change));
                // A stroke that is still drawn in it.
                open.finish();
            }
        }
        self.views.retain(|view| view.id == 0 || view.id != id);
    }

    /// Draws the windows of the other views.
    pub(crate) fn show_views(&mut self, ctx: &Context) {
        if self.open.is_none() {
            return;
        }
        for (id, size) in self.views.iter().skip(1).map(|view| (view.id, view.size)).collect::<Vec<_>>() {
            let name = self.open_name().unwrap_or_default().to_string();
            let builder = ViewportBuilder::default()
                .with_title(format!("{name}, view {} - {}", self.at(Some(id)) + 1, self.program.name()))
                .with_inner_size(size)
                .with_min_inner_size(LEAST);
            ctx.show_viewport_immediate(viewport(id), builder, |ui, _| {
                let (ctx, place) = (ui.ctx().clone(), Some(id));
                self.wallpaper(ui, self.views[self.at(place)].module.or(Some(BOARD_ID)));
                self.dropped(&ctx, place);
                self.keys(&ctx, place);
                let (bar, below) = ui.max_rect().split_top_bottom_at_y(ui.max_rect().top() + TOP_BAR);
                self.view_bar(ui, bar, place);
                let mut inside = ui.new_child(UiBuilder::new().max_rect(below).id_salt("kiln_content"));
                inside.set_clip_rect(below);
                self.show_canvas(&mut inside, below, place);
                self.over(&ctx, place);
                self.note_size(&ctx, id);
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.run(Request::Close, &ctx, place);
                }
            });
        }
    }

    /// Remembers how large the user made a window. Not while it fills the screen.
    fn note_size(&mut self, ctx: &Context, id: u64) {
        let (inner, fills) = ctx.input(|i| {
            let view = i.viewport();
            (view.inner_rect, view.fullscreen == Some(true) || view.maximized == Some(true) || view.minimized == Some(true))
        });
        let size = inner.map(|rect: Rect| rect.size().round()).filter(|size| !fills && size.x >= LEAST.x && size.y >= LEAST.y);
        if let (Some(size), Some(view)) = (size, self.views.iter_mut().find(|view| view.id == id)) {
            view.size = size.into();
        }
    }

    /// Opens the views that a project was left with.
    pub(crate) fn open_views(&mut self) {
        self.forget_templates();
        let Some(open) = &self.open else { return };
        let kept = KeptViews::read(&open.project);
        self.closed = kept.closed.iter().copied().collect::<BTreeSet<_>>();
        let has = |place: &Place| open.boards.get(&place.document).is_some_and(|board| board.has(place.item));
        self.views = vec![View::new(0)];
        for (n, old) in kept.views.iter().enumerate() {
            if n > 0 {
                self.last_view += 1;
                self.views.push(View::new(self.last_view));
            }
            let view = &mut self.views[n];
            if let Some([x, y]) = old.at.filter(|[x, y]| x.is_finite() && y.is_finite() && old.zoom.is_finite() && old.zoom > 0.0) {
                view.starts_at((pos2(x, y), old.zoom));
            }
            view.board.go_into(old.into.map(|(document, id)| Place::canvas(document, id)).filter(has));
            view.module = old.module.as_ref().and_then(|id| self.program.kinds().iter().find(|kind| kind.id == id)).map(|kind| kind.id);
            view.size = old.size.filter(|[w, h]| *w >= LEAST.x && *h >= LEAST.y).unwrap_or(SIZE);
        }
        self.kept_views = (kept, Instant::now());
    }

    /// Writes down what the views look at, when that changed: now and then, or `now`.
    pub(crate) fn keep_views(&mut self, ctx: &Context, now: bool) {
        let Some(open) = self.open.as_ref().filter(|open| open.alone.is_none()) else { return };
        let views = self.views.iter().map(|view| {
            let place = view.place();
            KeptView {
                at: place.map(|(at, _)| [at.x, at.y]),
                zoom: place.map_or(0.0, |(_, zoom)| zoom),
                into: view.board.open().map(|canvas| (canvas.document, canvas.item.id())),
                module: view.module.map(Into::into),
                size: (view.id != 0).then_some(view.size),
            }
        });
        let new = KeptViews { views: views.collect(), closed: self.closed.iter().copied().collect() };
        if new == self.kept_views.0 {
            return;
        }
        let since = self.kept_views.1.elapsed();
        if !now && (since < KEEP_EVERY || ctx.input(|i| i.pointer.any_down())) {
            return ctx.request_repaint_after(KEEP_EVERY.saturating_sub(since));
        }
        let saved = KeptViews::file(&open.project).and_then(|file| save_json(file, &new));
        let was_fine = self.keeps_views;
        self.keeps_views = saved.is_ok();
        self.kept_views = (new, Instant::now());
        if let Err(e) = saved
            && was_fine
        {
            self.fail("Kiln cannot remember where you are on the big canvas", e);
        }
    }

    /// Brings the window of a view to the front.
    pub(crate) fn focus(&self, ctx: &Context, place: Where) {
        let window = self.views[self.at(place)].viewport();
        if ctx.viewport_id() != window {
            ctx.send_viewport_cmd_to(window, ViewportCommand::Focus);
        }
    }
}
