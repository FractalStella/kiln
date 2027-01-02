//! The modules of the open project, and what stands between them and the big canvas. A module that breaks does not take the
//! others with it: its canvases show their last pictures until the user says that it may try again.
use crate::disk::{self, Read};
use crate::messages::Level;
use crate::module::{Kind, Module, Request, Requests};
use crate::previews::Previews;
use egui::{Context, Rect, TextureId, Ui, Vec2, pos2};
use kiln_controls::message::Card;
use kiln_look::colours::{BAR, NO_TINT, WARNING};
use kiln_look::{Icon, sizes::gap};
use kiln_nodes::board::{Board, Content, Contents, Lost, Node, Place};
use kiln_nodes::id::Id;
use kiln_system::background::Job;
use kiln_work::board::{Face, Settings, Sheet};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

/// How much of a document is there.
#[derive(Debug)]
pub enum State {
    /// Only what its board needs. Its canvases show pictures.
    Seen,
    /// All of it is in its module.
    Open,
    /// It cannot be read, and why. It is never written.
    Failed(String),
}

/// A document of the project.
pub struct Document {
    pub kind: &'static Kind,
    pub file: PathBuf,
    pub state: State,
    /// It is read on a thread, with what its file lacks.
    pub(crate) job: Option<Job<Result<Read>>>,
    /// The file as Kiln last read or wrote it. None for a new one, and for one that is gone from its folder.
    pub(crate) stamp: disk::Stamp,
    /// Parts of the file could not be read: it is kept before it is saved over.
    pub(crate) backs_up: bool,
}

impl Document {
    /// A document whose file was looked at.
    pub(crate) fn new(kind: &'static Kind, file: PathBuf, stamp: disk::Stamp) -> Document {
        Document { kind, file, state: State::Seen, job: None, stamp, backs_up: false }
    }
    /// The name of its file without its ending. What the user calls it now is the name of its board.
    pub fn name(&self) -> String {
        self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Open)
    }
}

/// A module that broke.
struct Broke {
    words: String,
    /// It was asked about its work, and not only to draw it: then it is asked nothing at all.
    is_deep: bool,
}

/// A module of the open project.
struct Running {
    kind: &'static Kind,
    module: Box<dyn Module>,
    broke: Option<Broke>,
}

/// The modules that were started for the open project.
#[derive(Default)]
pub struct Modules {
    all: Vec<Running>,
    /// The one that was asked last: when something breaks in the middle of the boards, it was that one.
    asked: Cell<Option<&'static str>>,
    /// One that broke at a question that cannot change it.
    fell: RefCell<Option<(&'static str, String)>>,
    /// Those that broke since the last frame, and what they said.
    pub(crate) news: Vec<(&'static Kind, String)>,
}

impl Modules {
    fn of(&self, kind: &str) -> Option<&Running> {
        self.all.iter().find(|running| running.kind.id == kind)
    }
    /// Starts a module when it does not run yet. False when it broke at once.
    pub(crate) fn start(&mut self, kind: &'static Kind, ctx: &Context) -> bool {
        if self.of(kind.id).is_some() {
            return true;
        }
        match catch_unwind(AssertUnwindSafe(|| (kind.make)(ctx))) {
            Ok(module) => self.all.push(Running { kind, module, broke: None }),
            Err(why) => self.news.push((kind, words_of(why))),
        }
        self.of(kind.id).is_some()
    }
    /// The kinds of those that run.
    pub(crate) fn kinds(&self) -> Vec<&'static Kind> {
        self.all.iter().map(|running| running.kind).collect()
    }
    /// Lets one that broke try again.
    fn mend(&mut self, kind: &str) {
        self.all.iter_mut().filter(|running| running.kind.id == kind).for_each(|running| running.broke = None);
    }
    /// A module broke: it is not drawn any more until the user says so.
    fn breaks(&mut self, kind: &'static str, words: String, is_deep: bool) {
        let Some(running) = self.all.iter_mut().find(|running| running.kind.id == kind) else { return };
        match &mut running.broke {
            Some(broke) => broke.is_deep |= is_deep,
            None => {
                self.news.push((running.kind, words.clone()));
                running.broke = Some(Broke { words, is_deep });
            }
        }
    }
    /// Whether it broke, however that was.
    pub(crate) fn is_stopped(&self, kind: &str) -> bool {
        self.of(kind).is_some_and(|running| running.broke.is_some())
    }
    /// Whether it still takes documents: also when it only broke while it was drawn.
    pub(crate) fn takes_work(&self, kind: &str) -> bool {
        self.of(kind).is_some_and(|running| running.broke.as_ref().is_none_or(|broke| !broke.is_deep))
    }
    /// One that takes no work now: what it holds cannot be changed back and forth.
    pub(crate) fn lost(&self) -> Option<&'static Kind> {
        self.all.iter().map(|running| running.kind).find(|kind| !self.takes_work(kind.id))
    }
    /// Calls a module, which may change it. None when it broke, or does now.
    fn ask<R>(&mut self, kind: &str, ask: impl FnOnce(&mut dyn Module) -> R) -> Option<R> {
        let running = self.all.iter_mut().find(|running| running.kind.id == kind && running.broke.is_none())?;
        let id = running.kind.id;
        self.asked.set(Some(id));
        let asked = catch_unwind(AssertUnwindSafe(|| ask(&mut *running.module)));
        asked.map_err(|why| self.breaks(id, words_of(why), false)).ok()
    }
    /// Gives a module something that it must not miss. None when it did not take it.
    pub fn tell<R>(&mut self, kind: &str, tell: impl FnOnce(&mut dyn Module) -> R) -> Option<R> {
        if !self.takes_work(kind) {
            return None;
        }
        let running = self.all.iter_mut().find(|running| running.kind.id == kind)?;
        let id = running.kind.id;
        self.asked.set(Some(id));
        let told = catch_unwind(AssertUnwindSafe(|| tell(&mut *running.module)));
        told.map_err(|why| self.breaks(id, words_of(why), true)).ok()
    }
    /// Notes what broke at a question.
    pub(crate) fn take_fell(&mut self) {
        if let Some((kind, words)) = self.fell.take() {
            self.breaks(kind, words, true);
        }
    }
    /// The one that was asked last broke.
    pub(crate) fn last_breaks(&mut self, words: String) {
        if let Some(kind) = self.asked.get() {
            self.breaks(kind, words, true);
        }
    }
    /// Asks one something that cannot change it. None when it broke, or does now.
    pub fn peek<R>(&self, kind: &str, ask: impl FnOnce(&dyn Module) -> R) -> Option<R> {
        let running = self.of(kind).filter(|running| running.broke.is_none())?;
        self.look(running, ask)
    }
    /// The same, also of one that broke while it was drawn: its work is most often whole.
    pub(crate) fn peek_anyway<R>(&self, kind: &str, ask: impl FnOnce(&dyn Module) -> R) -> Option<R> {
        let running = self.of(kind).filter(|_| self.takes_work(kind))?;
        self.look(running, ask)
    }
    /// Asks it, and notes when it breaks at that.
    fn look<'a, R>(&'a self, running: &'a Running, ask: impl FnOnce(&'a dyn Module) -> R) -> Option<R> {
        self.asked.set(Some(running.kind.id));
        let answer = catch_unwind(AssertUnwindSafe(|| ask(&*running.module)));
        answer.map_err(|why| *self.fell.borrow_mut() = Some((running.kind.id, words_of(why)))).ok()
    }
}

/// What a module said when it broke.
pub(crate) fn words_of(why: Box<dyn Any + Send>) -> String {
    let why = why.downcast::<String>().map(|why| *why).or_else(|why| why.downcast::<&str>().map(|why| why.to_string()));
    why.unwrap_or_else(|_| "It did not say why.".into())
}

/// All modules at once, for the boards: each canvas and node goes to the module of its document. It lives for one call.
pub(crate) struct Hands<'a> {
    pub modules: &'a mut Modules,
    pub documents: &'a mut BTreeMap<Id, Document>,
    pub previews: &'a mut Previews,
    pub kiln: Requests<'a>,
    /// The modules that have a document on the big canvas.
    pub filled: BTreeSet<&'static str>,
}

impl<'a> Hands<'a> {
    /// Calls a module. None when it broke, or does now.
    pub fn ask<R>(&mut self, kind: &str, ask: impl FnOnce(&mut dyn Module, &mut Requests<'a>) -> R) -> Option<R> {
        self.modules.ask(kind, |module| ask(module, &mut self.kiln))
    }

    fn kind_of(&self, document: Id) -> Option<&'static Kind> {
        self.documents.get(&document).map(|document| document.kind)
    }

    /// The module of a document, also when it broke while it was drawn: its work is most often whole.
    fn module(&self, document: Id) -> Option<&Running> {
        let kind = self.kind_of(document)?.id;
        self.modules.of(kind).filter(|_| self.modules.takes_work(kind))
    }
    /// Asks the module of a document something that cannot change it.
    fn peek<R>(&self, document: Id, ask: impl FnOnce(&dyn Module) -> R) -> Option<R> {
        self.modules.look(self.module(document)?, ask)
    }
    fn module_mut(&mut self, document: Id) -> Option<&mut Box<dyn Module>> {
        let kind = self.kind_of(document)?.id;
        self.modules.asked.set(Some(kind));
        let running = self.modules.all.iter_mut().find(|running| running.kind.id == kind)?;
        running.broke.as_ref().is_none_or(|broke| !broke.is_deep).then_some(&mut running.module)
    }

    /// Reads all of a document now, when nobody did: something is about to change in it.
    pub fn open_now(&mut self, id: Id) {
        let modules = &*self.modules;
        let is_wanted = |document: &&mut Document| matches!(document.state, State::Seen) && modules.takes_work(document.kind.id);
        let Some(document) = self.documents.get_mut(&id).filter(is_wanted) else { return };
        // What a thread reads meanwhile would come too late.
        document.job = None;
        let Some(project) = self.kiln.project else { return };
        let read = disk::load(project, document.kind, &document.file, id);
        self.opened(id, read);
    }

    /// Takes what was read of a document.
    pub fn opened(&mut self, id: Id, read: Result<Read>) {
        let Some(document) = self.documents.get_mut(&id) else { return };
        let (kind, name) = (document.kind.id, document.name());
        match read {
            Ok((loaded, missing)) => {
                // One that did not take it gets it again once it goes on.
                if self.modules.tell(kind, |module| module.open(id, loaded)).is_none() {
                    return;
                }
                document.state = State::Open;
                if !missing.is_empty() {
                    document.backs_up = true;
                    let words = format!("Parts of {name} could not be read. Kiln keeps the old file when you save it");
                    self.kiln.say_more(Level::Warning, words, missing.join("\n"));
                }
            }
            Err(e) => {
                let file = document.file.display().to_string();
                document.state = State::Failed(e.to_string());
                self.kiln.say_more(Level::Error, format!("{name} could not be opened. Its file stays as it is"), format!("{file}\n{e}"));
            }
        }
    }
}

impl Contents for Hands<'_> {
    fn get(&self, canvas: Place) -> Option<&dyn Content> {
        self.modules.look(self.module(canvas.document)?, |module| module.get(canvas))?
    }
    fn get_mut(&mut self, canvas: Place) -> Option<&mut dyn Content> {
        self.open_now(canvas.document);
        self.module_mut(canvas.document)?.get_mut(canvas)
    }
    fn remove(&mut self, canvas: Place) -> Option<Lost> {
        self.open_now(canvas.document);
        self.module_mut(canvas.document)?.remove(canvas)
    }
    fn give_back(&mut self, canvas: Place, lost: Lost) {
        if let Some(module) = self.module_mut(canvas.document) {
            module.give_back(canvas, lost);
        }
    }
}

impl Face for Hands<'_> {
    fn size(&self, canvas: Place) -> Vec2 {
        let size = self.module(canvas.document).and_then(|running| self.modules.look(running, |module| module.size(canvas)));
        // One whose module broke still has a place.
        size.unwrap_or(Vec2::splat(NO_SIZE)).max(Vec2::splat(1.0))
    }

    fn draw(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet) {
        let Some(document) = self.documents.get(&canvas.document) else { return };
        let kind = document.kind.id;
        if let State::Failed(why) = &document.state {
            let about = "Its file stays as it is. The page Messages says more.";
            let _ = Card::new(Icon::Warning, WARNING, "This could not be read", about).part().small_print(why).show(ui, sheet.at);
            return;
        }
        if document.is_open() && self.ask(kind, |module, kiln| module.draw(ui, canvas, sheet, kiln)).is_some() {
            return;
        }
        match self.previews.get(canvas) {
            Some(picture) => picture_at(ui, picture.id(), sheet.at),
            None => _ = ui.painter().rect_filled(sheet.at, 0.0, BAR),
        }
    }

    fn height(&self, place: Place, node: &Node) -> f32 {
        self.peek(place.document, |module| module.height(place, node)).unwrap_or_default()
    }
    fn show(&mut self, ui: &mut Ui, place: Place, node: &Node, boards: &BTreeMap<Id, Board>, at: Rect) {
        let Some(document) = self.documents.get(&place.document).filter(|document| document.is_open()) else { return };
        // What is asked of Kiln goes on in the requests of this frame.
        let mut kiln = Requests { boards: Some(boards), asks: std::mem::take(&mut self.kiln.asks), ..self.kiln.facts() };
        self.modules.ask(document.kind.id, |module| module.show(ui, place, node, at, &mut kiln));
        self.kiln.asks = kiln.asks;
    }
    fn form_height(&self, place: Place, node: &Node) -> f32 {
        self.peek(place.document, |module| module.form_height(place, node)).unwrap_or_default()
    }
    fn form(&mut self, ui: &mut Ui, place: Place, node: &Node, at: Rect) -> Settings {
        let Some(kind) = self.kind_of(place.document) else { return vec![] };
        self.ask(kind.id, |module, kiln| module.form(ui, place, node, at, kiln)).unwrap_or_default()
    }
    fn starts(&self, document: Id, kind: &str) -> Settings {
        self.peek(document, |module| module.starts(kind)).unwrap_or_default()
    }

    fn over_module(&mut self, ui: &mut Ui, module: &str, at: Rect) {
        let Some(running) = self.modules.of(module) else {
            let _ = Card::empty("This Kiln does not have this module", "What is in it stays as it is.").part().show(ui, at);
            return;
        };
        let kind = running.kind;
        if at.width() < CARD.x || at.height() < CARD.y {
            // Zoomed out, its words would be cut off.
            if running.broke.is_some() {
                Icon::Warning.draw(ui.painter(), at.center(), WARNING);
            }
            return;
        }
        if let Some(broke) = &running.broke {
            let card = Rect::from_min_max(at.min, pos2(at.right(), (at.top() + STOPPED).min(at.bottom())));
            ui.painter().rect_filled(card, 0.0, BAR);
            let title = format!("{} stopped", kind.name);
            let about = "Your work was copied, as far as it could be read. Everything else in Kiln goes on.";
            if Card::error(&title, about, &broke.words).part().show(ui, card).is_some() {
                self.modules.mend(kind.id);
                // It may have missed files.
                self.kiln.ask(Request::LookAgain);
            }
            return;
        }
        if self.filled.contains(kind.id) {
            return;
        }
        let title = format!("Nothing in {} yet", kind.name);
        let name = kind.files.map(|files| format!("New {}", files.name.to_lowercase()));
        let mut card = Card::empty(&title, kind.about).icon(kind.icon).part();
        if let Some(name) = &name {
            card = card.action_with_icon(Icon::Plus, name);
        }
        if card.show(ui, at.shrink(gap::M)).is_some() {
            self.kiln.ask(Request::New(kind.id));
        }
    }
}

/// How large a canvas is whose module broke.
const NO_SIZE: f32 = 256.0;
/// The least room for a card in the group of a module.
const CARD: Vec2 = Vec2::new(300.0, 200.0);
/// How high the note is that a module stopped.
const STOPPED: f32 = 220.0;

/// Draws a picture over a part of the screen.
fn picture_at(ui: &Ui, picture: TextureId, at: Rect) {
    ui.painter().image(picture, at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), NO_TINT);
}
