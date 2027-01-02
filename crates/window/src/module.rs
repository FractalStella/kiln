//! What a module and a screen are to Kiln's window, and what they can ask for.
use crate::messages::Level;
use crate::open::CanvasStep;
use egui::{Color32, Context, Rect, Ui, Vec2};
use kiln_commands::{Action, ActionList, Fixed};
use kiln_documents::entries::Entries;
use kiln_look::Icon;
use kiln_nodes::board::{Board, Canvas, Contents, Node, Place, Whole};
use kiln_nodes::fields::Wrong;
use kiln_nodes::follow::Follow;
use kiln_nodes::id::Id;
use kiln_nodes::steps::Change;
use kiln_project::project::Project;
use kiln_undo::{Limit, Steps};
use kiln_work::board::{Settings, Sheet, Thing};
use kiln_work::history::{History, UndoKeys};
use std::any::Any;
use std::collections::BTreeMap;
use std::io::Result;
use std::path::{Path, PathBuf};

/// A kind of module, said once. The program has the list of them; this folder knows none by name.
pub struct Kind {
    /// Never shown, and never another one: files on the disk name it.
    pub id: &'static str,
    pub name: &'static str,
    pub icon: Icon,
    /// One of the colours for groups: its group on the big canvas has it too.
    pub colour: Color32,
    /// What it is for, in one line.
    pub about: &'static str,
    /// The files it works on. None for one that has no documents yet.
    pub files: Option<Files>,
    /// The user judges colours in it, so it has no wallpaper until they choose one for it.
    pub is_plain: bool,
    /// It can fill a new document with an example ([`Module::start`]).
    pub has_example: bool,
    /// What else than nodes the user can add to a document ([`Module::add`]). The add menu and the search offer it while they are in one.
    pub parts: &'static [Part],
    /// Everything it can do.
    pub actions: &'static [&'static ActionList],
    /// Makes the one that has all documents of its kind in a project.
    pub make: fn(&Context) -> Box<dyn Module>,
}

/// Something that the user adds to a document and that is no node: another canvas.
#[derive(Debug)]
pub struct Part {
    pub id: &'static str,
    /// "New canvas".
    pub name: &'static str,
    /// What it is for, in one line.
    pub tip: &'static str,
}

/// The files of a kind of module. The functions run on threads, so they get all that they need.
#[derive(Clone, Copy, Debug)]
pub struct Files {
    /// What one is: "Drawing".
    pub name: &'static str,
    /// How the names of its files end: "kdraw".
    pub end: &'static str,
    /// Where a new one goes in the project: "source/art".
    pub folder: &'static str,
    /// Reads what stands on the board of a document, from its texts only. With an id, it is read as another document: two
    /// files have the same one after a copy.
    pub look: fn(Option<Id>, &Entries) -> Result<Look>,
    /// Reads all of the document with this id. What could not be used of its large data is told: `look` did not see that.
    pub load: fn(Id, Entries) -> Result<Opened>,
    /// Makes the entries of its file. They must read back as the same.
    pub write: fn(&Loaded, &Board) -> Result<Entries>,
    /// Draws one of its canvases, at most so many pixels wide and high. None when there is nothing to draw.
    pub picture: fn(&Loaded, &Board, Id, u32) -> Option<Picture>,
    /// How it keeps what its canvases were given by others, which is in no document. None for one that keeps nothing.
    pub results: Option<Results>,
    /// How many bytes of memory the undo of one canvas may take. [`UNDO`] is enough for what is small.
    pub undo: usize,
}

/// What comes through wires into the canvases of a document. It is kept in a folder of the cache, so that it shows at once when the
/// project opens. When that is gone, it is worked out again. These run on threads.
#[derive(Clone, Copy, Debug)]
pub struct Results {
    /// Writes what is new in the folder of this document, and takes out what nothing uses any more.
    pub keep: fn(&Loaded, &Path) -> Result<()>,
    /// Puts what is there into a document that was just read.
    pub recall: fn(&mut Loaded, &Path),
    /// Makes what comes from other documents a part of this one, for a copy that is sent to someone without those.
    /// Gives how much of it is not there now.
    pub take_in: fn(&mut Loaded, &Board) -> usize,
}

/// How much the undo of a canvas may take in most modules.
pub const UNDO: usize = 64 << 20;

/// A document without its large data: enough for its board, its wires, and the size of its canvases.
pub struct Look {
    /// Its id is the one of the document.
    pub board: Board,
    /// What the module wants to know of it ([`Module::seen`]).
    pub light: Loaded,
    /// What could not be used. The user is told, and the old file is kept before it is saved over.
    pub wrongs: Vec<Wrong>,
    /// What two right changes made wrong together, and was mended without losing anything. The user is told.
    pub mended: Vec<Wrong>,
    /// What only a newer Kiln can use. It is saved again as it is, and the user is told.
    pub kept: Vec<Wrong>,
}

/// All of a document, and what of its large data could not be used.
pub type Opened = (Loaded, Vec<Wrong>);

/// A document of a module, or a part of one. Only the module knows what is in it.
pub type Loaded = Box<dyn Any + Send>;

/// A small picture of a canvas.
pub struct Picture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Kind {
    /// Whether a file is one of its documents.
    pub fn opens(&self, file: &Path) -> bool {
        let end = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        self.files.is_some_and(|files| files.end == end)
    }
}

/// What the user wants to be new in a module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum New {
    Document,
    /// A document that shows what the module can do.
    Example,
    /// One of [`Kind::parts`], by its id, in this document.
    Part(&'static str, Id),
}

/// What came of asking the user first.
pub enum Answer {
    /// They did not say yet.
    Waits,
    /// They want nothing new after all.
    No,
    /// The name that they gave it, empty for one that Kiln makes up, and what else the module needs to know.
    Yes { name: String, form: Loaded },
}

/// How an action stands now, for menus and the search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// For what can be on or off.
    pub on: Option<bool>,
    /// Why it cannot run now.
    pub off: Option<String>,
}

/// An open module. One has all documents of its kind in the project: it draws their canvases on the big canvas, and its tools
/// and panels beside it while the user is in its group.
///
/// What a canvas holds is in the module ([`Contents`]), what stands on the boards is in Kiln. A document is first only seen,
/// and is opened when the user goes into it or something needs it. Until then a picture of it shows.
pub trait Module: Contents {
    /// A document is there, without its large data. Called again when its file changed.
    fn seen(&mut self, _document: Id, _light: Loaded) {}
    /// All of a document, in the place of what was seen.
    fn open(&mut self, _document: Id, _loaded: Loaded) {}
    /// All of an open document, to save it on a thread. It is asked between two frames, so it must not take long.
    fn copy(&self, _document: Id) -> Loaded {
        Box::new(())
    }
    /// Something new is wanted. True when the user has to say something first, such as its size: then [`asks`](Self::asks)
    /// is called in every frame until they did.
    fn wants(&mut self, _new: New) -> bool {
        false
    }
    /// Asks the user, in a dialog.
    fn asks(&mut self, _ctx: &Context, _new: New, _kiln: &mut Requests) -> Answer {
        Answer::No
    }
    /// Begins a new document, or an example, and gives its board. `form` is what came of asking, or `()` when nobody asked.
    fn start(&mut self, _document: Id, _is_example: bool, _form: Loaded) -> Option<Board> {
        None
    }
    /// Makes one of [`Kind::parts`] in an open document, and keeps what it holds. Gives its canvas, which Kiln puts on the
    /// board in a free place.
    fn add(&mut self, _document: Id, _part: &'static str, _form: Loaded) -> Option<(Id, Canvas)> {
        None
    }

    /// How large a canvas is.
    fn size(&self, canvas: Place) -> Vec2;
    /// Draws a canvas of an open document and lets its tool work on it.
    fn draw(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet, kiln: &mut Requests);
    /// How high the picture is that a node shows above its settings. 0 for none.
    fn height(&self, _place: Place, _node: &Node) -> f32 {
        0.0
    }
    /// Draws that picture.
    fn show(&mut self, _ui: &mut Ui, _place: Place, _node: &Node, _at: Rect, _kiln: &mut Requests) {}
    /// How high the form is for the settings of a node that Kiln has no control for, such as a curve. 0 for none.
    fn form_height(&self, _place: Place, _node: &Node) -> f32 {
        0.0
    }
    /// Draws that form. Gives the settings that the user changed, by their keys. Kiln checks and keeps them.
    fn form(&mut self, _ui: &mut Ui, _place: Place, _node: &Node, _at: Rect, _kiln: &mut Requests) -> Settings {
        vec![]
    }
    /// What a new node of this kind is set to, where that is not what it is at the start: to the colour in use, for example.
    fn starts(&self, _kind: &str) -> Settings {
        vec![]
    }
    /// Draws its panels and bars round the big canvas, and gives the room that is left for that. `canvas` is the one that the
    /// user is in.
    fn panels(&mut self, ui: &mut Ui, _canvas: Option<Place>, _kiln: &mut Requests) -> Rect {
        ui.available_rect_before_wrap()
    }

    /// Does an action of its lists, from a key, a menu or the search. Actions that are held or only the mouse does
    /// ([`Action::held`], [`Action::mouse`]) never come here.
    fn run(&mut self, _action: &'static Action, _canvas: Option<Place>, _kiln: &mut Requests) {}
    /// How the action with this id stands now.
    fn now(&self, _action: &str, _canvas: Option<Place>) -> Now {
        Now::default()
    }
    /// Undoes a step in a canvas that it gave with [`Requests::did`], or does it again. `held` is what it gave, and then holds
    /// what the other direction needs.
    fn turn(&mut self, _canvas: Place, _held: &mut Loaded, _redo: bool) {}

    /// Takes back what is going on in a canvas and is no step yet, such as a stroke while the button is down: Undo was asked.
    /// False when nothing is, and then the last step is undone.
    fn cancel(&mut self, _canvas: Place) -> bool {
        false
    }
    /// Ends what is going on, in any canvas and window, and gives it as a step: a window or the project closes, or Redo was
    /// asked.
    fn finish(&mut self, _kiln: &mut Requests) {}

    /// Its part of the middle of the top bar, such as its pages, in one row from the left. Only as wide as it has to be: when
    /// that is more than there is room for, it does not show.
    fn middle(&mut self, _ui: &mut Ui, _kiln: &mut Requests) {}
    /// Its main action at the right end of the top bar, most often Export. Laid out from the right.
    fn end(&mut self, _ui: &mut Ui, _kiln: &mut Requests) {}

    /// Takes files that were dropped on its canvas. False leaves them to Kiln, which opens them.
    fn drop_files(&mut self, _files: &[PathBuf], _canvas: Option<Place>, _kiln: &mut Requests) -> bool {
        false
    }
    /// Whether it gets every key now, also Kiln's own: a running game, a terminal.
    fn keeps_keys(&self, _ctx: &Context) -> bool {
        false
    }
    /// Called in every frame in which nothing of it is on the screen: to stop its sound, or go on with a job.
    fn hidden(&mut self, _ctx: &Context, _kiln: &mut Requests) {}
}

/// A screen of Kiln that is no module: it has nothing to do with a project, such as the settings. Said once.
pub struct ScreenKind {
    /// Never shown, and never the one of a module.
    pub id: &'static str,
    pub name: &'static str,
    pub icon: Icon,
    pub colour: Color32,
    /// What it is for, in one line.
    pub about: &'static str,
    /// Everything it can do.
    pub actions: &'static [&'static ActionList],
    pub make: fn(&Context) -> Box<dyn Screen>,
}

/// An open screen. It fills Kiln's window under the top bar.
pub trait Screen {
    fn show(&mut self, ui: &mut Ui, kiln: &mut Requests);
    /// Does an action of its lists.
    fn run(&mut self, _action: &'static Action, _kiln: &mut Requests) {}
    /// How the action with this id stands now.
    fn now(&self, _action: &str) -> Now {
        Now::default()
    }
    /// Called instead of `show` in every frame in which it is not on the screen, once it was there.
    fn hidden(&mut self, _ctx: &Context, _kiln: &mut Requests) {}
}

/// What a module, a screen or a menu wants from Kiln. It happens after the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Home,
    /// Shows the big canvas of the project.
    Canvas,
    /// Shows a screen, or the group of a module on the big canvas, by its id. A module that is not there yet is added.
    Show(&'static str),
    /// Goes to something on the big canvas.
    Go(Thing),
    /// Says that something is changed where it comes from, which is here, and how to get there.
    EditedOn(Place),
    /// Shows it and does one of its actions: the ids of the module or the screen, the list and the action.
    Run(&'static str, &'static str, &'static str),
    /// Begins a new document of a kind of module.
    New(&'static str),
    /// Opens the example of a kind of module.
    Example(&'static str),
    /// Adds one of [`Kind::parts`], by its id, to the document that the user is in.
    Part(&'static str),
    /// Goes to the document in this file, and opens its project first.
    Open(PathBuf),
    /// Asks which file to open.
    ChooseFile,
    /// Empties the list of files that were open: those of a kind of module, or all.
    ForgetRecent(Option<&'static str>),
    /// Opens the menu of what can be added to the big canvas.
    Add,
    /// Saves everything in the project.
    Save,
    /// Saves a copy of the document that the user is in as one file, with its pictures and sounds in it, to send to someone.
    SaveSingle,
    /// Opens one more window on the big canvas.
    NewView,
    /// Closes the window, or the screen that shows in Kiln's own.
    Close,
    Fullscreen,
    Undo,
    Redo,
    /// Undoes steps of a canvas, or does them again, until so many are done.
    GoTo(Place, usize),
    Search,
    Help,
    Settings,
    Messages,
    /// Reads the user's settings and the project again, after something else than the window changed them.
    LookAgain,
    /// Changes to the project in this folder, or to none.
    Project(Option<PathBuf>),
    Quit,
    /// Closes Kiln and starts it again ([`crate::KilnWindow::restarts`]).
    Restart,
}

/// A step that was done in a canvas.
pub(crate) struct Did {
    pub canvas: Place,
    pub name: String,
    pub held: Loaded,
    pub bytes: usize,
}

/// Changes the boards, and says how.
pub(crate) type Changes = Box<dyn FnOnce(&mut Whole) -> Change>;

/// What a module knows of Kiln while it is drawn, and what it asks.
#[derive(Default)]
pub struct Requests<'a> {
    /// The open project. A module that works on a file without one gets a folder of Kiln's own here: for notes
    /// ([`Project::state`]), never to save or export into.
    pub project: Option<&'a Project>,
    /// What comes through the wires of the big canvas now.
    pub follow: Option<&'a Follow>,
    /// For Home: the files that were open last, the newest first.
    pub recent: &'a [PathBuf],
    /// For the program: Kiln asks about work that is not saved, or saves it, before something closes.
    pub closing: bool,
    /// What stands on the boards. On the big canvas itself, only while a node shows something.
    pub(crate) boards: Option<&'a BTreeMap<Id, Board>>,
    /// The steps that were done in each canvas.
    pub(crate) drawn: Option<&'a BTreeMap<Place, Steps<CanvasStep>>>,
    pub(crate) asks: Asks,
}

/// All that was asked.
#[derive(Default)]
pub struct Asks {
    pub asked: Vec<Request>,
    pub said: Vec<Said>,
    pub(crate) did: Vec<Did>,
    pub(crate) changes: Vec<(String, Changes)>,
}

impl Asks {
    /// Puts what was asked later behind this.
    pub(crate) fn add(&mut self, later: Asks) {
        self.asked.extend(later.asked);
        self.said.extend(later.said);
        self.did.extend(later.did);
        self.changes.extend(later.changes);
    }
}

/// A message.
pub struct Said {
    pub level: Level,
    pub words: String,
    /// The raw text that belongs to it.
    pub details: Option<String>,
}

impl<'a> Requests<'a> {
    /// For what draws a screen or Home.
    pub fn new(project: Option<&'a Project>) -> Self {
        Requests { project, ..Requests::default() }
    }
    /// For what draws on the big canvas.
    pub(crate) fn with(project: &'a Project, follow: &'a Follow) -> Self {
        Requests { follow: Some(follow), ..Requests::new(Some(project)) }
    }
    /// What stands on the boards, for [`Module::panels`] and [`Module::show`].
    pub fn boards(&self) -> Option<&'a BTreeMap<Id, Board>> {
        self.boards
    }
    /// What the user calls something on a board, where those are there. None when it is not there, as the file of its document is gone.
    pub fn name(&self, place: Place) -> Option<String> {
        self.boards?.get(&place.document).filter(|board| board.has(place.item)).map(|board| board.name(place.item))
    }
    /// The same facts, without what was asked.
    pub(crate) fn facts(&self) -> Requests<'a> {
        Requests { asks: Asks::default(), ..*self }
    }
    /// Asks for something.
    pub fn ask(&mut self, request: Request) {
        self.asks.asked.push(request);
    }
    /// Shows a message at the bottom for some seconds. It stays on the page Messages.
    pub fn say(&mut self, level: Level, words: impl Into<String>) {
        self.asks.said.push(Said { level, words: words.into(), details: None });
    }
    /// The same with a raw text, such as what a program said. Only the page Messages shows that.
    pub fn say_more(&mut self, level: Level, words: impl Into<String>, details: impl Into<String>) {
        self.asks.said.push(Said { level, words: words.into(), details: Some(details.into()) });
    }
    /// A step that was finished in a canvas, for undo: what [`Module::turn`] needs for it, and about how many bytes that is.
    pub fn did(&mut self, canvas: Place, name: impl Into<String>, held: Loaded, bytes: usize) {
        self.asks.did.push(Did { canvas, name: name.into(), held, bytes });
    }
    /// Shows the steps of a canvas in a panel, for [`Module::panels`]. A click on one goes there. `icon` is that of a step, by its
    /// name.
    pub fn history(&mut self, ui: &mut Ui, canvas: Place, icon: &dyn Fn(&str) -> Icon) {
        let nothing = Steps::new(Limit::default());
        let past = self.drawn.and_then(|drawn| drawn.get(&canvas)).unwrap_or(&nothing).past();
        let (undo, redo) = (Fixed::Undo.keys(), Fixed::Redo.keys());
        let keys = UndoKeys { undo: &undo, redo: &redo };
        let kept = "The steps of this canvas, until the project closes";
        if let Some(done) = (History { start: "Opened", icon, keys, unkept: None, kept }).show(ui, past) {
            self.ask(Request::GoTo(canvas, done));
        }
    }
    /// Changes what stands on the boards, as one step with this name. What a new canvas holds is in the module before.
    pub fn change(&mut self, name: impl Into<String>, change: impl FnOnce(&mut Whole) -> Change + 'static) {
        self.asks.changes.push((name.into(), Box::new(change)));
    }
    /// What was asked and said.
    pub fn taken(self) -> Asks {
        self.asks
    }
}
