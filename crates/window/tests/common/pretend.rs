//! Pretended modules, to try Kiln's window with: one that works on files, one that opens the same files too, and three
//! that keep their things themselves. The tests of `crates/window` use them too, so this file uses nothing of the gallery.
use egui::{Context, Key, Modifiers, Ui};
use kiln_commands::help::Topic;
use kiln_commands::search::Entry;
use kiln_commands::{Action, ActionList};
use kiln_controls::choice::{self, Choice};
use kiln_controls::{Button, Field, Tick};
use kiln_documents::document::Document;
use kiln_documents::entries::Entries;
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_project::project::Project;
use kiln_window::{Files, Kind, Level, Module, Now, Place, Program, Request, Requests, Work};
use std::io::{Error, Result};
use std::sync::{Arc, Mutex};

static DRAW: ActionList = ActionList {
    id: "pretend_draw",
    title: "Draw",
    groups: &[
        (
            "Drawing",
            &[
                Action::new("add", "Add a stroke").key(Modifiers::NONE, Key::A).icon(Icon::Plus).tip("Draws one more line"),
                Action::new("remove", "Delete the last stroke").key(Modifiers::NONE, Key::Delete).icon(Icon::Delete),
                Action::new("break", "Break the module").tip("To see what Kiln does then"),
            ],
        ),
        ("View", &[Action::new("grid", "Pixel grid"), Action::gesture("pan", "Move the view", "Space+drag")]),
    ],
};
static NOTHING: ActionList = ActionList { id: "pretend_nothing", title: "Nothing", groups: &[] };

const DRAW_FILES: Files = Files { name: "Drawing", end: "kdraw", also: &["png"], folders: &["source_art"] };
const PHOTO_FILES: Files = Files { name: "Photo", end: "kphoto", also: &["png"], folders: &["source_art"] };

macro_rules! kind {
    ($name:ident, $id:literal, $title:literal, $icon:ident, $colour:expr, $about:literal, $files:expr, $list:expr) => {
        pub static $name: Kind = Kind {
            id: $id,
            name: $title,
            icon: Icon::$icon,
            colour: $colour,
            about: $about,
            files: $files,
            is_plain: false,
            has_example: matches!($id.as_bytes(), b"draw"),
            actions: &[&$list],
            make: |_| Box::new(Sheet { title: $title, ..Sheet::default() }),
        };
    };
}
kind!(DRAWING, "draw", "Draw", Pen, GROUP_1, "Draws pictures.", Some(DRAW_FILES), DRAW);
kind!(PHOTO, "photo", "Photo", Image, GROUP_5, "Changes photos.", Some(PHOTO_FILES), NOTHING);
kind!(BOARD, "board", "Board", Board, GROUP_3, "Notes on a wall.", None, NOTHING);
kind!(TEAM, "team", "Team", Team, GROUP_6, "Who does what.", None, NOTHING);
kind!(SETTINGS, "settings", "Settings", Gear, GROUP_2, "How Kiln looks and works.", None, NOTHING);

/// The one module behind all of them: strokes that can be added and undone, and a text.
#[derive(Default)]
pub struct Sheet {
    title: &'static str,
    strokes: Vec<String>,
    /// Those that were undone, the last one at the end.
    undone: Vec<String>,
    grid: bool,
    page: usize,
    name: String,
}

impl Sheet {
    fn add(&mut self) {
        self.strokes.push(format!("stroke {}", self.strokes.len() + 1));
        self.undone.clear();
    }
}

impl Module for Sheet {
    fn show(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        egui::Frame::NONE.inner_margin(gap::L).show(ui, |ui| {
            let place = kiln.file.map_or("in no file yet".into(), |file| file.display().to_string());
            ui.label(format!("{} has {} strokes, {place}.", self.title, self.strokes.len()));
            ui.horizontal_wrapped(|ui| {
                if Button::new("Add one").with_icon(Icon::Plus).show(ui).clicked() {
                    self.add();
                }
                if Button::new("Say something").show(ui).clicked() {
                    kiln.say(Level::Done, "Something was said");
                }
                if Button::new("Fail at something").show(ui).clicked() {
                    kiln.say_more(Level::Error, "The export failed. Choose another folder and try again", "error 13: permission denied");
                }
                if Button::new("Show the board").show(ui).clicked() {
                    kiln.ask(Request::Show("board"));
                }
                if Button::new("Break").removes().show(ui).clicked() {
                    panic!("the pretended module was told to break");
                }
            });
            Tick::new(&mut self.grid, "Pixel grid").show(ui);
            Field::line(&mut self.name, "Title").width(200.0).show(ui);
        });
    }
    fn run(&mut self, action: &'static Action, _: &mut Requests) {
        match action.id {
            "add" => self.add(),
            "remove" => self.step(false),
            "grid" => self.grid = !self.grid,
            _ => panic!("the pretended module was told to break"),
        }
    }
    fn now(&self, action: &str) -> Now {
        match action {
            "grid" => Now { on: Some(self.grid), off: None },
            "remove" if self.strokes.is_empty() => Now { on: None, off: Some("There is no stroke".into()) },
            _ => Now::default(),
        }
    }
    fn next_step(&self, redo: bool) -> Option<String> {
        if redo { self.undone.last() } else { self.strokes.last() }.cloned()
    }
    fn step(&mut self, redo: bool) {
        let (from, to) = if redo { (&mut self.undone, &mut self.strokes) } else { (&mut self.strokes, &mut self.undone) };
        to.extend(from.pop());
    }
    fn changes(&self) -> u64 {
        self.strokes.len() as u64
    }
    fn work(&self) -> Work {
        let (strokes, is_slow) = (self.strokes.clone(), self.title == "Photo");
        Box::new(move || {
            // Long enough to see that it is being saved, and to do something meanwhile.
            std::thread::sleep(std::time::Duration::from_millis(if is_slow { 400 } else { 0 }));
            let mut entries = Entries::default();
            entries.add_json("strokes.json", &strokes)?;
            Ok(Document { kind: "draw".into(), kiln_version: "1.0.0".parse().map_err(Error::other)?, entries })
        })
    }
    fn put(&mut self, document: Document, _: &mut Requests) -> Result<()> {
        self.strokes = document.entries.json("strokes.json")?.ok_or_else(|| Error::other("it has no strokes"))?;
        self.undone.clear();
        Ok(())
    }
    fn example(&mut self, _: &mut Requests) {
        (0..5).for_each(|_| self.add());
    }
    fn middle(&mut self, ui: &mut Ui, _: &mut Requests) {
        if self.title == "Draw" {
            choice::row(ui, &mut self.page, &[Choice::new(0, "Lines"), Choice::new(1, "Colours")]);
        }
    }
    fn end(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        if self.title == "Draw" && Button::main("Export").show(ui).clicked() {
            kiln.say(Level::Done, "Exported");
        }
    }
}

/// The wallpapers of the pretended modules.
#[derive(Default)]
pub struct Wallpapers {
    /// The modules that have one. None is Home.
    pub of: Vec<Option<&'static str>>,
    /// The modules whose last file closed.
    pub closed: Vec<&'static str>,
}

/// What only the program knows, pretended.
#[derive(Default)]
pub struct Pretended {
    pub wallpapers: Arc<Mutex<Wallpapers>>,
    /// Draws the real Home instead of a plain one.
    pub home: Option<DrawHome>,
    /// What that Home does in every frame, also when a module shows.
    pub go_on: Option<GoOn>,
    /// How that Home shows the settings of a project.
    pub set_up: Option<SetUp>,
}

/// Draws a Home with these modules.
pub type DrawHome = Box<dyn FnMut(&mut Ui, &[&'static Kind], &mut Requests)>;
pub type GoOn = Box<dyn FnMut(&Context, &mut Requests)>;
pub type SetUp = Box<dyn FnMut(&Project)>;

impl Program for Pretended {
    fn kinds(&self) -> &[&'static Kind] {
        static KINDS: &[&Kind] = &[&DRAWING, &PHOTO, &BOARD, &TEAM, &SETTINGS];
        KINDS
    }
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let kinds = self.kinds().to_vec();
        if let Some(home) = &mut self.home {
            return home(ui, &kinds, kiln);
        }
        egui::Frame::NONE.inner_margin(gap::L).show(ui, |ui| {
            ui.label("This is Home. Open a module:");
            ui.horizontal_wrapped(|ui| {
                for kind in self.kinds() {
                    if Button::new(format!("Open {}", kind.name)).with_icon(kind.icon).show(ui).clicked() {
                        kiln.ask(Request::Show(kind.id));
                    }
                }
            });
        });
    }
    fn go_on(&mut self, ctx: &Context, kiln: &mut Requests) {
        if let Some(go_on) = &mut self.go_on {
            go_on(ctx, kiln);
        }
    }
    fn set_up(&mut self, project: &Project) {
        if let Some(set_up) = &mut self.set_up {
            set_up(project);
        }
    }
    fn places(&self) -> Vec<Place> {
        vec![Place { kind: "team", icon: Icon::Team, ink: GROUP_6, count: 3, tip: "3 cards wait for you".into() }]
    }
    fn settings(&self) -> Option<&'static str> {
        Some("settings")
    }
    fn behind(&mut self, _: &Context, kind: Option<&'static Kind>) -> bool {
        self.wallpapers.lock().unwrap().of.contains(&kind.map(|kind| kind.id))
    }
    fn closed(&mut self, kind: &'static Kind) {
        self.wallpapers.lock().unwrap().closed.push(kind.id);
    }
    fn topics(&self, kind: Option<&'static str>) -> Vec<Topic> {
        if kind.is_some() { vec![] } else { Topic::read("# Projects\nA project is a folder.") }
    }
    fn found(&self) -> Vec<(Entry, Request)> {
        vec![(Entry { name: "Moss".into(), kind: "Project".into(), ..Entry::default() }, Request::Home)]
    }
}

/// Starts Kiln's window with the pretended modules and what it keeps in `folder`.
pub fn start(ctx: &Context, folder: &std::path::Path, pretended: Pretended) -> kiln_window::KilnWindow {
    kiln_window::KilnWindow::start(ctx, kiln_settings::folders::Folders::inside(folder), Box::new(pretended))
}
