//! The open project: its boards, its documents and modules, one undo for the big canvas and one for each canvas, and what of
//! it is not saved. Without a window.
use crate::copies::Unsaved;
use crate::disk::{self, Found, Scan, Source, ToWrite, Todo, Written, stamp};
use crate::hands::{Document, Hands, Modules, State, words_of};
use crate::messages::Level;
use crate::module::{Asks, Files, Kind, Loaded, Look, Request, Requests, Said, UNDO};
use crate::previews::{Previews, Wanted};
use egui::{Context, Pos2, Rect, Vec2, pos2, vec2};
use kiln_base::files::{is_same_place, written_at};
use kiln_base::text::{count, file_name, numbered_name};
use kiln_documents::document;
use kiln_look::colours::GROUPS;
use kiln_nodes::board::{Board, Group, Item, Place, Standing, Whole};
use kiln_nodes::fields::Wrong;
use kiln_nodes::follow::{self, Follow};
use kiln_nodes::grid::{self, Grid};
use kiln_nodes::id::Id;
use kiln_nodes::steps::Change;
use kiln_nodes::wires::Refused;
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
use std::time::{Duration, Instant};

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
pub(crate) struct CanvasStep {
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

/// The steps of a canvas, and what they are done to.
type CanvasSteps = Steps<CanvasStep>;
type To<'a, 'b> = (Hands<'a>, &'b mut Marks);

/// What is being written.
struct Saving {
    /// What it was when it was taken.
    marks: Marks,
    /// What the documents were called then.
    names: BTreeMap<Id, String>,
    job: Option<Job<Written>>,
    /// Kiln does not close before it is done.
    _stay: StayOpen,
}

/// The open project.
pub struct OpenProject {
    pub project: Project,
    /// The file that is open instead, when it is in no project. Then `project` is no project of the user, only a folder of
    /// Kiln for its notes and safety copies, and the big canvas is neither shown nor saved.
    pub alone: Option<PathBuf>,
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
    /// The documents that nobody opened and whose pictures were compared with the files that they show something of.
    compared: BTreeSet<Id>,
    /// Asked and said since the window looked.
    asks: Asks,
    /// When documents came from outside last, as long as their wires are not checked together.
    from_outside: Option<Instant>,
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

mod new;
mod outside;
mod saving;
pub use saving::WasSaved;

impl OpenProject {
    /// A project with what was read of it. Modules with documents that the big canvas does not know yet are added to it.
    pub(crate) fn new(
        (project, alone): (Project, Option<PathBuf>),
        grid: Id,
        scan: Scan,
        ctx: &Context,
        kinds: &[&'static Kind],
    ) -> OpenProject {
        let Grid { board, other, wrongs, mended } = scan.grid;
        let mut new = OpenProject {
            project,
            alone,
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
            compared: BTreeSet::new(),
            asks: Asks::default(),
            from_outside: None,
        };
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
        new.mend_wires();
        new
    }

    /// Does that once nothing came from outside for so long: in the middle of a pull, the old wires of one file and the new ones
    /// of another can look wrong together.
    pub(crate) fn mend_after(&mut self, calm: Duration) {
        if self.saving.is_none() && self.from_outside.is_some_and(|since| since.elapsed() >= calm) {
            self.mend_wires();
        }
    }

    /// Cuts the wires that cannot be there together, such as those that two people drew.
    pub(crate) fn mend_wires(&mut self) {
        self.from_outside = None;
        let told = self.change_freely(|whole| whole.mend());
        if !told.is_empty() {
            self.says(Level::Warning, "Some wires could not stay and were cut", Some(told.join("\n")));
            // Which documents lost one is not said, so all of them that are open now are written.
            let open: Vec<Id> = self.documents.iter().filter(|(_, document)| document.is_open()).map(|(id, _)| *id).collect();
            open.into_iter().for_each(|id| self.changed(Mark::Board(id)));
            self.changed(Mark::Board(self.grid));
        }
    }

    /// Takes documents in that were found. One that the big canvas does not know gets a free place in the group of its module.
    pub(crate) fn take_in(&mut self, found: Vec<Found>, ctx: &Context) {
        if !found.is_empty() {
            self.from_outside = Some(Instant::now());
        }
        let (mut failed, mut all_mended) = (vec![], vec![]);
        for Found { kind, file, stamp, look, is_copy } in found {
            let Look { mut board, light, wrongs, mended, kept } = match look {
                Ok(look) => look,
                Err(e) => {
                    failed.push((crate::files::name_of(&file), format!("{}\n{e}", file.display())));
                    continue;
                }
            };
            if !self.modules.start(kind, ctx) {
                continue;
            }
            let id = board.id;
            let is_known = self.boards.contains_key(&id);
            if let Some(renamed) = self.documents.get_mut(&id).filter(|document| is_known && !document.file.exists()) {
                let old = renamed.name();
                (renamed.file, renamed.stamp) = (file, stamp);
                let (name, board) = (renamed.name(), self.boards.get_mut(&id).expect("it is known"));
                // A name that the user gave it here meanwhile is newer.
                if board.name == old {
                    board.name = name;
                }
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
            board.name = document.name();
            self.tell_of(&board.name, &wrongs.iter().map(ToString::to_string).collect::<Vec<_>>(), &kept);
            if !mended.is_empty() {
                all_mended.push(format!("{}\n{}", board.name, list(&mended)));
                self.changed(Mark::Board(id));
            }
            self.documents.insert(id, document);
            self.boards.insert(id, board);
            if is_copy {
                // Until it is saved, the file has the id of the other one.
                self.changed(Mark::Board(id));
            }
            self.place(kind, id);
        }
        if !all_mended.is_empty() {
            let words = format!("{} mended. Save to keep that", was(all_mended.len()));
            self.says(Level::Info, words, Some(all_mended.join("\n\n")));
        }
        if !failed.is_empty() {
            let words = match &failed[..] {
                [(name, _)] => format!("{name} could not be read, so it is not on the big canvas. Its file stays as it is"),
                all => format!("{} files could not be read, so they are not on the big canvas. They stay as they are", all.len()),
            };
            let why: Vec<String> = failed.into_iter().map(|(_, why)| why).collect();
            self.says(Level::Error, words, Some(why.join("\n\n")));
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

    /// Tells what of a document could not be read, and what only a newer Kiln can use.
    fn tell_of(&mut self, name: &str, wrongs: &[String], kept: &[Wrong]) {
        if !wrongs.is_empty() {
            let words = format!("Parts of {name} could not be read. Kiln keeps the old file when you save it");
            self.says(Level::Warning, words, Some(wrongs.join("\n")));
        }
        if !kept.is_empty() {
            self.says(Level::Info, format!("{name} has parts that this Kiln cannot show. They stay in its file"), Some(list(kept)));
        }
    }

    /// Shows a message in the next frame.
    fn says(&mut self, level: Level, words: impl Into<String>, details: Option<String>) {
        self.asks.said.push(Said { level, words: words.into(), details });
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
        (hands.kiln.drawn, hands.kiln.boards) = (Some(&self.drawn), Some(&self.boards));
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
        self.keep_steps();
        let Asks { asked, mut said, changes, .. } = std::mem::take(&mut self.asks);
        for (name, change) in changes {
            self.change(&name, change);
        }
        said.append(&mut self.asks.said);
        (asked, said)
    }

    /// Whether a module just did a step in this canvas, that is not kept yet.
    pub(crate) fn has_done_in(&self, canvas: Place) -> bool {
        self.asks.did.iter().any(|did| did.canvas == canvas)
    }

    /// Keeps the steps that modules did in their canvases.
    fn keep_steps(&mut self) {
        for did in std::mem::take(&mut self.asks.did) {
            self.number += 1;
            let turned = Turned::new([Mark::Canvas(did.canvas)], self.number, &mut self.marks);
            let step = CanvasStep { canvas: did.canvas, held: did.held, bytes: did.bytes, turned };
            let files = self.kind_of(did.canvas.document).and_then(|kind| kind.files);
            let limit = Limit { bytes: files.map_or(UNDO, |files| files.undo), ..Limit::default() };
            self.drawn.entry(did.canvas).or_insert_with(|| Steps::new(limit)).add(&did.name, step);
            self.check_wires(did.canvas, |steps, to| _ = steps.back(to), |steps, to| _ = steps.forward(to));
        }
    }

    /// Why the wires of a canvas cannot be as they are now.
    fn wrong_wires(&mut self, canvas: Place) -> Option<Refused> {
        self.change_freely(|whole| whole.wrong_at(canvas))
    }

    /// A step in a canvas can bring a layer back that closes a loop, or take a dot away that something uses. Then `back` turns it
    /// back, and the user is told why. What was wrong before already stays, and `again` does the step again.
    fn check_wires(&mut self, canvas: Place, back: impl FnOnce(&mut CanvasSteps, &mut To), again: impl FnOnce(&mut CanvasSteps, &mut To)) {
        let Some(why) = self.wrong_wires(canvas) else { return };
        self.turn_steps(canvas, back);
        if self.wrong_wires(canvas).is_some() {
            self.turn_steps(canvas, again);
        } else {
            self.says(Level::Info, why.to_string(), None);
        }
    }

    /// Lets every module end what is going on, such as a stroke while the button is down. That is then work like any other.
    pub(crate) fn finish(&mut self) {
        for kind in self.modules.kinds() {
            self.ask(kind.id, |module, kiln| module.finish(kiln));
        }
        self.keep_steps();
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
        if redo {
            self.finish();
        } else if let Some(canvas) = canvas
            && let Some(kind) = self.kind_of(canvas.document)
            && self.modules.tell(kind.id, |module| module.cancel(canvas)) == Some(true)
        {
            return;
        }
        if let Some(canvas) = canvas {
            let done = self.drawn.get(&canvas).map_or(0, |steps| steps.past().done());
            return self.turn(canvas, if redo { done + 1 } else { done.saturating_sub(1) });
        }
        let mut refused = None;
        let mut hands = hands!(self);
        let worked = catch_unwind(AssertUnwindSafe(|| {
            if !redo && view.unkept().is_some() {
                return view.take_back(&mut self.boards, &mut hands);
            }
            let mut to = (Whole { boards: &mut self.boards, contents: &mut hands }, &mut self.marks);
            let mut go = |to: &mut _, redo: bool| _ = if redo { self.steps.forward(to) } else { self.steps.back(to) };
            // Steps of a canvas since then can have joined what would now go round in a circle. What was wrong before stays.
            let was_wrong = to.0.wrong().is_some();
            go(&mut to, redo);
            refused = to.0.wrong().filter(|_| !was_wrong);
            if refused.is_some() {
                go(&mut to, !redo);
            }
        }));
        let asks = hands.kiln.taken();
        self.asks.add(asks);
        if let Err(why) = worked {
            self.modules.last_breaks(words_of(why));
        } else if let Some(why) = refused {
            self.says(Level::Info, why.to_string(), None);
        }
    }

    /// Undoes steps of a canvas, or does them again, until so many are done: the user picked one in the history.
    pub(crate) fn go_to(&mut self, canvas: Place, done: usize) {
        if self.kind_of(canvas.document).is_some_and(|kind| !self.modules.is_stopped(kind.id)) {
            self.finish();
            self.turn(canvas, done);
        }
    }

    /// Goes through the steps of a canvas until so many are done.
    fn turn(&mut self, canvas: Place, done: usize) {
        let before = self.drawn.get(&canvas).map_or(0, |steps| steps.past().done());
        self.turn_steps(canvas, |steps, to| _ = steps.go_to(to, done));
        self.check_wires(canvas, |steps, to| _ = steps.go_to(to, before), |steps, to| _ = steps.go_to(to, done));
    }

    fn turn_steps(&mut self, canvas: Place, go: impl FnOnce(&mut CanvasSteps, &mut To)) {
        let mut hands = hands!(self);
        hands.open_now(canvas.document);
        let mut to = (hands, &mut self.marks);
        if let Some(steps) = self.drawn.get_mut(&canvas) {
            go(steps, &mut to);
        }
        let asks = to.0.kiln.taken();
        self.asks.add(asks);
        if self.kind_of(canvas.document).is_some_and(|kind| self.modules.is_stopped(kind.id)) {
            // It broke in the middle of a step, so nobody knows how the canvas is now.
            self.drawn.remove(&canvas);
            self.changed(Mark::Canvas(canvas));
        }
    }

    /// The document in this file.
    pub fn in_file(&self, file: &Path) -> Option<Id> {
        let there = self.documents.iter().filter(|(id, _)| self.boards.contains_key(id));
        there.into_iter().find(|(_, document)| is_same_place(&document.file, file)).map(|(id, _)| *id)
    }

    /// What the user calls a document now: its file gets that name when it is saved.
    pub fn name(&self, document: Id) -> String {
        let name = self.boards.get(&document).map(|board| board.name.clone()).filter(|name| !name.is_empty());
        name.or_else(|| self.documents.get(&document).map(Document::name)).unwrap_or_default()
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
        let (kind, project, file, wake) = (document.kind, self.project.clone(), document.file.clone(), ctx.clone());
        document.job = Some(background::start(move || wake.request_repaint(), move || disk::load(&project, kind, &file, id)));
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
        // Nobody works out what belongs to a document that is only seen: its pictures are from when it was saved.
        let is_open = |place: &&Place| self.documents.get(&place.document).is_some_and(Document::is_open);
        let (wanted, still): (Vec<Place>, Vec<Place>) = in_sight.iter().copied().partition(|place| is_open(&place));
        let wake = ctx.clone();
        let worked = catch_unwind(AssertUnwindSafe(|| {
            let mut follow = std::mem::take(&mut self.follow);
            let mut hands = hands!(self);
            let mut whole = Whole { boards: &mut self.boards, contents: &mut hands };
            let documents_of = |needed: BTreeMap<Place, _>| needed.into_keys().map(|place| place.document).collect::<BTreeSet<Id>>();
            let needed = documents_of(whole.needed(&wanted));
            let of_still = still.into_iter().map(|place| (place.document, documents_of(whole.needed(&[place])))).collect::<Vec<_>>();
            let states = follow.refresh(&mut whole, &wanted, move || wake.request_repaint());
            (follow, states, needed, of_still, hands.kiln.taken())
        }));
        let (mut soon, mut of_still) = (BTreeSet::new(), vec![]);
        match worked {
            Ok((follow, states, needed, others, asks)) => {
                (self.follow, self.states) = (follow, states);
                self.asks.add(asks);
                (soon, of_still) = (needed, others);
            }
            Err(why) => self.modules.last_breaks(words_of(why)),
        }
        for document in self.follow.take_set() {
            self.changed(Mark::Board(document));
        }
        soon.extend(of_still.into_iter().filter(|(own, sources)| self.is_behind(*own, sources)).map(|(own, _)| own));
        soon.into_iter().for_each(|id| self.open_soon(id, ctx));
        let OpenProject { previews, documents, boards, project, .. } = self;
        previews.go_on(ctx, project, |id| {
            let document = documents.get(&id)?;
            Some(Wanted { kind: document.kind, file: document.file.clone(), board: boards.get(&id)?.clone() })
        });
    }

    /// Whether the picture of a document that nobody opened can be older than what comes into it from these: one of them is worked
    /// on now, or was saved later.
    fn is_behind(&mut self, own: Id, sources: &BTreeSet<Id>) -> bool {
        let others = || sources.iter().filter(|id| **id != own).filter_map(|id| self.documents.get(id));
        if others().any(Document::is_open) {
            return true;
        }
        let (Some(document), Some(board)) = (self.documents.get(&own), self.boards.get(&own)) else { return false };
        let newest = others().filter_map(|other| other.stamp).map(|(at, _)| at).max();
        let Some(newest) = newest.filter(|_| self.compared.insert(own)) else { return false };
        let pictures = board.canvases.keys().filter_map(|canvas| disk::picture_of(&self.project, document.kind, *canvas).ok());
        pictures.filter_map(|picture| written_at(&picture)).any(|at| at < newest)
    }

    /// Lets the modules that are not on the screen go on with what they do.
    pub(crate) fn hide(&mut self, shown: &BTreeSet<&'static str>, ctx: &Context) {
        for kind in self.modules.kinds().into_iter().filter(|kind| !shown.contains(kind.id)) {
            self.ask(kind.id, |module, kiln| module.hidden(ctx, kiln));
        }
    }

    /// A document is another one than the steps know: they cannot be undone any more.
    fn start_over(&mut self, id: Id) {
        self.drawn.retain(|canvas, _| canvas.document != id);
        self.steps.start_over();
        self.previews.forget(id);
        self.compared.clear();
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

/// One line for each.
fn list(wrongs: &[Wrong]) -> String {
    wrongs.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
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
