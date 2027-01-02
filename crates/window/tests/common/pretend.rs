//! Two pretended modules with real files, to try Kiln's window with: Draw, whose canvases can be scribbled in, and Shapes, which
//! only shows its own. The tests of other folders and the gallery use them too, so this file uses nothing of those.
use egui::{Color32, Context, Key, Modifiers, Pos2, Rect, Ui, UiBuilder, Vec2, pos2};
use kiln_commands::help::Topic;
use kiln_commands::search::Entry;
use kiln_commands::{Action, ActionList};
use kiln_controls::choice::{self, Choice};
use kiln_controls::{Button, Field, Tick};
use kiln_documents::document::{self, Document};
use kiln_documents::entries::Entries;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_look::{Icon, see_through};
use kiln_nodes::board::{Board, Canvas, Content, Contents, Lost, Node, Place as At};
use kiln_nodes::id::Id;
use kiln_nodes::kind::Kinds;
use kiln_nodes::save;
use kiln_nodes::wires::{Dot, From, To, Took, WHOLE};
use kiln_project::project::Project;
use kiln_window::{
    Files, Kind, Level, Loaded, Look, Module, Now, Opened, Part, Picture, Place, Program, Request, Requests, Screen, ScreenKind, UNDO,
};
use kiln_work::board::Sheet;
use project::{Drawn, Line, MENU, OF_PICTURES, PICTURE, Paper, SHAPE, SHOWN, SIZE};
use serde_json::{Map, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{Error, Result};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

/// The pretended project of the big canvas: the papers of both modules come from there.
#[path = "../../../work/tests/module/project.rs"]
pub mod project;

static DRAWS: ActionList = ActionList {
    id: "pretend_draw",
    title: "Draw",
    groups: &[
        (
            "Drawing",
            &[
                Action::new("add", "Add a line").key(Modifiers::NONE, Key::L).icon(Icon::Plus).tip("Draws one more line"),
                Action::new("remove", "Take the last line away").key(Modifiers::NONE, Key::K).icon(Icon::Delete),
                Action::new("remember", "Remember this canvas"),
                Action::new("join", "Put the remembered canvas under this one"),
                Action::new("break", "Break the module").tip("To see what Kiln does then"),
            ],
        ),
        ("View", &[Action::new("grid", "Pixel grid"), Action::gesture("pan", "Move the view", "Space+drag")]),
    ],
};
static SHAPES: ActionList = ActionList {
    id: "pretend_shapes",
    title: "Shapes",
    groups: &[("Shapes", &[Action::new("add", "Add a shape").icon(Icon::Plus), Action::new("remember", "Remember this canvas")])],
};

pub const DRAW_FILES: Files = Files {
    name: "Drawing",
    end: "kdraw",
    folder: "source/art",
    look,
    load,
    write: |papers, board| write(papers, board),
    picture,
    results: None,
    undo: UNDO,
};
pub const SHAPE_FILES: Files = Files {
    name: "Set of shapes",
    end: "kshapes",
    folder: "source/shapes",
    look,
    load,
    // Long enough to see that it is being saved, and to do something meanwhile.
    write: |papers, board| {
        std::thread::sleep(Duration::from_millis(300));
        write(papers, board)
    },
    picture,
    results: None,
    undo: UNDO,
};

pub static DRAW: Kind = Kind {
    id: "draw",
    name: "Draw",
    icon: Icon::Pen,
    colour: GROUP_1,
    about: "Draws pictures.",
    files: Some(DRAW_FILES),
    is_plain: false,
    has_example: true,
    parts: &[Part { id: "canvas", name: "New canvas", tip: "One more in this drawing" }],
    actions: &[&DRAWS],
    make: |_| Box::new(Papers::default()),
};
pub static SHAPE_KIND: Kind = Kind {
    id: "shapes",
    name: "Shapes",
    icon: Icon::Cube,
    colour: GROUP_5,
    about: "Keeps shapes for the pictures.",
    files: Some(SHAPE_FILES),
    is_plain: false,
    has_example: false,
    parts: &[],
    actions: &[&SHAPES],
    make: |_| Box::new(Papers { is_shapes: true, ..Papers::default() }),
};

/// A screen that keeps its text itself.
macro_rules! screen {
    ($name:ident, $id:literal, $title:literal, $icon:ident, $colour:expr, $about:literal) => {
        pub static $name: ScreenKind = ScreenKind {
            id: $id,
            name: $title,
            icon: Icon::$icon,
            colour: $colour,
            about: $about,
            actions: &[],
            make: |_| Box::new(Plain { title: $title, name: String::new() }),
        };
    };
}
screen!(TEAM, "team", "Team", Team, GROUP_6, "Who does what.");
screen!(SETTINGS, "settings", "Settings", Gear, GROUP_2, "How Kiln looks and works.");

/// The canvases of one document, or of all.
type All = BTreeMap<At, Paper>;

/// What a file holds besides its board: the wires into each canvas, and apart from them its lines.
const BOARD: &str = "board.json";
const WIRES: &str = "wires.json";

/// A file with this breaks its module.
const BREAKS: &str = "breaks.json";

/// The nodes that both modules have.
fn kinds() -> Arc<Kinds> {
    static KINDS: LazyLock<Arc<Kinds>> = LazyLock::new(|| Arc::new(Kinds::new(&[OF_PICTURES], MENU)));
    KINDS.clone()
}

fn look(id: Option<Id>, entries: &Entries) -> Result<Look> {
    assert!(entries.bytes(BREAKS).is_none(), "this file breaks the module that reads it");
    let board: Map<String, Value> = entries.json(BOARD)?.ok_or_else(|| Error::other("it has no board"))?;
    let own = board.get("id").and_then(Value::as_str).and_then(|id| id.parse().ok()).ok_or_else(|| Error::other("it has no id"))?;
    let id = id.unwrap_or(own);
    let read = save::read(id, kinds(), &board);
    let wires: Map<String, Value> = entries.json(WIRES)?.unwrap_or_default();
    let form = if board.contains_key("shapes") { SHAPE } else { PICTURE };
    let paper = |canvas: &Id| {
        let mut paper = Paper::new(form, Drawn::default());
        for wire in wires.get(&canvas.to_string()).and_then(Value::as_array).into_iter().flatten() {
            let layer = wire.get("layer").and_then(Value::as_str).and_then(|layer| layer.parse().ok());
            paper.layers.extend(layer.zip(save::read_from(&wire["from"], id).ok()));
        }
        paper
    };
    let all: All = read.board.canvases.keys().map(|canvas| (At::canvas(id, *canvas), paper(canvas))).collect();
    Ok(Look { board: read.board, light: Box::new(all), wrongs: read.wrongs, mended: read.mended, kept: vec![] })
}

fn load(id: Id, entries: Entries) -> Result<Opened> {
    let mut all = taken(look(Some(id), &entries)?.light);
    for (place, paper) in &mut all {
        let lines = entries.bytes(&format!("lines/{}", place.item.id())).ok_or_else(|| Error::other("a canvas has no lines"))?;
        let lines: Vec<(Vec<[f32; 2]>, [u8; 3])> = serde_json::from_slice(lines)?;
        let line = |(points, [r, g, b]): (Vec<[f32; 2]>, [u8; 3])| Line {
            points: points.into_iter().map(Pos2::from).collect(),
            ink: Color32::from_rgb(r, g, b),
        };
        paper.drawn = Drawn(lines.into_iter().map(line).collect());
    }
    Ok((Box::new(all), vec![]))
}

fn write(papers: &Loaded, board: &Board) -> Result<Entries> {
    let all: &All = papers.downcast_ref().ok_or_else(|| Error::other("these are no papers"))?;
    let mut entries = Entries::default();
    let mut file = Map::from_iter([("id".into(), board.id.to_string().into())]);
    file.extend(save::write(board));
    if all.values().any(|paper| paper.form == SHAPE) {
        file.insert("shapes".into(), true.into());
    }
    let mut wires = Map::new();
    for (place, paper) in all {
        let canvas = place.item.id().to_string();
        let lines = paper.drawn.0.iter().map(|line| {
            let [r, g, b, _] = line.ink.to_array();
            (line.points.iter().map(|point| [point.x, point.y]).collect::<Vec<_>>(), [r, g, b])
        });
        entries.add(&format!("lines/{canvas}"), serde_json::to_vec(&lines.collect::<Vec<_>>())?);
        let layer = |(id, from): &(Id, From)| serde_json::json!({ "layer": id.to_string(), "from": save::write_from(from, board.id) });
        wires.insert(canvas, paper.layers.iter().map(layer).collect());
    }
    entries.add_json(BOARD, &file)?;
    entries.add_json(WIRES, &wires)?;
    Ok(entries)
}

/// Draws the lines of a canvas as rows of dots.
fn picture(papers: &Loaded, board: &Board, canvas: Id, most: u32) -> Option<Picture> {
    let paper = papers.downcast_ref::<All>()?.get(&At::canvas(board.id, canvas))?;
    let zoom = (most as f32 / SIZE.max_elem()).min(1.0);
    let (w, h) = ((SIZE.x * zoom) as u32, (SIZE.y * zoom) as u32);
    let ground = if paper.form == SHAPE { PAPER_TEXT } else { PAPER };
    let mut rgba = ground.to_array().repeat((w * h) as usize);
    for line in &paper.drawn.0 {
        for pair in line.points.windows(2) {
            let steps = (pair[0].distance(pair[1]) * zoom).ceil().max(1.0) as usize;
            for n in 0..=steps {
                let at = (pair[0].lerp(pair[1], n as f32 / steps as f32).to_vec2() * zoom).to_pos2();
                for (x, y) in (0..3).flat_map(|x| (0..3).map(move |y| (at.x as i32 + x - 1, at.y as i32 + y - 1))) {
                    if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                        let at = ((y as u32 * w + x as u32) * 4) as usize;
                        rgba[at..at + 4].copy_from_slice(&line.ink.to_array());
                    }
                }
            }
        }
    }
    Some(Picture { size: [w, h], rgba })
}

/// The papers that Kiln gives back.
fn taken(loaded: Loaded) -> All {
    loaded.downcast().map(|all| *all).unwrap_or_default()
}

thread_local! {
    /// The canvas that the next one is joined to. Both modules have the same one.
    static REMEMBERED: Cell<Option<At>> = const { Cell::new(None) };
}

/// Either module: all papers of its documents.
#[derive(Default)]
pub struct Papers {
    all: All,
    is_shapes: bool,
    grid: bool,
    page: usize,
    /// The lines of a canvas before the one that is being drawn.
    before: Option<(At, Drawn)>,
}

impl Papers {
    fn replace(&mut self, document: Id, all: All) {
        self.all.retain(|place, _| place.document != document);
        self.all.extend(all);
    }
    /// Changes the lines of a canvas, as a step.
    fn change(&mut self, canvas: Option<At>, name: &str, kiln: &mut Requests, change: impl FnOnce(&mut Vec<Line>)) {
        let Some((canvas, paper)) = canvas.and_then(|canvas| Some((canvas, self.all.get_mut(&canvas)?))) else { return };
        let before = paper.drawn.clone();
        change(&mut paper.drawn.0);
        paper.changed();
        kiln.did(canvas, name, Box::new(before), 1000);
    }
    fn lines(&self, canvas: Option<At>) -> usize {
        canvas.and_then(|canvas| self.all.get(&canvas)).map_or(0, |paper| paper.drawn.0.len())
    }
}

/// The line that the action adds: each a little lower.
fn line(n: usize) -> Line {
    let y = 20.0 + (n * 15 % 160) as f32;
    Line { points: vec![pos2(20.0, y), pos2(SIZE.x - 20.0, y + 10.0)], ink: GROUPS[n % GROUPS.len()] }
}

/// A shape for a canvas of Shapes.
fn star(n: usize) -> Line {
    let corner =
        |i: i32| SIZE.to_pos2() * 0.5 + (70.0 - 15.0 * (n % 4) as f32) * Vec2::angled(i as f32 * 0.8 * std::f32::consts::PI - 1.57);
    Line { points: (0..=5).map(corner).collect(), ink: GROUPS[(n + 3) % GROUPS.len()] }
}

impl Contents for Papers {
    fn get(&self, canvas: At) -> Option<&dyn Content> {
        self.all.get(&canvas).map(|paper| paper as _)
    }
    fn get_mut(&mut self, canvas: At) -> Option<&mut dyn Content> {
        self.all.get_mut(&canvas).map(|paper| paper as _)
    }
    fn remove(&mut self, canvas: At) -> Option<Lost> {
        self.all.remove(&canvas).map(|paper| Lost { bytes: 1000, held: Box::new(paper) })
    }
    fn give_back(&mut self, canvas: At, lost: Lost) {
        if let Ok(paper) = lost.held.downcast() {
            self.all.insert(canvas, *paper);
        }
    }
}

impl Module for Papers {
    fn seen(&mut self, document: Id, light: Loaded) {
        self.replace(document, taken(light));
    }
    fn open(&mut self, document: Id, loaded: Loaded) {
        self.replace(document, taken(loaded));
    }
    fn copy(&self, document: Id) -> Loaded {
        Box::new(
            self.all.iter().filter(|(place, _)| place.document == document).map(|(place, paper)| (*place, paper.clone())).collect::<All>(),
        )
    }
    fn start(&mut self, document: Id, is_example: bool, _: Loaded) -> Option<Board> {
        let (form, drawn) = if self.is_shapes { (SHAPE, vec![star(0)]) } else { (PICTURE, vec![]) };
        let mut board = Board::new(document, kinds());
        let mut add = |name: &str, x: i32, paper: Paper| {
            let id = Id::random();
            board.canvases.insert(id, Canvas { name: name.into(), at: [x, 0], ..Canvas::default() });
            self.all.insert(At::canvas(document, id), paper);
            id
        };
        let first = add("First", 0, Paper::new(form, Drawn(drawn)));
        if is_example {
            // Lines, made less strong, under a second canvas.
            let node = Id::random();
            let from = From { place: At::node(document, node), dot: Dot::new("picture") };
            let mut second = Paper::new(form, Drawn(vec![line(7)]));
            second.layers.push((Id::random(), from));
            add("Second", 700, second);
            self.all.entry(At::canvas(document, first)).and_modify(|paper| paper.drawn = Drawn((0..5).map(line).collect()));
            let takes = Took::One(From { place: At::canvas(document, first), dot: Dot::new(WHOLE) });
            let takes = [("picture".into(), takes)].into();
            board.nodes.insert(node, Node { kind: "fade".into(), at: [400, 0], takes, ..Node::default() });
        }
        Some(board)
    }
    fn add(&mut self, document: Id, _: &'static str, _: Loaded) -> Option<(Id, Canvas)> {
        let id = Id::random();
        self.all.insert(At::canvas(document, id), Paper::new(PICTURE, Drawn::default()));
        Some((id, Canvas { name: "More".into(), ..Canvas::default() }))
    }

    fn size(&self, _: At) -> Vec2 {
        SIZE
    }
    fn draw(&mut self, ui: &mut Ui, canvas: At, sheet: &Sheet, kiln: &mut Requests) {
        let Some(paper) = self.all.get_mut(&canvas) else { return };
        if !self.is_shapes && sheet.tool.is_some() {
            if ui.input(|i| i.pointer.primary_pressed()) {
                self.before = Some((canvas, paper.drawn.clone()));
            }
            paper.scribble(ui, sheet);
            if !ui.input(|i| i.pointer.primary_down())
                && let Some((_, before)) = self.before.take_if(|(of, before)| *of == canvas && *before != paper.drawn)
            {
                kiln.did(canvas, "Draw a line", Box::new(before), 1000);
            }
        }
        paper.show(ui, sheet.at);
    }
    fn height(&self, _: At, _: &Node) -> f32 {
        SHOWN
    }
    fn show(&mut self, ui: &mut Ui, node: At, _: &Node, at: Rect, kiln: &mut Requests) {
        project::show_node(ui, node, at, kiln.follow);
    }
    fn panels(&mut self, ui: &mut Ui, canvas: Option<At>, kiln: &mut Requests) -> Rect {
        let (panel, work) = {
            let whole = ui.available_rect_before_wrap();
            whole.split_left_right_at_x(whole.left() + 180.0_f32.min(whole.width() / 2.0))
        };
        ui.painter().rect_filled(panel, 0.0, see_through::fill(ui.ctx(), DOCK));
        ui.scope_builder(UiBuilder::new().max_rect(panel.shrink(gap::M)), |ui| {
            ui.label(if self.is_shapes { "The panel of Shapes" } else { "The panel of Draw" });
            ui.label(format!("{} lines in this canvas", self.lines(canvas)));
            if Button::new("Say something").show(ui).clicked() {
                kiln.say(Level::Done, "Something was said");
            }
            if Button::new("Fail at something").show(ui).clicked() {
                kiln.say_more(Level::Error, "The export failed. Choose another folder and try again", "error 13: permission denied");
            }
            if Button::new("Show the team").show(ui).clicked() {
                kiln.ask(Request::Show("team"));
            }
            if Button::new("Break").removes().show(ui).clicked() {
                panic!("the pretended module was told to break");
            }
            Tick::new(&mut self.grid, "Pixel grid").show(ui);
        });
        work
    }

    fn run(&mut self, action: &'static Action, canvas: Option<At>, kiln: &mut Requests) {
        match action.id {
            "add" if self.is_shapes => self.change(canvas, "Add a shape", kiln, |lines| lines.push(star(lines.len()))),
            "add" => self.change(canvas, "Add a line", kiln, |lines| lines.push(line(lines.len()))),
            "remove" => self.change(canvas, "Take a line away", kiln, |lines| _ = lines.pop()),
            "remember" => REMEMBERED.set(canvas),
            "join" => {
                let (Some(from), Some(to)) = (REMEMBERED.get(), canvas) else { return };
                kiln.change("Join", move |whole| {
                    let (from, to) = (From { place: from, dot: Dot::new(WHOLE) }, To { place: to, dot: Dot::new("layer") });
                    whole.join(from, to).unwrap_or_default()
                });
            }
            "grid" => self.grid = !self.grid,
            _ => panic!("the pretended module was told to break"),
        }
    }
    fn now(&self, action: &str, canvas: Option<At>) -> Now {
        let off = |why: &str| Now { on: None, off: Some(why.into()) };
        match action {
            "grid" => Now { on: Some(self.grid), off: None },
            "add" | "remove" if canvas.is_none() => off("Go into a canvas first"),
            "remove" if self.lines(canvas) == 0 => off("There is no line"),
            _ => Now::default(),
        }
    }
    fn turn(&mut self, canvas: At, held: &mut Loaded, _redo: bool) {
        if let (Some(paper), Some(held)) = (self.all.get_mut(&canvas), held.downcast_mut::<Drawn>()) {
            std::mem::swap(&mut paper.drawn, held);
            paper.changed();
        }
    }

    fn middle(&mut self, ui: &mut Ui, _: &mut Requests) {
        if !self.is_shapes {
            choice::row(ui, &mut self.page, &[Choice::new(0, "Lines"), Choice::new(1, "Colours")]);
        }
    }
    fn end(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        if !self.is_shapes && Button::main("Export").show(ui).clicked() {
            kiln.say(Level::Done, "Exported");
        }
    }
}

/// A pretended screen: a text that it keeps.
struct Plain {
    title: &'static str,
    name: String,
}

impl Screen for Plain {
    fn show(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        egui::Frame::NONE.inner_margin(gap::L).show(ui, |ui| {
            ui.label(format!("This is the screen {}.", self.title));
            Field::line(&mut self.name, "Title").width(200.0).show(ui);
            if Button::new("Back to the canvas").show(ui).clicked() {
                kiln.ask(Request::Canvas);
            }
        });
    }
}

/// Writes a drawing with one canvas that has so many lines.
pub fn drawing(file: &Path, lines: usize) {
    save_drawing(file, lines, false);
}

/// Writes a drawing that breaks the module when it is read.
pub fn bad_drawing(file: &Path) {
    save_drawing(file, 1, true);
}

fn save_drawing(file: &Path, lines: usize, breaks: bool) {
    let (id, canvas) = (Id::random(), Id::random());
    let mut board = Board::new(id, kinds());
    board.canvases.insert(canvas, Canvas { name: "First".into(), ..Canvas::default() });
    let paper = Paper::new(PICTURE, Drawn((0..lines).map(line).collect()));
    let loaded: Loaded = Box::new(All::from([(At::canvas(id, canvas), paper)]));
    let mut entries = write(&loaded, &board).unwrap();
    if breaks {
        entries.add_json(BREAKS, &true).unwrap();
    }
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    document::save(file, &Document { kind: "draw".into(), kiln_version: VERSION, entries }).unwrap();
}

/// How many lines all canvases of a file have together.
pub fn lines(file: &Path) -> usize {
    let entries = document::open(file).unwrap().document.entries;
    taken(load(Id::random(), entries).unwrap().0).values().map(|paper| paper.drawn.0.len()).sum()
}

/// The wallpapers of the pretended modules.
#[derive(Default)]
pub struct Wallpapers {
    /// The modules and screens that have one. None is Home.
    pub of: Vec<Option<&'static str>>,
    /// The modules that closed.
    pub closed: Vec<&'static str>,
}

/// What only the program knows, pretended.
#[derive(Default)]
pub struct Pretended {
    pub wallpapers: Arc<Mutex<Wallpapers>>,
    /// Draws the real Home instead of a plain one.
    pub home: Option<DrawHome>,
    /// What that Home does in every frame, also when something else shows.
    pub go_on: Option<GoOn>,
    /// How that Home shows the settings of a project.
    pub set_up: Option<SetUp>,
    /// How that Home offers to make a project for a module.
    pub make_project: Option<MakeProject>,
    /// The modules that wanted a project.
    pub wanted: Arc<Mutex<Vec<&'static str>>>,
}

/// Draws a Home with these modules.
pub type DrawHome = Box<dyn FnMut(&mut Ui, &[&'static Kind], &mut Requests)>;
pub type GoOn = Box<dyn FnMut(&Context, &mut Requests)>;
pub type SetUp = Box<dyn FnMut(&Project)>;
pub type MakeProject = Box<dyn FnMut(&'static Kind)>;

/// Both modules.
pub static KINDS: &[&Kind] = &[&DRAW, &SHAPE_KIND];
/// The version of the pretended Kiln.
pub const VERSION: semver::Version = semver::Version::new(1, 0, 0);

impl Program for Pretended {
    fn version(&self) -> semver::Version {
        VERSION
    }
    fn kinds(&self) -> &[&'static Kind] {
        KINDS
    }
    fn screens(&self) -> &[&'static ScreenKind] {
        static SCREENS: &[&ScreenKind] = &[&TEAM, &SETTINGS];
        SCREENS
    }
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        if let Some(home) = &mut self.home {
            return home(ui, KINDS, kiln);
        }
        egui::Frame::NONE.inner_margin(gap::L).show(ui, |ui| {
            ui.label("This is Home. Open a module:");
            ui.horizontal_wrapped(|ui| {
                for kind in KINDS {
                    if Button::new(format!("Open {}", kind.name)).with_icon(kind.icon).show(ui).clicked() {
                        kiln.ask(Request::Show(kind.id));
                    }
                }
            });
        });
    }
    fn make_project(&mut self, kind: &'static str) {
        self.wanted.lock().unwrap().push(kind);
        if let (Some(make), Some(kind)) = (&mut self.make_project, KINDS.iter().find(|one| one.id == kind)) {
            make(kind);
        }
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
    fn behind(&mut self, _: &Context, of: Option<&'static str>) -> bool {
        self.wallpapers.lock().unwrap().of.contains(&of)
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
pub fn start(ctx: &Context, folder: &Path, pretended: Pretended) -> kiln_window::KilnWindow {
    kiln_window::KilnWindow::start(ctx, kiln_settings::folders::Folders::inside(folder), Box::new(pretended))
}
