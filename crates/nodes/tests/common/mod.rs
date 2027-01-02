//! Two pretended modules, one with pictures and one with shapes, so that nothing in the folder can depend on a real one.
#![allow(dead_code, reason = "each test uses a part of it")]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kiln_nodes::board::{Board, Canvas, Comment, Content, Contents, Free, Given, Lost, New, Node, Place, Whole, Work};
use kiln_nodes::fields::{Choice, Field, Holds, Start};
use kiln_nodes::follow::Passed;
use kiln_nodes::form::{Form, Plain, Sets, Thing, is};
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Called, Gives, GivesBy, Kind, Kinds, MenuGroup, Offer, Takes, amount, choice, colour, setting, tick, words};
use kiln_nodes::steps::Change;
use kiln_nodes::wires::{Dot, From, To, WHOLE};
use kiln_undo::Step;
use serde_json::json;

pub const PICTURE: Form = Form { key: "picture", name: "picture", colour: 7, sets: None };
pub const SHAPE: Form = Form { key: "shape", name: "shape", colour: 5, sets: None };
pub const PALETTE: Form = Form { key: "palette", name: "palette", colour: 2, sets: Some(Sets::Colour) };

/// A picture or a shape: what it is made of, in words.
#[derive(Debug, PartialEq)]
pub struct Made(pub String);

impl Thing for Made {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Made>(other) == Some(self)
    }
}

/// Colours, of which the first can set a setting.
pub struct Palette(pub Vec<[u8; 3]>);

impl Thing for Palette {
    fn plain(&self) -> Option<Plain> {
        self.0.first().map(|colour| Plain::Colour(*colour))
    }
}

/// How often `blur` was worked out.
pub static BLURRED: AtomicUsize = AtomicUsize::new(0);
/// How often `tally` was.
pub static TALLIED: AtomicUsize = AtomicUsize::new(0);

fn words_of(things: impl Iterator<Item = impl std::ops::Deref<Target = str>>) -> String {
    things.map(|words| words.to_string()).collect::<Vec<_>>().join("+")
}

const ONE_PICTURE: &[Takes] = &[Takes { key: "picture", name: "Picture", forms: &[PICTURE], many: false, needed: true }];
const GIVES_PICTURE: &[Gives] = &[Gives { key: "picture", name: "Picture", form: PICTURE }];
const EDGES: &[Choice] = &[Choice { key: "soft", name: "Soft" }, Choice { key: "hard", name: "Hard" }];

const WAYS: &[Choice] = &[Choice { key: "even", name: "Even" }, Choice { key: "clumped", name: "Clumped" }];

const OF_PICTURES: &[Kind] = &[
    Kind {
        key: "blur",
        name: "Blur",
        icon: "Blend",
        tip: "Makes a picture less sharp",
        wants: "Join a picture",
        family: "filter",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[
            amount("size", "Size", [0.0, 100.0], 10.0, "px"),
            choice("edge", "Edge", EDGES, "soft"),
            tick("wrap", "Wrap", false),
            colour("tint", "Tint", [255, 255, 255]),
            words("note", "Note"),
        ],
        run: |asked| {
            BLURRED.fetch_add(1, Ordering::SeqCst);
            let size = asked.number("size");
            if size == 13.0 {
                return Err("13 is not a good size".into());
            }
            let picture = asked.input("picture").and_then(is::<Made>).map_or("", |made| &made.0);
            // As much as 50 looks the same from there on.
            Ok(vec![Some(Arc::new(Made(format!("blur({picture},{})", size.min(50.0)))))])
        },
    },
    Kind {
        key: "grain",
        name: "Grain",
        icon: "Blend",
        tip: "Puts grain on a picture",
        wants: "Join a picture",
        family: "filter",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: None,
        settings: &[
            amount("size", "Size", [0.0, 20.0], 10.0, "px"),
            choice("way", "Kind", WAYS, "even"),
            amount("clumps", "Clumps", [0.0, 9.0], 1.0, "").only("way", "clumped"),
            colour("wrap", "Colour", [0, 0, 0]),
        ],
        run: |asked| Ok(vec![asked.inputs.first().map(|(_, thing)| thing.clone())]),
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
        run: |asked| {
            let all = asked.inputs("pictures").filter_map(is::<Made>).map(|made| made.0.as_str());
            Ok(vec![Some(Arc::new(Made(words_of(all))))])
        },
    },
    Kind {
        key: "palette",
        name: "Palette",
        icon: "Eyedropper",
        tip: "The colours of a picture",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: &[Gives { key: "colours", name: "Colours", form: PALETTE }],
        gives_by: None,
        settings: &[],
        run: |_| Ok(vec![Some(Arc::new(Palette(vec![[1, 2, 3], [4, 5, 6]])))]),
    },
    Kind {
        key: "print",
        name: "Print",
        icon: "Layers",
        tip: "Keeps the picture that a canvas takes of it, and can give it twice",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: &[GIVES_PICTURE[0], Gives { key: "second", name: "Second", form: PICTURE }],
        gives_by: Some(GivesBy::count(|node, _| if node.settings.get("twice").is_some_and(|twice| twice == true) { 2 } else { 1 })),
        settings: &[
            tick("twice", "Twice", false),
            amount("size", "Size", [0.0, 100.0], 10.0, "px").off_while("kept", "It keeps its picture"),
            setting(Field { key: "kept", holds: Holds::List(&Holds::Words), start: Start::Empty }, "Kept")
                .in_place_of("picture")
                .keeps(|thing| is::<Made>(thing).map(|made| json!([made.0]))),
        ],
        // After its two dots comes what it shows.
        run: |asked| {
            let kept = asked.kind.value(&asked.node, "kept")[0].as_str().map(String::from);
            let came = || asked.input("picture").and_then(is::<Made>).map_or(String::new(), |made| made.0.clone());
            let words = kept.unwrap_or_else(came);
            let shows = Made(format!("{} letters", words.len()));
            let made: Arc<dyn Thing> = Arc::new(Made(words));
            Ok(vec![Some(made.clone()), Some(made), Some(Arc::new(shows))])
        },
    },
    Kind {
        key: "tally",
        name: "Tally",
        icon: "Layers",
        tip: "Remembers what it was last asked to count, and calls its dot by it",
        wants: "Join a picture",
        family: "",
        takes: ONE_PICTURE,
        gives: GIVES_PICTURE,
        gives_by: Some(GivesBy {
            first: |_, _| 1,
            called: |node, _| {
                let name = node.settings.get("counted")?[0].as_str()?;
                Some(Called { colour: Some([1, 2, 3]), ..Called::new(name) })
            },
        }),
        settings: &[setting(Field { key: "counted", holds: Holds::List(&Holds::Words), start: Start::Empty }, "Counted")
            .learns(|thing| is::<Made>(thing).map(|made| json!([made.0])))],
        // It shows what it counted, and what it knew and who uses it goes out.
        run: |asked| {
            TALLIED.fetch_add(1, Ordering::SeqCst);
            let came = asked.input("picture").and_then(is::<Made>).map_or(String::new(), |made| made.0.clone());
            let before = asked.last.as_deref().and_then(is::<Made>).map_or("nothing", |made| &made.0);
            let out = Made(format!("{before} then {came} for {}", asked.taken.join(",")));
            Ok(vec![Some(Arc::new(out)), Some(Arc::new(Made(came)))])
        },
    },
];

const OF_SHAPES: &[Kind] = &[Kind {
    key: "bevel",
    name: "Bevel",
    icon: "Cube",
    tip: "Rounds the edges of a shape",
    wants: "Join a shape",
    family: "",
    takes: &[Takes { key: "shape", name: "Shape", forms: &[SHAPE], many: false, needed: true }],
    gives: &[Gives { key: "shape", name: "Shape", form: SHAPE }],
    gives_by: None,
    settings: &[],
    run: |asked| Ok(vec![asked.inputs.first().map(|(_, thing)| thing.clone())]),
}];

const MENU: &[MenuGroup] = &[MenuGroup {
    name: "Filters",
    colour: 2,
    offers: &[
        Offer { kind: "blur", set: None, what: "Less sharp", also: "gaussian" },
        Offer { kind: "blur", set: Some(["edge", "hard"]), what: "With hard edges", also: "" },
        Offer { kind: "grain", set: None, what: "Like film", also: "noise" },
    ],
}];

pub fn picture_kinds() -> Arc<Kinds> {
    Arc::new(Kinds::new(&[OF_PICTURES], MENU))
}

pub fn shape_kinds() -> Arc<Kinds> {
    Arc::new(Kinds::new(&[OF_SHAPES], &[]))
}

/// A canvas of either module: what was drawn in it, and a layer for each wire.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub drawn: String,
    pub form: Form,
    pub layers: Vec<Layer>,
    /// What the wires brought, with its version.
    pub got: BTreeMap<Id, (u64, Option<String>)>,
    /// Only what it receives is known.
    pub is_closed: bool,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: Id,
    pub from: From,
    /// What the user added on top.
    pub on_top: String,
    /// It is only to look at.
    pub is_guide: bool,
}

impl Drawn {
    pub fn draw(&mut self, more: &str) {
        self.drawn += more;
        self.version += 1;
    }
    /// What shows, with what came by wires. Without `all`, what is only to look at is left out.
    pub fn shown(&self, all: bool) -> String {
        let layers = self.layers.iter().filter(|layer| all || !layer.is_guide);
        let layers = layers.filter_map(|layer| self.got.get(&layer.id)?.1.as_deref());
        words_of([self.drawn.as_str()].into_iter().chain(layers))
    }
}

impl Content for Drawn {
    fn gives(&self) -> Vec<Given> {
        let whole = Given { dot: Dot::new(WHOLE), name: "All of it".into(), form: self.form };
        let layers = self.layers.iter().map(|layer| Given { dot: Dot::of("layer", layer.id), name: "Layer".into(), form: self.form });
        [whole].into_iter().chain(layers).collect()
    }
    fn takes(&self) -> Vec<Free> {
        vec![Free { dot: Dot::new("layer"), name: "New layer".into() }]
    }
    fn receives(&self) -> Vec<(Dot, From)> {
        self.layers.iter().map(|layer| (Dot::of("layer", layer.id), layer.from.clone())).collect()
    }
    fn refuses(&self, _: &Dot, form: &Form) -> Option<String> {
        // Shapes make pictures, but pictures make no shapes.
        let fits = *form == self.form || *form == SHAPE;
        (!fits).then(|| format!("A canvas with {}s takes no {}", self.form.name, form.name))
    }
    fn is_guide(&self, into: &Dot) -> bool {
        self.layers.iter().any(|layer| Some(layer.id) == into.of && layer.is_guide)
    }
    fn takes_guide(&self, into: &Dot, form: &Form) -> bool {
        into.of.is_none() && self.form == PICTURE && *form == PICTURE
    }
    fn take(&mut self, _: &Dot, new: &New) -> Dot {
        let id = Id::random();
        self.layers.push(Layer { id, from: new.from.clone(), on_top: String::new(), is_guide: new.is_guide });
        self.version += 1;
        Dot::of("layer", id)
    }
    fn follow(&mut self, into: &Dot, from: &From) {
        let layer = self.layers.iter_mut().find(|layer| Some(layer.id) == into.of).unwrap();
        layer.from = from.clone();
        self.version += 1;
    }
    fn lose(&mut self, into: &Dot) -> Option<Lost> {
        let at = self.layers.iter().position(|layer| Some(layer.id) == into.of)?;
        self.version += 1;
        Some(Lost { held: Box::new((at, self.layers.remove(at))), bytes: 100 })
    }
    fn give_back(&mut self, lost: Lost) {
        let (at, layer) = *lost.held.downcast::<(usize, Layer)>().unwrap();
        self.layers.insert(at.min(self.layers.len()), layer);
        self.version += 1;
    }
    fn has(&self, into: &Dot) -> Option<u64> {
        self.got.get(&into.of?).map(|(version, _)| *version)
    }
    fn receive(&mut self, into: &Dot, passed: Option<&Passed>) {
        let words = passed.and_then(|passed| is::<Made>(&*passed.thing)).map(|made| made.0.clone());
        self.got.insert(into.of.unwrap(), (passed.map_or(0, |passed| passed.version), words));
        self.version += 1;
    }
    fn begins(&self, _: &Dot) -> Option<Arc<dyn Thing>> {
        Some(Arc::new(Made(self.drawn.clone())))
    }
    fn is_open(&self) -> bool {
        !self.is_closed
    }
    fn shows(&self, dots: &[Dot]) -> Work {
        let (words, many) = (self.shown(false), dots.len());
        Box::new(move || {
            let made: Arc<dyn Thing> = Arc::new(Made(words));
            Ok(vec![Some(made); many])
        })
    }
    fn version(&self) -> u64 {
        self.version
    }
}

#[derive(Default)]
pub struct AllContents(pub BTreeMap<Place, Drawn>);

impl Contents for AllContents {
    fn get(&self, canvas: Place) -> Option<&dyn Content> {
        self.0.get(&canvas).map(|drawn| drawn as _)
    }
    fn get_mut(&mut self, canvas: Place) -> Option<&mut dyn Content> {
        self.0.get_mut(&canvas).map(|drawn| drawn as _)
    }
    fn remove(&mut self, canvas: Place) -> Option<Lost> {
        self.0.remove(&canvas).map(|drawn| Lost { held: Box::new(drawn), bytes: 1000 })
    }
    fn give_back(&mut self, canvas: Place, lost: Lost) {
        self.0.insert(canvas, *lost.held.downcast().unwrap());
    }
}

/// A project with a document of pictures and one of shapes.
pub struct Project {
    pub boards: BTreeMap<Id, Board>,
    pub contents: AllContents,
    pub pictures: Id,
    pub shapes: Id,
}

/// All that can be seen of a project.
pub type Seen = Vec<(Canvases, Others, Vec<(Place, String, Vec<Layer>)>)>;
type Canvases = BTreeMap<Id, Canvas>;
type Others = (BTreeMap<Id, Node>, BTreeMap<Id, Comment>, BTreeMap<Id, kiln_nodes::board::Group>);

impl Project {
    pub fn new() -> Project {
        let (pictures, shapes) = (Id::random(), Id::random());
        let boards = [Board::new(pictures, picture_kinds()), Board::new(shapes, shape_kinds())];
        let boards = boards.into_iter().map(|board| (board.id, board)).collect();
        Project { boards, contents: AllContents::default(), pictures, shapes }
    }
    pub fn whole(&mut self) -> Whole<'_> {
        Whole { boards: &mut self.boards, contents: &mut self.contents }
    }
    fn add_canvas(&mut self, document: Id, name: &str, form: Form) -> Place {
        let place = Place::canvas(document, Id::random());
        self.contents
            .0
            .insert(place, Drawn { drawn: name.into(), form, layers: vec![], got: BTreeMap::new(), is_closed: false, version: 1 });
        drop(self.whole().add_canvas(place, Canvas { name: name.into(), ..Canvas::default() }));
        place
    }
    /// A canvas with a picture, in which its name is drawn.
    pub fn picture(&mut self, name: &str) -> Place {
        self.add_canvas(self.pictures, name, PICTURE)
    }
    pub fn shape(&mut self, name: &str) -> Place {
        self.add_canvas(self.shapes, name, SHAPE)
    }
    /// A node on the board of pictures.
    pub fn node(&mut self, kind: &str) -> Place {
        let document = self.pictures;
        self.whole().add_node(document, Node { kind: kind.into(), ..Node::default() }).0
    }
    /// Joins the first dot of something to a dot with this key.
    pub fn join(&mut self, from: Place, to: Place, key: &str) {
        drop(self.whole().join(from_first(from), To { place: to, dot: Dot::new(key) }).unwrap());
    }
    pub fn drawn(&mut self, canvas: Place) -> &mut Drawn {
        self.contents.0.get_mut(&canvas).unwrap()
    }
    pub fn seen(&self) -> Seen {
        let of = |board: &Board| {
            let drawn = self.contents.0.iter().filter(|(place, _)| place.document == board.id);
            let drawn = drawn.map(|(place, drawn)| (*place, drawn.drawn.clone(), drawn.layers.clone())).collect();
            (board.canvases.clone(), (board.nodes.clone(), board.comments.clone(), board.groups.clone()), drawn)
        };
        self.boards.values().map(of).collect()
    }
    /// Does something, and checks that undoing it gives back what was there, and doing it again what it made.
    pub fn there_and_back(&mut self, job: impl FnOnce(&mut Whole) -> Change) {
        let before = self.seen();
        let mut change = job(&mut self.whole());
        let after = self.seen();
        assert_ne!(before, after, "it did something");
        for _ in 0..2 {
            change.undo(&mut self.whole());
            assert_eq!(self.seen(), before);
            change.redo(&mut self.whole());
            assert_eq!(self.seen(), after);
        }
    }
}

/// The dot that things of these modules give their picture from.
pub fn from_first(place: Place) -> From {
    let key = match place.item {
        kiln_nodes::board::Item::Canvas(_) => WHOLE,
        _ => "picture",
    };
    From { place, dot: Dot::new(key) }
}
