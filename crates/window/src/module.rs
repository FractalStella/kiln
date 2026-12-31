//! What a module is to Kiln's window, and what it can ask for.
use crate::messages::Level;
use egui::{Color32, Context, Ui};
use kiln_commands::{Action, ActionList};
use kiln_documents::document::{self, Document};
use kiln_look::Icon;
use kiln_project::project::Project;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// A kind of module, said once. The program has the list of them; this folder knows none by name.
pub struct Kind {
    /// Never shown, and never another one: files on the disk name it.
    pub id: &'static str,
    pub name: &'static str,
    pub icon: Icon,
    pub colour: Color32,
    /// What it is for, in one line.
    pub about: &'static str,
    /// The files it works on. None for one that keeps its things itself: it is open once at most.
    pub files: Option<Files>,
    /// The user judges colours in it, so it has no wallpaper until they choose one for it.
    pub is_plain: bool,
    /// It can show a filled-in file, for who sees it for the first time ([`Module::example`]).
    pub has_example: bool,
    /// Everything it can do.
    pub actions: &'static [&'static ActionList],
    /// Makes an empty one.
    pub make: fn(&Context) -> Box<dyn Module>,
}

/// The files of a kind of module.
#[derive(Clone, Copy, Debug)]
pub struct Files {
    /// What one is: "Drawing".
    pub name: &'static str,
    /// How the names of its own files end: "kdraw".
    pub end: &'static str,
    /// Other files that it opens.
    pub also: &'static [&'static str],
    /// The kinds of folder that suit a new one, the best first.
    pub folders: &'static [&'static str],
}

impl Kind {
    /// Whether it opens files whose names end like this one.
    pub fn opens(&self, file: &Path) -> bool {
        let end = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        self.files.is_some_and(|files| files.end == end || files.also.contains(&end.as_str()))
    }
}

/// Makes a document of what a module had when it was asked. It runs on a thread, so what takes long (making PNGs) is in it.
pub type Work = Box<dyn FnOnce() -> Result<Document> + Send>;
/// Writes that to a file.
pub type Write = Box<dyn FnOnce(&Path) -> Result<()> + Send>;

/// How an action stands now, for menus and the search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// For what can be on or off.
    pub on: Option<bool>,
    /// Why it cannot run now.
    pub off: Option<String>,
}

/// An open module: one for each open file, or a single one for a kind without files.
pub trait Module {
    /// Draws it, in Kiln's window or in one of its own.
    fn show(&mut self, ui: &mut Ui, kiln: &mut Requests);

    /// Does an action of its lists, from a key, a menu or the search. Actions that are held or only the mouse does
    /// ([`Action::held`], [`Action::mouse`]) never come here.
    fn run(&mut self, _action: &'static Action, _kiln: &mut Requests) {}
    /// How the action with this id stands now.
    fn now(&self, _action: &str) -> Now {
        Now::default()
    }

    /// The name of the step that Undo undoes, or that Redo does again. None when there is none.
    fn next_step(&self, _redo: bool) -> Option<String> {
        None
    }
    /// Undoes a step, or does it again.
    fn step(&mut self, _redo: bool) {}

    /// Another number whenever its work is another one: that is how Kiln knows that something is not saved. The same number
    /// again, after an undo, says that the work is the same again.
    fn changes(&self) -> u64 {
        0
    }
    /// All of its work, for its file and for the safety copies.
    fn work(&self) -> Work {
        Box::new(|| Err(Error::new(ErrorKind::Unsupported, "this module has no work of its own to save")))
    }
    /// Shows this work instead of what it had. When that fails it keeps what it had.
    fn put(&mut self, _document: Document, _kiln: &mut Requests) -> Result<()> {
        Err(Error::new(ErrorKind::Unsupported, "this module opens no files"))
    }
    /// Fills an empty one with an example of what it can do.
    fn example(&mut self, _kiln: &mut Requests) {}
    /// Opens a file. Only a module whose files are not documents of Kiln needs its own.
    fn open(&mut self, file: &Path, kiln: &mut Requests) -> Result<()> {
        let opened = document::open(file)?;
        if !opened.missing.is_empty() {
            let what: Vec<_> = opened.missing.iter().map(|missing| missing.entry.as_str()).collect();
            kiln.say_more(Level::Warning, "Parts of the file are missing. Saving it now loses them for good", what.join("\n"));
        }
        self.put(opened.document, kiln)
    }
    /// Writes its file. Only a module whose files are not documents of Kiln needs its own.
    fn write(&self) -> Write {
        let work = self.work();
        Box::new(move |file| document::save(file, &work()?))
    }

    /// Its part of the middle of the top bar, such as its pages, in one row from the left. Only as wide as it has to be: when
    /// that is more than there is room for, it does not show.
    fn middle(&mut self, _ui: &mut Ui, _kiln: &mut Requests) {}
    /// Its main action at the right end of the top bar, most often Export. Laid out from the right.
    fn end(&mut self, _ui: &mut Ui, _kiln: &mut Requests) {}

    /// Takes files that were dropped on it. False leaves them to Kiln, which opens them.
    fn drop_files(&mut self, _files: &[PathBuf], _kiln: &mut Requests) -> bool {
        false
    }
    /// Whether it gets every key now, also Kiln's own: a running game, a terminal.
    fn keeps_keys(&self, _ctx: &Context) -> bool {
        false
    }
    /// Called instead of `show` in every frame in which it is not on the screen: to stop its sound, or go on with a job.
    fn hidden(&mut self, _ctx: &Context, _kiln: &mut Requests) {}
}

/// What a module, a page or a menu wants from Kiln. It happens after the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Home,
    /// Shows a kind of module, by its id, and opens it first when it is not open.
    Show(&'static str),
    /// Shows it and does one of its actions: the ids of the module, the list and the action.
    Run(&'static str, &'static str, &'static str),
    /// Begins a new file in a kind of module.
    New(&'static str),
    /// Opens the example of a kind of module.
    Example(&'static str),
    /// Opens a file in the module that does.
    Open(PathBuf),
    /// Asks which file to open.
    ChooseFile,
    /// Empties the list of files that were open: those of a kind of module, or all.
    ForgetRecent(Option<&'static str>),
    Save,
    SaveAs,
    /// Saves every file with work that is not saved.
    SaveAll,
    /// Saves a copy of a document as one file, with its pictures and sounds in it, to send to someone.
    SaveSingle,
    /// Gives the file another name.
    Rename,
    /// Closes the file, or the module when it has none.
    Close,
    /// Moves it into its own window, or back.
    OwnWindow,
    Fullscreen,
    Undo,
    Redo,
    Search,
    Help,
    Settings,
    Messages,
    /// Reads the user's settings and those of the project again, after something else than the window changed them.
    LookAgain,
    /// Changes to the project in this folder, or to none.
    Project(Option<PathBuf>),
    Quit,
    /// Closes Kiln and starts it again ([`crate::KilnWindow::restarts`]).
    Restart,
}

/// What a module knows of Kiln while it is drawn, and what it asks.
pub struct Requests<'a> {
    pub project: Option<&'a Project>,
    /// Its file, once it was saved.
    pub file: Option<&'a Path>,
    /// It is drawn in a window of its own.
    pub own_window: bool,
    /// For Home: the files that were open last, the newest first.
    pub recent: &'a [PathBuf],
    /// For the program: Kiln asks about work that is not saved, or saves it, before something closes.
    pub closing: bool,
    asked: Vec<Request>,
    said: Vec<Said>,
}

/// A message, and the raw text that belongs to it.
pub type Said = (Level, String, Option<String>);

impl<'a> Requests<'a> {
    /// For what draws a module or Home.
    pub fn new(project: Option<&'a Project>, file: Option<&'a Path>, own_window: bool) -> Self {
        Requests { project, file, own_window, recent: &[], closing: false, asked: Vec::new(), said: Vec::new() }
    }
    /// Asks for something.
    pub fn ask(&mut self, request: Request) {
        self.asked.push(request);
    }
    /// Shows a message at the bottom for some seconds. It stays on the page Messages.
    pub fn say(&mut self, level: Level, words: impl Into<String>) {
        self.said.push((level, words.into(), None));
    }
    /// The same with a raw text, such as what a program said. Only the page Messages shows that.
    pub fn say_more(&mut self, level: Level, words: impl Into<String>, details: impl Into<String>) {
        self.said.push((level, words.into(), Some(details.into())));
    }
    /// What was asked and said.
    pub fn taken(self) -> (Vec<Request>, Vec<Said>) {
        (self.asked, self.said)
    }
}
