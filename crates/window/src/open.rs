//! The open project: its boards, its documents and modules, one undo for the big canvas and one for each canvas, and what of
//! it is not saved. Without a window.
use crate::copies::Unsaved;
use crate::disk::{self, Found, Scan, Source, ToWrite, Todo, Written, stamp};
use crate::hands::{Document, Hands, Modules, State, words_of};
use crate::messages::Level;
use crate::module::{Asks, Files, Kind, Loaded, Look, Request, Requests, Said};
use crate::previews::{Previews, Wanted};
use egui::{Context, Pos2, Rect, Vec2, pos2, vec2};
use kiln_base::files::is_same_place;
use kiln_base::text::{count, numbered_name};
use kiln_documents::document;
use kiln_look::colours::GROUPS;
use kiln_nodes::board::{Board, Group, Item, Place, Standing, Whole};
use kiln_nodes::follow::{self, Follow};
use kiln_nodes::grid::{self, Grid};
use kiln_nodes::id::Id;
use kiln_nodes::steps::Change;
use kiln_project::project::Project;
use kiln_system::background::{self, Job, StayOpen};
use kiln_undo::{Limit, Step, Steps};
use kiln_work::board::{BoardView, Done};
use semver::Version;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

/// The room of a module's group while nothing is in it, and between things that Kiln puts down.
const ROOM: Vec2 = vec2(720.0, 480.0);
const GAP: f32 = 120.0;
/// How much room a node takes, for finding a free place.
const NODE: Vec2 = vec2(200.0, 160.0);

/// What undo is about: what stands on the board of a document or of the project, or what a canvas holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    Board(Id),
    Canvas(Place),
}

/// At which step everything is. 0 for what is as it was when the project opened. The same number means the same work.
pub type Marks = BTreeMap<Mark, u64>;

/// What a step does to the marks: the number before it, and its own.
struct Turned(Vec<(Mark, u64, u64)>);

impl Turned {
    /// A step with this number, which was just done.
    fn new(of: impl IntoIterator<Item = Mark>, number: u64, marks: &mut Marks) -> Turned {
        Turned(of.into_iter().map(|mark| (mark, marks.insert(mark, number).unwrap_or_default(), number)).collect())
    }
    fn turn(&self, redo: bool, marks: &mut Marks) {
        for (mark, before, own) in &self.0 {
            marks.insert(*mark, if redo { *own } else { *before });
        }
    }
}

/// A step on the boards.
struct BoardStep {
    change: Change,
    turned: Turned,
}

impl Step<(Whole<'_>, &mut Marks)> for BoardStep {
    fn undo(&mut self, (whole, marks): &mut (Whole<'_>, &mut Marks)) {
        self.change.undo(whole);
        self.turned.turn(false, marks);
    }
    fn redo(&mut self, (whole, marks): &mut (Whole<'_>, &mut Marks)) {
        self.change.redo(whole);
        self.turned.turn(true, marks);
    }
    fn bytes(&self) -> usize {
        Step::<Whole>::bytes(&self.change)
    }
}

/// A step in a canvas, as its module keeps it.
struct CanvasStep {
    canvas: Place,
    held: Loaded,
    bytes: usize,
    turned: Turned,
}

impl CanvasStep {
    fn turn(&mut self, (hands, marks): &mut (Hands<'_>, &mut Marks), redo: bool) {
        let Some(kind) = hands.documents.get(&self.canvas.document).map(|document| document.kind.id) else { return };
        if hands.modules.tell(kind, |module| module.turn(self.canvas, &mut self.held, redo)).is_some() {
            self.turned.turn(redo, marks);
        }
    }
}

impl Step<(Hands<'_>, &mut Marks)> for CanvasStep {
    fn undo(&mut self, to: &mut (Hands<'_>, &mut Marks)) {
        self.turn(to, false);
    }
    fn redo(&mut self, to: &mut (Hands<'_>, &mut Marks)) {
        self.turn(to, true);
    }
    fn bytes(&self) -> usize {
        self.bytes
    }
}

/// What is being written.
struct Saving {
    /// What it was when it was taken.
    marks: Marks,
    job: Option<Job<Written>>,
    /// Kiln does not close before it is done.
    _stay: StayOpen,
}

/// The open project.
pub struct OpenProject {
    pub project: Project,
    pub boards: BTreeMap<Id, Board>,
    /// The board of the project itself, on which the documents stand.
    pub grid: Id,
    /// What a newer Kiln wrote in `project.kgrid`.
    other: Map<String, Value>,
    grid_backs_up: bool,
    grid_stamp: disk::Stamp,
    /// Every document, also one that was deleted and can come back.
    pub documents: BTreeMap<Id, Document>,
    pub modules: Modules,
    steps: Steps<BoardStep>,
    drawn: BTreeMap<Place, Steps<CanvasStep>>,
    marks: Marks,
    saved: Marks,
    /// The steps so far, for their numbers.
    number: u64,
    saving: Option<Saving>,
    /// Save once more after that.
    saves_again: bool,
    follow: Follow,
    pub states: BTreeMap<Place, follow::State>,
    previews: Previews,
    /// Asked and said since the window looked.
    asks: Asks,
}

/// All modules at once. Only some fields are borrowed, so that the boards can be used beside it.
macro_rules! hands {
    ($this:ident) => {
        Hands {
            filled: $this.documents.iter().filter(|(id, _)| $this.boards.contains_key(id)).map(|(_, document)| document.kind.id).collect(),
            modules: &mut $this.modules,
            documents: &mut $this.documents,
            previews: &mut $this.previews,
            kiln: Requests::with(&$this.project, &$this.follow),
        }
    };
}

impl OpenProject {
    /// A project with what was read of it. Modules with documents that the big canvas does not know yet are added to it.
    pub(crate) fn new(project: Project, grid: Id, scan: Scan, ctx: &Context, kinds: &[&'static Kind]) -> OpenProject {
        let Grid { board, other, wrongs, mended } = scan.grid;
        let mut new = OpenProject {
            project,
            boards: [(grid, board)].into(),
            grid,
            other,
            grid_backs_up: !wrongs.is_empty(),
            grid_stamp: scan.grid_stamp,
            documents: BTreeMap::new(),
            modules: Modules::default(),
            steps: Steps::new(Limit::default()),
            drawn: BTreeMap::new(),
            marks: Marks::new(),
            saved: Marks::new(),
            number: 0,
            saving: None,
            saves_again: false,
            follow: Follow::new(),
            states: BTreeMap::new(),
            previews: Previews::default(),
            asks: Asks::default(),
        };
        let list = |wrongs: &[kiln_nodes::fields::Wrong]| wrongs.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
        if !wrongs.is_empty() {
            let words = "Parts of the big canvas could not be read. Kiln keeps the old file when you save";
            new.says(Level::Warning, words, Some(list(&wrongs)));
        }
        if !mended.is_empty() {
            new.says(Level::Info, "The big canvas was mended", Some(list(&mended)));
            new.changed(Mark::Board(grid));
        }
        let added = new.boards[&grid].groups.values().filter_map(|group| group.module.clone());
        for key in added.collect::<Vec<_>>() {
            if let Some(kind) = kinds.iter().find(|kind| kind.id == key) {
                new.modules.start(kind, ctx);
            }
        }
        new.take_in(scan.found, ctx);
        let told = new.change_freely(|whole| whole.mend());
        if !told.is_empty() {
            new.says(Level::Warning, "Some wires could not stay and were cut", Some(told.join("\n")));
            // Which documents lost one is not said, so all of them that are open now are written.
            let open: Vec<Id> = new.documents.iter().filter(|(_, document)| document.is_open()).map(|(id, _)| *id).collect();
            open.into_iter().for_each(|id| new.changed(Mark::Board(id)));
            new.changed(Mark::Board(grid));
        }
        new
    }

    /// Takes documents in that were found. One that the big canvas does not know gets a free place in the group of its module.
    pub(crate) fn take_in(&mut self, found: Vec<Found>, ctx: &Context) {
        let mut failed = vec![];
        for Found { kind, file, stamp, look, is_copy } in found {
            let Look { board, light, wrongs } = match look {
                Ok(look) => look,
                Err(e) => {
                    failed.push(format!("{}\n{e}", file.display()));
                    continue;
                }
            };
            if !self.modules.start(kind, ctx) {
                continue;
            }
            let id = board.id;
            let is_known = self.boards.contains_key(&id);
            if let Some(renamed) = self.documents.get_mut(&id).filter(|document| is_known && !document.file.exists()) {
                (renamed.file, renamed.stamp) = (file, stamp);
                continue;
            }
            if self.modules.tell(kind.id, |module| module.seen(id, light)).is_none() {
                continue;
            }
            if self.documents.contains_key(&id) {
                // It was deleted here, and someone put its file back: Undo must not bring it a second time.
                self.start_over(id);
            }
            let mut document = Document::new(kind, file, stamp);
            document.backs_up = !wrongs.is_empty();
            if !wrongs.is_empty() {
                let words = format!("Parts of {} could not be read. Kiln keeps the old file when you save it", document.name());
                let list: Vec<_> = wrongs.iter().map(ToString::to_string).collect();
                self.says(Level::Warning, words, Some(list.join("\n")));
            }
            self.documents.insert(id, document);
            self.boards.insert(id, board);
            if is_copy {
                // Until it is saved, the file has the id of the other one.
                self.changed(Mark::Board(id));
            }
            self.place(kind, id);
        }
        if !failed.is_empty() {
            let words = format!("{} could not be read, so it is not on the big canvas", count(failed.len(), "file"));
            self.says(Level::Error, words, Some(failed.join("\n\n")));
        }
    }

    /// Gives a document a free place in the group of its module, when the big canvas does not know it.
    fn place(&mut self, kind: &'static Kind, id: Id) {
        if self.boards[&self.grid].documents.contains_key(&id) {
            return;
        }
        let group = self.group_for(kind, None).0;
        let at = self.free_in(group, id);
        let grid = self.boards.get_mut(&self.grid).expect("the board of the project is always there");
        grid.documents.insert(id, Standing { at, group: Some(group), ..Standing::default() });
        self.changed(Mark::Board(self.grid));
        // Undoing what added the group would take it away from under this one.
        self.steps.start_over();
    }

    /// Shows a message in the next frame.
    fn says(&mut self, level: Level, words: impl Into<String>, details: Option<String>) {
        self.asks.said.push((level, words.into(), details));
    }

    /// Notes that something is another one than in its file, without a step of undo.
    fn changed(&mut self, mark: Mark) {
        self.number += 1;
        self.marks.insert(mark, self.number);
    }

    /// Does something with the boards that undo does not know of.
    fn change_freely<R>(&mut self, job: impl FnOnce(&mut Whole) -> R) -> R {
        let mut hands = hands!(self);
        let done = job(&mut Whole { boards: &mut self.boards, contents: &mut hands });
        let asks = hands.kiln.taken();
        self.asks.add(asks);
        done
    }

    /// Changes the boards as one step of undo. Nothing changes when a module breaks at it.
    pub(crate) fn change(&mut self, name: &str, job: impl FnOnce(&mut Whole) -> Change) {
        match catch_unwind(AssertUnwindSafe(|| self.change_freely(job))) {
            Ok(change) => self.keep(name, change),
            Err(why) => self.modules.last_breaks(words_of(why)),
        }
    }

    /// Keeps a change that was done as a step.
    pub(crate) fn keep(&mut self, name: &str, change: Change) {
        if change.is_empty() {
            return;
        }
        self.number += 1;
        let turned = Turned::new(change.documents().into_iter().map(Mark::Board), self.number, &mut self.marks);
        self.steps.add(name, BoardStep { change, turned });
    }

    /// Calls a module. None when it broke, or does now.
    pub(crate) fn ask<R>(&mut self, kind: &str, ask: impl FnOnce(&mut dyn crate::Module, &mut Requests) -> R) -> Option<R> {
        let mut hands = hands!(self);
        let answer = hands.ask(kind, |module, kiln| ask(module, kiln));
        let asks = hands.kiln.taken();
        self.asks.add(asks);
        answer
    }

    /// Draws the big canvas in a view, and keeps what was done there.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, view: &mut BoardView, name: &str) -> Done {
        let drawn = catch_unwind(AssertUnwindSafe(|| {
            let mut hands = hands!(self);
            let done = view.show(ui, name, &mut self.boards, &mut hands, &self.states);
            (done, hands.kiln.taken())
        }));
        match drawn {
            Ok((mut done, asks)) => {
                self.asks.add(asks);
                for (name, change) in std::mem::take(&mut done.steps) {
                    self.keep(&name, change);
                }
                done
            }
            Err(why) => {
                self.modules.last_breaks(words_of(why));
                ui.ctx().request_repaint();
                Done::default()
            }
        }
    }

    /// What the modules asked and said. Their steps and changes are kept here.
    pub(crate) fn take_asks(&mut self) -> (Vec<Request>, Vec<Said>) {
        let Asks { asked, mut said, did, changes } = std::mem::take(&mut self.asks);
        for did in did {
            self.number += 1;
            let turned = Turned::new([Mark::Canvas(did.canvas)], self.number, &mut self.marks);
            let step = CanvasStep { canvas: did.canvas, held: did.held, bytes: did.bytes, turned };
            self.drawn.entry(did.canvas).or_insert_with(|| Steps::new(Limit::default())).add(&did.name, step);
        }
        for (name, change) in changes {
            self.change(&name, change);
        }
        said.append(&mut self.asks.said);
        (asked, said)
    }

    /// The name of the step that Undo undoes in this view, or that Redo does again: that of the canvas that was worked in
    /// last, or of the boards.
    pub fn next_step(&self, view: &BoardView, redo: bool) -> Option<String> {
        let name = match view.works_in() {
            Some(canvas) => {
                let past = self.drawn.get(&canvas)?.past();
                if redo { past.redo_name() } else { past.undo_name() }
            }
            None if redo => self.steps.past().redo_name(),
            None => view.unkept().or(self.steps.past().undo_name()),
        };
        name.map(Into::into)
    }

    /// Undoes it, or does it again.
    pub(crate) fn step(&mut self, view: &mut BoardView, redo: bool) {
        let canvas = view.works_in();
        let stopped = match canvas {
            Some(canvas) => self.kind_of(canvas.document).filter(|kind| self.modules.is_stopped(kind.id)),
            None => self.modules.lost(),
        };
        if let Some(kind) = stopped {
            return self.says(Level::Info, format!("{} stopped. Press Try again in its group first", kind.name), None);
        }
        let mut hands = hands!(self);
        let worked = match view.works_in() {
            Some(canvas) => {
                hands.open_now(canvas.document);
                let mut to = (hands, &mut self.marks);
                if let Some(steps) = self.drawn.get_mut(&canvas) {
                    _ = if redo { steps.forward(&mut to) } else { steps.back(&mut to) };
                }
                hands = to.0;
                Ok(())
            }
            None => catch_unwind(AssertUnwindSafe(|| {
                if !redo && view.unkept().is_some() {
                    return view.take_back(&mut self.boards, &mut hands);
                }
                let mut to = (Whole { boards: &mut self.boards, contents: &mut hands }, &mut self.marks);
                _ = if redo { self.steps.forward(&mut to) } else { self.steps.back(&mut to) };
            })),
        };
        let asks = hands.kiln.taken();
        self.asks.add(asks);
        if let Err(why) = worked {
            self.modules.last_breaks(words_of(why));
        }
        if let Some(canvas) = canvas.filter(|canvas| self.kind_of(canvas.document).is_some_and(|kind| self.modules.is_stopped(kind.id))) {
            // It broke in the middle of a step, so nobody knows how the canvas is now.
            self.drawn.remove(&canvas);
            self.changed(Mark::Canvas(canvas));
        }
    }

    /// The colour of a module, by its number in a file.
    fn colour(kind: &Kind) -> u8 {
        GROUPS.iter().position(|colour| *colour == kind.colour).unwrap_or_default() as u8
    }

    /// The group of a module on the big canvas, and how it was added when it was not there.
    fn group_for(&mut self, kind: &'static Kind, at: Option<[i32; 2]>) -> (Id, Change) {
        let grid = self.grid;
        if let Some(group) = self.boards[&grid].module_group(kind.id) {
            return (group, Change::default());
        }
        let groups: Vec<Id> = self.boards[&grid].groups.iter().filter(|(_, group)| group.group.is_none()).map(|(id, _)| *id).collect();
        let taken: Vec<Rect> = groups.into_iter().filter_map(|id| self.extent(id)).collect();
        // Two modules never stand on each other.
        let is_free = |at: &[i32; 2]| {
            let room = Rect::from_min_size(pos2(at[0] as f32, at[1] as f32), ROOM).expand(GAP / 2.0);
            !taken.iter().any(|other| other.intersects(room))
        };
        let [left, top] = at.filter(is_free).unwrap_or_else(|| {
            let right = taken.iter().map(|at| at.right() + GAP).reduce(f32::max);
            [right.unwrap_or_default() as i32, 0]
        });
        let home = Some([left, top, ROOM.x as i32, ROOM.y as i32]);
        let new = Group { name: kind.name.into(), module: Some(kind.id.into()), colour: Self::colour(kind), home, ..Group::default() };
        self.change_freely(|whole| whole.group(grid, &[], &[], new)).expect("nothing goes in it yet, so nothing is refused")
    }

    /// Adds a module to the big canvas, and gives its group.
    pub(crate) fn add_module(&mut self, kind: &'static Kind, at: Option<[i32; 2]>, ctx: &Context) -> Option<Id> {
        if !self.modules.start(kind, ctx) {
            return None;
        }
        let (group, change) = self.group_for(kind, at);
        self.keep(&format!("Add {}", kind.name), change);
        Some(group)
    }

    /// Where a document has room from its own corner on.
    fn round_document(&mut self, id: Id) -> Option<Rect> {
        let hands = hands!(self);
        let board = self.boards.get(&id)?;
        let at = |at: [i32; 2], size: Vec2| Rect::from_min_size(pos2(at[0] as f32, at[1] as f32), size);
        let size = |id: &Id| kiln_work::board::Face::size(&hands, Place::canvas(board.id, *id));
        let canvases = board.canvases.iter().map(|(id, canvas)| at(canvas.at, size(id)));
        let nodes = board.nodes.values().map(|node| at(node.at, NODE));
        let comments = board.comments.values().map(|comment| at(comment.at, vec2(comment.size[0] as f32, comment.size[1] as f32)));
        canvases.chain(nodes).chain(comments).reduce(Rect::union)
    }

    /// The room that a group of the big canvas takes, with all that is in it.
    fn extent(&mut self, group: Id) -> Option<Rect> {
        let grid = &self.boards[&self.grid];
        let home =
            grid.groups.get(&group)?.home.map(|[x, y, w, h]| Rect::from_min_size(pos2(x as f32, y as f32), vec2(w as f32, h as f32)));
        let documents: Vec<(Id, [i32; 2])> =
            grid.all_in(group).into_iter().filter_map(|item| Some((item.id(), grid.documents.get(&item.id())?.at))).collect();
        let rooms = documents.into_iter().filter_map(|(id, [x, y])| Some(self.round_document(id)?.translate(vec2(x as f32, y as f32))));
        rooms.collect::<Vec<_>>().into_iter().chain(home).reduce(Rect::union)
    }

    /// A free place for a document in the group of its module: right of what is there, or below it when the group would reach
    /// into that of another module.
    fn free_in(&mut self, group: Id, id: Id) -> [i32; 2] {
        let own = self.round_document(id).unwrap_or(Rect::ZERO);
        let grid = &self.boards[&self.grid];
        let home = grid.groups[&group].home;
        let corner = home.map_or(Pos2::ZERO, |[x, y, ..]| pos2(x as f32, y as f32)) + Vec2::splat(GAP / 2.0);
        let is_empty = !grid.all_in(group).iter().any(|item| matches!(item, Item::Document(_)));
        let others: Vec<Id> = grid.groups.iter().filter(|(id, other)| **id != group && other.module.is_some()).map(|(id, _)| *id).collect();
        let others: Vec<Rect> = others.into_iter().filter_map(|id| self.extent(id)).collect();
        let at = match self.extent(group).filter(|_| !is_empty) {
            None => corner,
            Some(all) => {
                let right = pos2(all.right() + GAP, corner.y);
                let room = all.union(Rect::from_min_size(right, own.size())).expand(GAP / 2.0);
                let is_free = !others.iter().any(|other| other.intersects(room));
                if is_free { right } else { pos2(corner.x, all.bottom() + GAP) }
            }
        };
        let at = at - own.min;
        [at.x.round() as i32, at.y.round() as i32]
    }

    /// Begins a new document of a module, and gives the first thing in it. `at`: where its corner goes, and in which group
    /// inside that of the module.
    pub(crate) fn new_document(
        &mut self,
        kind: &'static Kind,
        at: Option<([i32; 2], Option<Id>)>,
        is_example: bool,
        ctx: &Context,
    ) -> Option<Id> {
        let files = kind.files?;
        if !self.modules.start(kind, ctx) {
            return None;
        }
        let id = Id::random();
        // The module answers only for a document that there is.
        self.documents.insert(id, Document { state: State::Open, ..Document::new(kind, self.free_file(&files), None) });
        let Some(board) = self.ask(kind.id, |module, _| module.start(id, is_example)).flatten() else {
            self.documents.remove(&id);
            return None;
        };
        self.boards.insert(id, board);
        let (own, mut change) = self.group_for(kind, None);
        let inside = at.and_then(|(at, group)| Some((at, group?)));
        let inside = inside.filter(|(_, group)| self.boards[&self.grid].module_round(Some(*group)) == Some(own));
        let (at, group) = inside.unwrap_or_else(|| (self.free_in(own, id), own));
        let grid = self.grid;
        change.and(self.change_freely(|whole| whole.add_document(grid, id, Standing { at, group: Some(group), ..Standing::default() })));
        self.keep(&format!("New {}", files.name.to_lowercase()), change);
        Some(id)
    }

    /// The file of a new document: the first name that nobody has.
    fn free_file(&self, files: &Files) -> PathBuf {
        let folder = self.project.folder.join(files.folder);
        let path = |name: &str| folder.join(format!("{name}.{}", files.end));
        let is_taken = |name: &str| path(name).exists() || self.documents.values().any(|document| document.file == path(name));
        path(&numbered_name(&format!("New {}", files.name.to_lowercase()), " ", is_taken))
    }

    /// The document in this file.
    pub fn in_file(&self, file: &Path) -> Option<Id> {
        let there = self.documents.iter().filter(|(id, _)| self.boards.contains_key(id));
        there.into_iter().find(|(_, document)| is_same_place(&document.file, file)).map(|(id, _)| *id)
    }

    /// The module whose things these are.
    pub fn kind_of(&self, document: Id) -> Option<&'static Kind> {
        self.documents.get(&document).map(|document| document.kind)
    }

    /// Reads all of a document on a thread, when nobody did.
    pub(crate) fn open_soon(&mut self, id: Id, ctx: &Context) {
        let modules = &self.modules;
        let is_wanted = |document: &&mut Document| {
            matches!(document.state, State::Seen) && document.job.is_none() && modules.takes_work(document.kind.id)
        };
        let Some(document) = self.documents.get_mut(&id).filter(is_wanted) else { return };
        let Some(files) = document.kind.files else { return };
        let (file, wake) = (document.file.clone(), ctx.clone());
        document.job = Some(background::start(move || wake.request_repaint(), move || disk::load(&files, &file, id)));
    }

    /// What goes on between two frames: documents that were read, what the nodes give, and pictures. `in_sight` is what the
    /// views show, and `into` the canvases that the user is in.
    pub(crate) fn go_on(&mut self, in_sight: &[Place], into: &[Place], ctx: &Context) {
        self.modules.take_fell();
        for id in self.documents.keys().copied().collect::<Vec<_>>() {
            let Some(read) = self.documents.get_mut(&id).and_then(|document| background::take(&mut document.job)) else { continue };
            let read = read.unwrap_or_else(|| Err(std::io::Error::other("its module stopped while it was read")));
            let mut hands = hands!(self);
            hands.opened(id, read);
            let asks = hands.kiln.taken();
            self.asks.add(asks);
        }
        into.iter().for_each(|canvas| self.open_soon(canvas.document, ctx));
        // Nobody works out what belongs to a document that is only seen.
        let is_open = |place: &&Place| self.documents.get(&place.document).is_some_and(Document::is_open);
        let wanted: Vec<Place> = in_sight.iter().filter(is_open).copied().collect();
        let (wake, mut sources) = (ctx.clone(), BTreeSet::new());
        let worked = catch_unwind(AssertUnwindSafe(|| {
            let mut follow = std::mem::take(&mut self.follow);
            let mut hands = hands!(self);
            let whole = Whole { boards: &mut self.boards, contents: &mut hands };
            let mut left = wanted.clone();
            while let Some(place) = left.pop() {
                let from = whole.wires_into(place).into_iter().map(|wire| wire.from.place);
                left.extend(from.filter(|from| sources.insert(*from)));
            }
            let states = follow.refresh(&whole, &wanted, move || wake.request_repaint());
            (follow, states)
        }));
        match worked {
            Ok((follow, states)) => (self.follow, self.states) = (follow, states),
            Err(why) => self.modules.last_breaks(words_of(why)),
        }
        let sources: BTreeSet<Id> = sources.into_iter().map(|place| place.document).collect();
        sources.into_iter().for_each(|id| self.open_soon(id, ctx));
        let OpenProject { previews, documents, boards, project, .. } = self;
        previews.go_on(ctx, project, |id| {
            let document = documents.get(&id)?;
            Some(Wanted { kind: document.kind, file: document.file.clone(), board: boards.get(&id)?.clone() })
        });
    }

    /// Lets the modules that are not on the screen go on with what they do.
    pub(crate) fn hide(&mut self, shown: &BTreeSet<&'static str>, ctx: &Context) {
        for kind in self.modules.kinds().into_iter().filter(|kind| !shown.contains(kind.id)) {
            self.ask(kind.id, |module, kiln| module.hidden(ctx, kiln));
        }
    }

    /// Whether what this mark is about is another one than in its file.
    fn differs(&self, mark: Mark) -> bool {
        let at = |marks: &Marks| marks.get(&mark).copied().unwrap_or_default();
        at(&self.marks) != at(&self.saved)
    }

    /// Whether a document has to be written, or its file put away.
    pub fn is_unsaved(&self, id: Id) -> bool {
        let Some(document) = self.documents.get(&id) else { return false };
        let Some(board) = self.boards.get(&id) else {
            // One that could not be read keeps its file, even when it was deleted.
            return document.stamp.is_some() && !matches!(document.state, State::Failed(_));
        };
        document.stamp.is_none()
            || self.differs(Mark::Board(id))
            || board.canvases.keys().any(|canvas| self.differs(Mark::Canvas(Place::canvas(id, *canvas))))
    }

    /// Whether the project has work that is not in its files.
    pub fn has_unsaved(&self) -> bool {
        self.differs(Mark::Board(self.grid)) || self.documents.keys().any(|id| self.is_unsaved(*id))
    }

    /// The names of what is not saved.
    pub fn unsaved_names(&self) -> Vec<String> {
        let documents = self.documents.iter().filter(|(id, _)| self.is_unsaved(**id)).map(|(_, document)| document.name());
        let grid = self.differs(Mark::Board(self.grid)).then(|| GRID_NAME.into());
        documents.chain(grid).collect()
    }

    /// Whether it is being written.
    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Writes all that is not saved, on a thread.
    pub(crate) fn save(&mut self, version: Version, ctx: &Context) {
        if self.saving.is_some() {
            self.saves_again = true;
            return;
        }
        let unsaved: Vec<Id> = self.documents.keys().copied().filter(|id| self.is_unsaved(*id)).collect();
        let (mut documents, mut gone) = (vec![], vec![]);
        for id in unsaved {
            let (kind, file) = (self.documents[&id].kind, self.documents[&id].file.clone());
            let Some(board) = self.boards.get(&id).cloned() else {
                // Undo can bring it back, and its file will not be there.
                self.open_now(id);
                if self.documents[&id].is_open() {
                    gone.push((id, kind, file));
                }
                continue;
            };
            let source = match self.source(id) {
                Ok(source) => source,
                Err(why) => {
                    self.says(Level::Error, format!("{} was not saved", self.documents[&id].name()), Some(why));
                    continue;
                }
            };
            let Document { stamp, mut backs_up, .. } = self.documents[&id];
            // What it gives may be half changed.
            backs_up |= self.modules.is_stopped(kind.id);
            documents.push(ToWrite { id, kind, file, is_new: stamp.is_none(), source, board, backs_up });
        }
        let grid = self.differs(Mark::Board(self.grid));
        let grid = grid.then(|| (self.boards[&self.grid].clone(), self.other.clone(), self.grid_backs_up));
        if documents.is_empty() && gone.is_empty() && grid.is_none() {
            return;
        }
        let todo = Todo { project: self.project.clone(), version, documents, gone, grid };
        let wake = ctx.clone();
        let job = background::start(move || wake.request_repaint(), move || disk::write(todo));
        self.saving = Some(Saving { marks: self.marks.clone(), job: Some(job), _stay: background::stay_open() });
    }

    /// Reads all of a document now.
    fn open_now(&mut self, id: Id) {
        let mut hands = hands!(self);
        hands.open_now(id);
        let asks = hands.kiln.taken();
        self.asks.add(asks);
    }

    /// What a document is written from now.
    fn source(&mut self, id: Id) -> std::result::Result<Source, String> {
        let document = &self.documents[&id];
        let kind = document.kind;
        match &document.state {
            State::Seen => Ok(Source::File),
            State::Failed(why) => Err(format!("It could not be read, so its file stays as it is\n{why}")),
            // One that broke is asked too: most often only what it draws is wrong.
            State::Open => self.copy_of(kind, id).map(Source::Module).ok_or_else(|| format!("{} stopped", kind.name)),
        }
    }

    fn copy_of(&self, kind: &Kind, id: Id) -> Option<Loaded> {
        self.modules.peek_anyway(kind.id, |module| module.copy(id))
    }

    /// Takes what was written. None while it goes on, or nothing did. Else the files that were saved, and whether all went
    /// well.
    pub(crate) fn saved(&mut self, version: &Version, ctx: &Context) -> Option<(Vec<(&'static Kind, PathBuf)>, bool)> {
        let written = background::take(&mut self.saving.as_mut()?.job)?;
        let marks = self.saving.take()?.marks;
        let Some(written) = written else {
            self.says(Level::Error, "The project was not saved", Some("Kiln made a mistake while it was written.".into()));
            return Some((vec![], false));
        };
        let (mut files, mut failed) = (vec![], vec![]);
        for (id, file, done) in written.documents {
            let Some(document) = self.documents.get_mut(&id) else { continue };
            match done {
                Ok(stamp) => {
                    (document.stamp, document.file, document.backs_up) = (stamp, file.clone(), false);
                    let own = |mark: &Mark| match mark {
                        Mark::Board(own) => *own == id,
                        Mark::Canvas(canvas) => canvas.document == id,
                    };
                    self.saved.retain(|mark, _| !own(mark));
                    self.saved.extend(marks.iter().filter(|(mark, _)| own(mark)).map(|(mark, number)| (*mark, *number)));
                    self.previews.forget(id);
                    files.push((document.kind, file));
                }
                Err(e) => failed.push(format!("{}\n{e}", file.display())),
            }
        }
        for (id, file, done) in written.gone {
            match (done, self.documents.get_mut(&id)) {
                (Ok(()), Some(document)) => document.stamp = None,
                (Err(e), _) => failed.push(format!("{} could not be put away\n{e}", file.display())),
                _ => {}
            }
        }
        match written.grid {
            Some(Ok(stamp)) => {
                (self.grid_stamp, self.grid_backs_up) = (stamp, false);
                let mark = Mark::Board(self.grid);
                match marks.get(&mark) {
                    Some(number) => _ = self.saved.insert(mark, *number),
                    None => _ = self.saved.remove(&mark),
                }
            }
            Some(Err(e)) => failed.push(format!("{}\n{e}", grid::file_of(&self.project).display())),
            None => {}
        }
        // The rest can have been changed meanwhile.
        self.project.about.kiln_version = written.project.about.kiln_version;
        let is_fine = failed.is_empty();
        if !is_fine {
            self.says(Level::Error, format!("{} not saved", was(failed.len())), Some(failed.join("\n\n")));
        }
        if std::mem::take(&mut self.saves_again) && is_fine {
            self.save(version.clone(), ctx);
        }
        Some((files, is_fine))
    }

    /// Everything that is not saved, for the safety copies.
    pub(crate) fn work(&mut self, version: &Version) -> Vec<Unsaved> {
        let mut all = vec![];
        if self.differs(Mark::Board(self.grid)) {
            let (board, other, version) = (self.boards[&self.grid].clone(), self.other.clone(), version.clone());
            all.push(Unsaved {
                id: self.grid,
                changes: self.marks_of(self.grid),
                kind: grid::KIND.into(),
                name: GRID_NAME.into(),
                file: None,
                work: Box::new(move || grid::to_document(&board, &other, &version)),
            });
        }
        let unsaved: Vec<Id> = self.documents.keys().copied().filter(|id| self.boards.contains_key(id) && self.is_unsaved(*id)).collect();
        for id in unsaved {
            let document = &self.documents[&id];
            let (kind, name, file) = (document.kind, document.name(), document.file.clone());
            let own = document.stamp;
            let (source, board, version, path) = (self.source(id), self.boards[&id].clone(), version.clone(), file.clone());
            // A new one has only the name of a file that is not there yet, and that another one can take.
            let own = own.map(|_| file);
            let work = move || {
                let loaded = match source.map_err(std::io::Error::other)? {
                    Source::Module(loaded) => loaded,
                    Source::File => disk::load(&kind.files.expect("it has a file"), &path, id)?.0,
                };
                disk::document_of(kind, &loaded, &board, &version)
            };
            all.push(Unsaved { id, changes: self.marks_of(id), kind: kind.id.into(), name, file: own, work: Box::new(work) });
        }
        all
    }

    /// At which steps a document is.
    fn marks_of(&self, id: Id) -> Marks {
        let own = |mark: &Mark| matches!(mark, Mark::Board(own) if *own == id) || matches!(mark, Mark::Canvas(own) if own.document == id);
        self.marks.iter().filter(|(mark, _)| own(mark)).map(|(mark, number)| (*mark, *number)).collect()
    }

    /// Writes one document as a single file, with all that is in it, for someone else. Gives what has to run on a thread.
    pub(crate) fn single(&mut self, id: Id, version: Version) -> Option<impl FnOnce(&Path) -> Result<()> + Send + 'static> {
        let (kind, file) = (self.documents.get(&id)?.kind, self.documents.get(&id)?.file.clone());
        let (source, board) = (self.source(id), self.boards.get(&id)?.clone());
        Some(move |to: &Path| {
            let loaded = match source.map_err(std::io::Error::other)? {
                Source::Module(loaded) => loaded,
                Source::File => disk::load(&kind.files.expect("it has a file"), &file, id)?.0,
            };
            document::save_single(to, &disk::document_of(kind, &loaded, &board, &version)?)
        })
    }

    /// Puts work in the place of what is there, after a crash. It is not saved then. `file` is None for a document that never
    /// was, and that the user knew by `name`.
    pub(crate) fn bring_back(
        &mut self,
        kind: &'static Kind,
        file: Option<PathBuf>,
        name: &str,
        document: document::Document,
        ctx: &Context,
    ) -> Result<()> {
        let files = kind.files.ok_or_else(|| std::io::Error::other("this module opens no files"))?;
        let Look { board, .. } = disk::look_in(&files, &document.entries, None)?;
        let id = board.id;
        let loaded = disk::load_from(&files, document.entries, id)?;
        if !self.modules.start(kind, ctx) || self.modules.tell(kind.id, |module| module.open(id, loaded)).is_none() {
            return Err(std::io::Error::other("its module stopped"));
        }
        let stamp = file.as_deref().and_then(stamp);
        let file = file.unwrap_or_else(|| self.project.folder.join(files.folder).join(format!("{name}.{}", files.end)));
        let now = Document { state: State::Open, ..Document::new(kind, file, stamp) };
        self.documents.insert(id, now);
        self.boards.insert(id, board);
        self.changed(Mark::Board(id));
        self.start_over(id);
        self.place(kind, id);
        Ok(())
    }

    /// The same for the big canvas.
    pub(crate) fn bring_back_grid(&mut self, document: &document::Document) -> Result<()> {
        let grid = Grid::from_document(self.grid, document)?;
        (self.other, _) = (grid.other, self.boards.insert(self.grid, grid.board));
        self.changed(Mark::Board(self.grid));
        self.start_over(self.grid);
        Ok(())
    }

    /// A document is another one than the steps know: they cannot be undone any more.
    fn start_over(&mut self, id: Id) {
        self.drawn.retain(|canvas, _| canvas.document != id);
        self.steps.start_over();
        self.previews.forget(id);
    }

    /// The files to look at now and then, with what was known of them.
    pub(crate) fn watched(&self) -> Vec<(Id, PathBuf)> {
        let there = self.documents.iter().filter(|(id, document)| self.boards.contains_key(id) && document.stamp.is_some());
        there.map(|(id, document)| (*id, document.file.clone())).chain([(self.grid, grid::file_of(&self.project))]).collect()
    }

    /// The disk says `now` of a file: reads it again when another program changed it, but never over work that is not saved.
    pub(crate) fn changed_outside(&mut self, id: Id, now: disk::Stamp, ctx: &Context) {
        if self.saving.is_some() {
            return;
        }
        if id == self.grid {
            return self.grid_changed_outside(now);
        }
        let Some(document) = self.documents.get_mut(&id).filter(|document| document.stamp.is_some() && document.stamp != now) else {
            return;
        };
        // While it was looked at, Kiln itself can have written it.
        if stamp(&document.file) != now {
            return;
        }
        let (name, kind, file) = (document.name(), document.kind, document.file.clone());
        if !self.modules.takes_work(kind.id) {
            // It is asked again until the user lets it go on.
            return;
        }
        let document = document_mut(&mut self.documents, id);
        if now.is_none() {
            document.stamp = None;
            // Nobody has the rest of it.
            let all = if document.is_open() { "Save to have it there again" } else { "What was in it is gone with it" };
            self.says(Level::Warning, format!("{name} is gone from its folder. {all}"), Some(file.display().to_string()));
            if !self.documents[&id].is_open() {
                // Its place on the big canvas stays: another branch of git, or its new name, can bring it back.
                self.boards.remove(&id);
                self.documents.remove(&id);
                self.start_over(id);
            }
            return;
        }
        if self.is_unsaved(id) {
            document_mut(&mut self.documents, id).stamp = now;
            self.says(Level::Warning, format!("Another program changed {name}. Saving replaces that with yours"), None);
            return;
        }
        let files = kind.files.expect("it has a file");
        let was_open = self.documents[&id].is_open();
        let read = disk::look(&files, &file, Some(id)).and_then(|look| {
            let loaded = if was_open { Some(disk::load(&files, &file, id)?.0) } else { None };
            Ok((look, loaded))
        });
        let (look, loaded) = match read {
            Ok(read) => read,
            Err(e) => {
                document_mut(&mut self.documents, id).stamp = now;
                let words = format!("Another program changed {name}, and it cannot be read now. Saving replaces that with yours");
                return self.says(Level::Error, words, Some(format!("{}\n{e}", file.display())));
            }
        };
        let light = look.light;
        let told = self.modules.tell(kind.id, |module| match loaded {
            Some(loaded) => module.open(id, loaded),
            None => module.seen(id, light),
        });
        if told.is_none() {
            return;
        }
        let document = document_mut(&mut self.documents, id);
        (document.stamp, document.job, document.backs_up) = (now, None, !look.wrongs.is_empty());
        if !was_open {
            document.state = State::Seen;
        }
        self.boards.insert(id, look.board);
        self.start_over(id);
        ctx.request_repaint();
        self.says(Level::Info, format!("{name} was changed by another program, and is up to date again"), None);
    }

    fn grid_changed_outside(&mut self, now: disk::Stamp) {
        let file = grid::file_of(&self.project);
        if self.grid_stamp == now || now.is_none() || stamp(&file) != now {
            return;
        }
        self.grid_stamp = now;
        if self.differs(Mark::Board(self.grid)) {
            return self.says(Level::Warning, "Another program changed the big canvas. Saving replaces that with yours", None);
        }
        match grid::read(&file, self.grid) {
            Ok(read) => {
                let old = self.boards.insert(self.grid, read.board);
                self.other = read.other;
                self.grid_backs_up = !read.wrongs.is_empty();
                // Documents that it does not know keep the place that they had.
                let (old, new) = (old.expect("it is always there"), self.boards.get_mut(&self.grid).expect("it was just put there"));
                for (id, standing) in old.documents {
                    if self.documents.contains_key(&id) && !new.documents.contains_key(&id) {
                        let group = standing.group.filter(|group| new.groups.contains_key(group));
                        new.documents.insert(id, Standing { group, ..standing });
                    }
                }
                self.start_over(self.grid);
                self.says(Level::Info, "The big canvas was changed by another program, and is up to date again", None);
            }
            Err(e) => self.says(Level::Error, "Another program changed the big canvas, and it cannot be read now", Some(e.to_string())),
        }
    }

    /// The documents that are here or have a file still: one that was deleted for good can come back, as another one.
    fn kept(&self) -> impl Iterator<Item = (&Id, &Document)> {
        self.documents.iter().filter(|(id, document)| self.boards.contains_key(id) || document.stamp.is_some())
    }

    /// The ids of documents with their files. Nothing else can have them as long as the files are there.
    pub(crate) fn there(&self) -> Vec<(Id, PathBuf)> {
        self.kept().map(|(id, document)| (*id, document.file.clone())).chain([(self.grid, self.project.folder.clone())]).collect()
    }

    /// The files of documents that are known.
    pub(crate) fn files(&self) -> BTreeSet<PathBuf> {
        self.kept().map(|(_, document)| document.file.clone()).collect()
    }
}

/// What the user calls the file of the big canvas.
const GRID_NAME: &str = "The big canvas";

fn was(n: usize) -> String {
    format!("{} {}", count(n, "file"), if n == 1 { "was" } else { "were" })
}

/// One that is surely there.
fn document_mut(documents: &mut BTreeMap<Id, Document>, id: Id) -> &mut Document {
    documents.get_mut(&id).expect("it was there a moment ago")
}

/// The id of the board of a project: that of the project itself.
pub(crate) fn grid_id(project: &Project) -> Id {
    project.about.id.parse().unwrap_or_else(|_| Id::random())
}
