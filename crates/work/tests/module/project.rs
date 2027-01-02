//! A pretended project for the big canvas: Pictures, with canvases to scribble in, and Shapes, which are only shown. The tests
//! and the gallery use it.
#![allow(dead_code, reason = "each uses a part of it")]

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_look::colours::{GROUPS, PAPER, PAPER_TEXT, SEPARATOR};
use kiln_nodes::board::{Adds, Board, Canvas, Comment, Content, Contents, Free, Given, Group, Lost, New, Node, Place, Whole, Work};
use kiln_nodes::fields::{Choice, Field, Holds, Start};
use kiln_nodes::follow::{Follow, Passed, State};
use kiln_nodes::form::{Form, Thing, is};
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Gives, Kind, Kinds, MenuGroup, Offer, Takes, amount, choice, colour, setting, tick};
use kiln_nodes::steps::Change;
use kiln_nodes::wires::{Dot, From, To, WHOLE};
use kiln_undo::{Document, Limit, Steps, Undo};
use kiln_work::board::{BoardView, Face, Offered, Sheet, Templating};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub const PICTURE: Form = Form { key: "picture", name: "picture", colour: 6, sets: None };
pub const SHAPE: Form = Form { key: "shape", name: "shape", colour: 4, sets: None };
/// The size of every canvas.
pub const SIZE: Vec2 = vec2(320.0, 200.0);
/// How wide a line in a picture is, and how high the picture on a node.
const LINE: f32 = 6.0;
pub const SHOWN: f32 = 100.0;

/// A line in a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<Pos2>,
    pub ink: Color32,
}

/// What goes through the wires: lines, the same for both modules.
#[derive(Debug, PartialEq)]
pub struct Lines(pub Vec<Line>);

impl Thing for Lines {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Lines>(other) == Some(self)
    }
}

/// The lines of a canvas that were drawn in it, as undo keeps them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn(pub Vec<Line>);

impl Document for Drawn {
    fn bytes_beside(&self, other: &Self) -> usize {
        let more = self.0.iter().skip(other.0.len());
        size_of::<Self>() + more.map(|line| size_of_val(&line.points[..])).sum::<usize>()
    }
}

const ONE_PICTURE: &[Takes] = &[Takes { key: "picture", name: "Picture", forms: &[PICTURE], many: false, needed: true }];
const GIVES_PICTURE: &[Gives] = &[Gives { key: "picture", name: "Picture", form: PICTURE }];
const WAYS: &[Choice] = &[Choice { key: "sideways", name: "Sideways" }, Choice { key: "upright", name: "Upright" }];

fn lines(things: impl Iterator<Item = impl std::ops::Deref<Target = Lines>>) -> Vec<Line> {
    things.flat_map(|lines| lines.0.clone()).collect()
}

/// Gives the lines that came in, each changed.
fn each(asked: &kiln_nodes::kind::Asked, change: impl Fn(&mut Line)) -> Vec<Option<Arc<dyn Thing>>> {
    let mut all = lines(asked.inputs.iter().filter_map(|(_, thing)| is::<Lines>(&**thing)));
    all.iter_mut().for_each(change);
    vec![Some(Arc::new(Lines(all)))]
}

/// A setting that the base has no control for.
const AXIS: Field = Field { key: "axis", holds: Holds::Row(2, &Holds::Whole(0, 400)), start: Start::Zeros(2) };

const OF_PICTURES: &[Kind] = &[
    Kind {
        key: "fade",
        name: "Fade",
        icon: "Eye",
        tip: "Makes a picture less strong",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[amount("strength", "Strength", [0.0, 100.0], 50.0, "%")],
        run: |asked| Ok(each(asked, |line| line.ink = line.ink.gamma_multiply(asked.number("strength") as f32 / 100.0))),
    },
    Kind {
        key: "recolour",
        name: "Recolour",
        icon: "Eyedropper",
        tip: "Gives all lines one colour",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[colour("ink", "Ink", [214, 60, 52]), tick("on", "On", true)],
        run: |asked| {
            let [r, g, b] = asked.colour("ink");
            let is_on = asked.is_ticked("on");
            Ok(each(asked, |line| line.ink = if is_on { Color32::from_rgb(r, g, b) } else { line.ink }))
        },
    },
    Kind {
        key: "flip",
        name: "Flip",
        icon: "Mirror",
        tip: "Turns a picture over",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[choice("way", "Way", WAYS, "sideways"), setting(AXIS, "Axis")],
        run: |asked| {
            let sideways = asked.choice("way") == "sideways";
            let turn = |p: Pos2| if sideways { pos2(SIZE.x - p.x, p.y) } else { pos2(p.x, SIZE.y - p.y) };
            Ok(each(asked, |line| line.points.iter_mut().for_each(|p| *p = turn(*p))))
        },
    },
    Kind {
        key: "stack",
        name: "Stack",
        icon: "Layers",
        tip: "Puts pictures on each other",
        wants: "Join pictures",
        family: "",
        takes: &[Takes { key: "pictures", name: "Pictures", forms: &[PICTURE], many: true, needed: true }],
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[],
        run: |asked| Ok(each(asked, |_| ())),
    },
];

/// A row of the add menu.
const fn offer(kind: &'static str, what: &'static str, also: &'static str) -> Offer {
    Offer { kind, set: None, what, also }
}

const MENU: &[MenuGroup] = &[
    MenuGroup { name: "Filters", colour: 6, offers: &[offer("fade", "Less strong", "opacity"), offer("recolour", "One colour", "tint")] },
    MenuGroup { name: "Pictures", colour: 3, offers: &[offer("flip", "Turned over", "mirror"), offer("stack", "On each other", "merge")] },
];

/// The nodes of Pictures.
pub fn kinds() -> Kinds {
    Kinds::new(&[OF_PICTURES], MENU)
}

/// A canvas of either module: what was drawn in it, and a layer under that for each wire.
#[derive(Clone, Debug)]
pub struct Paper {
    pub drawn: Drawn,
    pub form: Form,
    pub layers: Vec<(Id, From)>,
    /// The layers that are only to look at.
    pub guides: BTreeSet<Id>,
    /// What the wires brought, with its version.
    pub got: BTreeMap<Id, (u64, Vec<Line>)>,
    version: u64,
}

impl Paper {
    pub fn new(form: Form, drawn: Drawn) -> Paper {
        let mut new = Paper { drawn, form, layers: vec![], guides: BTreeSet::new(), got: BTreeMap::new(), version: 0 };
        new.changed();
        new
    }
    /// What it shows is another thing now. No two papers have the same version, also when one takes the place of the other.
    pub fn changed(&mut self) {
        static LAST: AtomicU64 = AtomicU64::new(0);
        self.version = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    }
    /// Lets the tool draw lines in it.
    pub fn scribble(&mut self, ui: &Ui, sheet: &Sheet) {
        let Some(at) = sheet.tool.as_ref().and_then(|tool| tool.interact_pointer_pos()) else { return };
        let at = sheet.view.to_picture(at).clamp(Pos2::ZERO, SIZE.to_pos2());
        if ui.input(|i| i.pointer.primary_pressed()) {
            let ink = GROUPS[self.drawn.0.len() % GROUPS.len()];
            self.drawn.0.push(Line { points: vec![at, at + Vec2::splat(0.1)], ink });
            self.changed();
        } else if ui.input(|i| i.pointer.primary_down())
            && let Some(line) = self.drawn.0.last_mut().filter(|line| line.points.last() != Some(&at))
        {
            line.points.push(at);
            self.changed();
        }
    }
    /// Draws it with what came in through its wires.
    pub fn show(&self, ui: &Ui, at: Rect) {
        let ground = if self.form == PICTURE { PAPER } else { PAPER_TEXT };
        ui.painter().rect_filled(at, 0.0, ground);
        for (_, below) in self.layers.iter().filter_map(|(id, _)| self.got.get(id)) {
            paint(ui.painter(), below, at);
        }
        paint(ui.painter(), &self.drawn.0, at);
    }
}

/// Draws what a node gives, above its settings.
pub fn show_node(ui: &Ui, node: Place, at: Rect, follow: Option<&Follow>) {
    let at = Rect::from_center_size(at.center(), SIZE * (at.size() / SIZE).min_elem());
    ui.painter().rect(at, 0.0, PAPER, Stroke::new(1.0, SEPARATOR), StrokeKind::Inside);
    let from = From { place: node, dot: Dot::new("picture") };
    if let Some(lines) = follow.and_then(|follow| follow.passed(&from)).and_then(|passed| is::<Lines>(&*passed.thing)) {
        paint(ui.painter(), &lines.0, at);
    }
}

impl Content for Paper {
    fn gives(&self) -> Vec<Given> {
        vec![Given { dot: Dot::new(WHOLE), name: "All of it".into(), form: self.form }]
    }
    fn takes(&self) -> Vec<Free> {
        let is_picture = self.form == PICTURE;
        is_picture.then(|| Free { dot: Dot::new("layer"), name: "New layer".into() }).into_iter().collect()
    }
    fn receives(&self) -> Vec<(Dot, From)> {
        self.layers.iter().map(|(id, from)| (Dot::of("layer", *id), from.clone())).collect()
    }
    fn refuses(&self, _: &Dot, form: &Form) -> Option<String> {
        if self.form != PICTURE {
            return Some("A shape takes nothing".into());
        }
        (*form != PICTURE && *form != SHAPE).then(|| format!("A picture takes no {}", form.name))
    }
    fn is_guide(&self, into: &Dot) -> bool {
        into.of.is_some_and(|id| self.guides.contains(&id))
    }
    fn takes_guide(&self, _: &Dot, form: &Form) -> bool {
        self.form == PICTURE && *form == PICTURE
    }
    fn take(&mut self, _: &Dot, new: &New) -> Dot {
        let id = Id::random();
        self.layers.push((id, new.from.clone()));
        self.guides.extend(new.is_guide.then_some(id));
        self.changed();
        Dot::of("layer", id)
    }
    fn follow(&mut self, into: &Dot, from: &From) {
        self.layers.iter_mut().filter(|(id, _)| Some(*id) == into.of).for_each(|(_, own)| *own = from.clone());
        self.changed();
    }
    fn lose(&mut self, into: &Dot) -> Option<Lost> {
        let at = self.layers.iter().position(|(id, _)| Some(*id) == into.of)?;
        self.changed();
        Some(Lost { held: Box::new((at, self.layers.remove(at))), bytes: 100 })
    }
    fn give_back(&mut self, lost: Lost) {
        if let Ok(held) = lost.held.downcast::<(usize, (Id, From))>() {
            self.layers.insert(held.0.min(self.layers.len()), held.1);
            self.changed();
        }
    }
    fn has(&self, into: &Dot) -> Option<u64> {
        self.got.get(&into.of?).map(|(version, _)| *version)
    }
    fn receive(&mut self, into: &Dot, passed: Option<&Passed>) {
        let Some(id) = into.of else { return };
        let lines = passed.and_then(|passed| is::<Lines>(&*passed.thing)).map(|lines| lines.0.clone());
        self.got.insert(id, (passed.map_or(0, |passed| passed.version), lines.unwrap_or_default()));
        self.changed();
    }
    fn adds(&self) -> Vec<Adds> {
        let why_off = (!self.layers.is_empty()).then_some("It has one already");
        let flipped = Adds { kind: "flip", into: Dot::new("layer"), name: "Put a flipped picture in it", tip: "", why_off };
        (self.form == PICTURE).then_some(flipped).into_iter().collect()
    }
    fn shows(&self, dots: &[Dot]) -> Work {
        let own = self.layers.iter().filter(|(id, _)| !self.guides.contains(id));
        let mut all: Vec<Line> = own.filter_map(|(id, _)| self.got.get(id)).flat_map(|(_, lines)| lines.clone()).collect();
        all.extend(self.drawn.0.iter().cloned());
        let many = dots.len();
        Box::new(move || {
            let all: Arc<dyn Thing> = Arc::new(Lines(all));
            Ok(vec![Some(all); many])
        })
    }
    fn version(&self) -> u64 {
        self.version
    }
}

/// What draws for both modules. It lives for one frame.
pub struct Hands<'a> {
    papers: &'a mut BTreeMap<Place, Paper>,
    follow: Option<&'a Follow>,
    /// The canvases that were drawn, for the tests.
    pub asked: Vec<Place>,
}

impl Contents for Hands<'_> {
    fn get(&self, canvas: Place) -> Option<&dyn Content> {
        self.papers.get(&canvas).map(|paper| paper as _)
    }
    fn get_mut(&mut self, canvas: Place) -> Option<&mut dyn Content> {
        self.papers.get_mut(&canvas).map(|paper| paper as _)
    }
    fn remove(&mut self, canvas: Place) -> Option<Lost> {
        self.papers.remove(&canvas).map(|paper| Lost { bytes: 1000, held: Box::new(paper) })
    }
    fn give_back(&mut self, canvas: Place, lost: Lost) {
        if let Ok(paper) = lost.held.downcast() {
            self.papers.insert(canvas, *paper);
        }
    }
}

/// Draws lines in a part of the screen.
fn paint(p: &Painter, lines: &[Line], at: Rect) {
    let zoom = at.width() / SIZE.x;
    for line in lines {
        let points: Vec<Pos2> = line.points.iter().map(|point| at.min + point.to_vec2() * zoom).collect();
        p.add(Shape::line(points, Stroke::new(LINE * zoom, line.ink)));
    }
}

impl Face for Hands<'_> {
    fn size(&self, _: Place) -> Vec2 {
        SIZE
    }
    fn draw(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet) {
        self.asked.push(canvas);
        let Some(paper) = self.papers.get_mut(&canvas) else { return };
        if paper.form == PICTURE {
            paper.scribble(ui, sheet);
        }
        paper.show(ui, sheet.at);
    }
    fn height(&self, _: Place, _: &Node) -> f32 {
        SHOWN
    }
    fn show(&mut self, ui: &mut Ui, node: Place, _: &Node, _: &BTreeMap<Id, Board>, at: Rect) {
        show_node(ui, node, at, self.follow);
    }
}

/// The project, with all that Kiln keeps for it.
pub struct Project {
    pub boards: BTreeMap<Id, Board>,
    pub papers: BTreeMap<Place, Paper>,
    pub pictures: Id,
    pub shapes: Id,
    pub view: BoardView,
    /// The steps on the board, and those in each canvas.
    pub steps: Steps<Change>,
    pub drawings: BTreeMap<Place, Undo<Drawn>>,
    pub follow: Follow,
    pub states: BTreeMap<Place, State>,
    /// The canvases that were drawn in the last frame.
    pub asked: Vec<Place>,
    /// What was picked in the add menu of the program's own, and the module that was pressed last.
    pub offered: Vec<Offered>,
    /// The files of the templates that the user wanted to delete.
    pub deleted: Vec<PathBuf>,
    pub module: Option<String>,
}

impl Project {
    /// Both modules, with nothing in them.
    pub fn empty() -> Project {
        Project::with(kinds())
    }
    /// The same, with these nodes for the pictures.
    pub fn with(pictured: Kinds) -> Project {
        let (pictures, shapes) = (Id::random(), Id::random());
        let kinds = [(pictures, pictured), (shapes, Kinds::new(&[], &[]))];
        Project {
            boards: kinds.into_iter().map(|(id, kinds)| (id, Board::new(id, Arc::new(kinds)))).collect(),
            papers: BTreeMap::new(),
            pictures,
            shapes,
            view: BoardView::new(),
            steps: Steps::new(Limit::default()),
            drawings: BTreeMap::new(),
            follow: Follow::new(),
            states: BTreeMap::new(),
            asked: vec![],
            offered: vec![],
            deleted: vec![],
            module: None,
        }
    }

    /// A few canvases and nodes of every type, to try.
    pub fn start() -> Project {
        let mut new = Project::empty();
        let hill = |y: f32| (0..=32).map(|x| pos2(x as f32 * 10.0, y - 30.0 * (x as f32 * 0.25).sin())).collect::<Vec<_>>();
        let forest = new.picture("Forest", [0, 0], vec![hill(120.0), hill(150.0)]);
        let lake = new.picture("Lake", [0, 280], vec![hill(80.0)]);
        let poster = new.picture("Poster", [1040, 60], vec![]);
        let star = (0..=5).map(|n| SIZE.to_pos2() * 0.5 + 80.0 * Vec2::angled(n as f32 * 4.0 * std::f32::consts::PI / 5.0 - 1.57));
        let star = new.shape("Star", [620, 420], vec![star.collect()]);
        let fade = new.node("fade", [420, 20]);
        let stack = new.node("stack", [700, 60]);
        let reroute = new.node(kiln_nodes::logic::REROUTE, [560, 360]);
        new.join(forest, fade, "picture");
        new.join(fade, stack, "pictures");
        new.join(lake, reroute, "in");
        new.join(reroute, stack, "pictures");
        new.join(stack, poster, "layer");
        new.join(star, poster, "layer");
        let studies: Vec<Place> =
            (0..3).map(|n| new.picture(["Leaf", "Stone", "Cloud"][n], [n as i32 * 380, 760], vec![hill(60.0 + 40.0 * n as f32)])).collect();
        let recolour = new.node("recolour", [1180, 760]);
        let flip = new.node("flip", [1460, 760]);
        new.join(studies[0], recolour, "picture");
        new.join(recolour, flip, "picture");
        let items: Vec<_> = studies.iter().chain([&recolour, &flip]).map(|place| place.item).collect();
        let (document, shown) = (new.pictures, vec![shown(recolour, "ink")]);
        let group = Group { name: "Studies".into(), colour: 3, shown, ..Group::default() };
        let (id, _) = new.change(|whole| whole.group(document, &items, &[], group)).expect("all are of one document");
        new.view.closed.insert((document, id));
        new.join(flip, poster, "layer");
        let text = "The poster for the fair. Forest in front, the lake behind it.".into();
        let words = Comment { text, at: [1040, -80], size: [320, 80], ..Comment::default() };
        drop(new.change(|whole| whole.add_comment(document, words)));
        new
    }

    /// Fills the board with many canvases, joined in rows.
    pub fn fill(&mut self, many: usize) {
        const ROW: usize = 25;
        let mut last = None;
        for n in 0..many {
            let (x, y) = ((n % ROW) as i32, (n / ROW) as i32);
            let slope = vec![pos2(20.0, 20.0 + (n % 16) as f32 * 10.0), pos2(300.0, 180.0 - (n % 7) as f32 * 20.0)];
            let canvas = self.picture(&format!("Sketch {}", n + 1), [x * 420, 1400 + y * 300], vec![slope]);
            if let Some(last) = last.filter(|_| n % ROW != 0) {
                self.join(last, canvas, "layer");
            }
            last = Some(canvas);
        }
        self.view.picked.clear();
        self.view.show_picked();
    }

    /// Changes the board.
    pub fn change<R>(&mut self, job: impl FnOnce(&mut Whole) -> R) -> R {
        let mut hands = Hands { papers: &mut self.papers, follow: None, asked: vec![] };
        job(&mut Whole { boards: &mut self.boards, contents: &mut hands })
    }

    fn add(&mut self, document: Id, form: Form, name: &str, at: [i32; 2], drawn: Vec<Vec<Pos2>>) -> Place {
        let place = Place::canvas(document, Id::random());
        let lines = drawn.into_iter().enumerate().map(|(n, points)| Line { points, ink: GROUPS[(n + 5) % GROUPS.len()] });
        self.papers.insert(place, Paper::new(form, Drawn(lines.collect())));
        drop(self.change(|whole| whole.add_canvas(place, Canvas { name: name.into(), at, ..Canvas::default() })));
        place
    }
    pub fn picture(&mut self, name: &str, at: [i32; 2], drawn: Vec<Vec<Pos2>>) -> Place {
        self.add(self.pictures, PICTURE, name, at, drawn)
    }
    pub fn shape(&mut self, name: &str, at: [i32; 2], drawn: Vec<Vec<Pos2>>) -> Place {
        self.add(self.shapes, SHAPE, name, at, drawn)
    }
    /// A node on the board of Pictures.
    pub fn node(&mut self, kind: &str, at: [i32; 2]) -> Place {
        let document = self.pictures;
        self.change(|whole| whole.add_node(document, Node { kind: kind.into(), at, ..Node::default() }).0)
    }
    /// Joins what something gives to a dot with this key.
    pub fn join(&mut self, from: Place, to: Place, key: &str) {
        let dot = gives(self, from);
        let to = To { place: to, dot: Dot::new(key) };
        drop(self.change(|whole| whole.join(From { place: from, dot }, to)).expect("it fits"));
    }

    /// One frame: the board, then a step for what was done. In Kiln the window hears the keys.
    pub fn show(&mut self, ui: &mut Ui) {
        let heard = kiln_commands::hear::heard(ui.ctx(), self.view.hears());
        heard.into_iter().for_each(|action| self.view.run(action.id));
        let mut hands = Hands { papers: &mut self.papers, follow: Some(&self.follow), asked: vec![] };
        let done = self.view.show(ui, "Board", &mut self.boards, &mut hands, &self.states);
        self.asked = hands.asked;
        for (name, change) in done.steps {
            self.steps.add(&name, change);
        }
        self.offered.extend(done.offered);
        self.module = done.module.or(self.module.take());
        match done.template {
            Some(Templating::Keep(template)) => Arc::make_mut(&mut self.view.templates).push((Default::default(), *template)),
            Some(Templating::Delete(file)) => self.deleted.push(file),
            None => {}
        }
        if let Some(open) = self.view.open()
            && let Some(paper) = self.papers.get(&open)
        {
            let undo = self.drawings.entry(open).or_insert_with(|| Undo::new(&paper.drawn, Limit::default()));
            if kiln_work::hand::rests(ui.ctx()) {
                undo.keep(&paper.drawn, "Draw");
            }
        }
        let ctx = ui.ctx().clone();
        let mut hands = Hands { papers: &mut self.papers, follow: None, asked: vec![] };
        let mut whole = Whole { boards: &mut self.boards, contents: &mut hands };
        self.states = self.follow.refresh(&mut whole, self.view.in_sight(), move || ctx.request_repaint());
    }

    /// Undoes or redoes until so many steps are done: those of the canvas that was worked in last, or of the board.
    pub fn go_to(&mut self, done: usize) {
        if let Some(open) = self.view.works_in()
            && let (Some(undo), Some(paper)) = (self.drawings.get_mut(&open), self.papers.get_mut(&open))
        {
            undo.go_to(&mut paper.drawn, done);
            paper.changed();
            return;
        }
        let mut hands = Hands { papers: &mut self.papers, follow: None, asked: vec![] };
        self.view.take_back(&mut self.boards, &mut hands);
        self.steps.go_to(&mut Whole { boards: &mut self.boards, contents: &mut hands }, done);
    }
    /// How many steps are done there.
    pub fn done(&self) -> usize {
        let drawing = self.view.works_in().and_then(|open| self.drawings.get(&open));
        drawing.map_or(self.steps.past().done(), |undo| undo.past().done())
    }
}

/// A setting that a group shows.
pub fn shown(node: Place, setting: &str) -> kiln_nodes::board::Shown {
    kiln_nodes::board::Shown { node: node.item.id(), setting: setting.into(), other: Default::default() }
}

/// The first dot on the right of something.
fn gives(project: &Project, place: Place) -> Dot {
    let node = project.boards[&place.document].nodes.get(&place.item.id());
    match node.and_then(|node| project.boards[&place.document].kinds.get(&node.kind)) {
        Some(kind) => Dot::new(kind.gives[0].key),
        None => Dot::new(WHOLE),
    }
}
