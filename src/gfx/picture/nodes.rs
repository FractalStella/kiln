//! The board's nodes: what one is, what goes through its wires, and the work beside the window that keeps what it gives
//! and shows in step with what it reads (`Nodes::refresh`). A node never changes the canvases it reads. What each kind
//! takes and can be set to is in specs.rs, what it works out in make.rs; links_ui.rs feeds the nodes and nodes_ui.rs
//! draws them.
use super::adjust::{self, Params};
use super::dots::Dot;
use super::layers::Correction;
use super::slots::Slots;
use super::{Img, ops};
use crate::gfx::booklet::pages::Role;
use crate::ui::background::{self, Pending};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub mod batch;
mod colours;
mod flats;
mod logic;
mod make;
mod masks;
mod offers;
mod pictures;
mod repair;
mod shapes;
mod specs;
mod sprites;
mod telling;
pub use masks::Mask;
pub use offers::{GROUPS, Offer};
pub use specs::{Set, packed};
pub use sprites::{Places, SPRITE_KEYS};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Layers,
    Filter,
    Generate,
    CleanLines,
    Warp,
    Repair,
    Tidy,
    Flats,
    Switch,
    Correction,
    Recolour,
    Index,
    Split,
    Palette,
    Shades,
    ColourMask,
    LightMask,
    Grow,
    Combine,
    Fade,
    CutOut,
    Sheet,
    Slice,
    Directions,
    Tileset,
    Normals,
    Check,
    Match,
    Print,
    Compare,
    File,
    Booklet,
    Note,
    Blend,
    Transform,
    Resize,
    Trim,
    Repeat,
    Outline,
    Shadow,
    RimLight,
    ShapeMask,
    Channels,
    JoinChannels,
    Solid,
    Gradient,
    Pattern,
    ColourBlind,
    Info,
    Variations,
    IfPicture,
    IfMask,
    IfColour,
    IfNumber,
    YesNo,
    Logic,
    CompareNumbers,
    Number,
    Maths,
    Random,
    Measure,
}

/// The filter or correction of a node, with its settings.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Adjust {
    pub kind: adjust::Kind,
    #[serde(default)]
    pub params: Params,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(from = "Saved")]
pub struct Node {
    pub id: u32,
    pub kind: Kind,
    /// Its upper left corner and width in board pixels; its height follows from what it shows.
    pub at: [i32; 2],
    pub width: i32,
    /// Its settings in the order of `Spec::sets`; one that is not there is as it starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adjust: Option<Adjust>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The colours a Palette keeps, or a node with colours of its own (`has_own`) once one was changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<Slots>,
    /// The colours the dots of Flat colours stand for, in their order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<[u8; 3]>,
    /// The folders whose contents a Layers node lists, by their numbers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<u32>,
    /// Its preview is put away, which keeps a board clear.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
    /// The colour dots of Flat colours that ever had a wire, a bit each: they stay with their colour, so that undo puts
    /// a wire back where it was.
    #[serde(skip_serializing_if = "is_zero")]
    pub held: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A node as files have it. Before nodes had settings of their own a Palette had `count`, a Check view `look` and a
/// Recolour `by_light`; the colours a Palette kept were `kept`, a plain list.
#[derive(Deserialize)]
struct Saved {
    id: u32,
    kind: Kind,
    at: [i32; 2],
    width: i32,
    #[serde(default)]
    values: Vec<f32>,
    #[serde(default)]
    adjust: Option<Adjust>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    open: Vec<u32>,
    #[serde(default)]
    slots: Option<Slots>,
    #[serde(default)]
    kept: Vec<[u8; 3]>,
    #[serde(default)]
    count: Option<usize>,
    #[serde(default)]
    look: Option<String>,
    #[serde(default)]
    by_light: bool,
    #[serde(default)]
    folded: bool,
    #[serde(default)]
    held: u32,
}

impl From<Saved> for Node {
    fn from(s: Saved) -> Node {
        let palette = s.kind == Kind::Palette;
        let mut node = Node {
            values: s.values,
            text: s.text,
            slots: s.slots.or_else(|| palette.then(|| Slots::of(&s.kept))).and_then(Slots::sound),
            kept: if palette { vec![] } else { s.kept },
            open: s.open,
            folded: s.folded,
            held: s.held,
            ..Node::new(s.id, s.kind, s.at, s.width)
        };
        if s.adjust.is_some() {
            node.adjust = s.adjust;
        }
        let was = match s.kind {
            Kind::Palette => s.count.and_then(|n| specs::COUNT.iter().position(|c| *c == n)),
            Kind::Check => s.look.and_then(|l| ["grey", "tones", "mirrored", "blurred"].iter().position(|n| *n == l)),
            Kind::Recolour => s.by_light.then_some(1),
            _ => None,
        };
        if let Some(n) = was.filter(|_| node.values.is_empty()) {
            node.set(0, n as f32);
        }
        node
    }
}

impl Kind {
    /// Its body is a preview that can be put away; a Note's words and a Layers node's list are the node itself.
    pub fn has_preview(self) -> bool {
        !matches!(self, Kind::Note | Kind::Layers) && !self.is_its_settings()
    }
    /// It gives what it is set to, so there is nothing to show below its settings.
    pub fn is_its_settings(self) -> bool {
        matches!(self, Kind::Variations | Kind::YesNo | Kind::Number)
    }
}

impl Node {
    pub fn new(id: u32, kind: Kind, at: [i32; 2], width: i32) -> Node {
        let first = match kind {
            Kind::Filter => Some(adjust::Kind::Blur),
            Kind::Correction => Some(adjust::Kind::Curves),
            _ => None,
        };
        let adjust = first.map(|kind| Adjust { kind, params: Params::default() });
        Node {
            id,
            kind,
            at,
            width,
            values: vec![],
            adjust,
            text: String::new(),
            slots: None,
            kept: vec![],
            open: vec![],
            folded: false,
            held: 0,
        }
    }
    /// Whether it is a Palette that keeps the colours it has.
    pub fn holds(&self) -> bool {
        self.kind == Kind::Palette && self.ticked(KEEPS) && self.slots.is_some()
    }
    /// Whether it lists the colours of its picture, to change them in the node: while no palette is wired to it.
    pub fn has_own(&self) -> bool {
        match self.kind {
            Kind::Index => true,
            Kind::Recolour => matches!(colours::WAYS.get(self.picked(0)), Some(colours::Way::InOrder)),
            _ => false,
        }
    }
    /// What it needs, as it is set.
    pub fn wants(&self) -> &'static str {
        // One with colours of its own does without a palette.
        if self.has_own() { Kind::Index.spec().wants } else { self.kind.spec().wants }
    }
    /// Keeps `slots`.
    pub fn hold(&mut self, slots: Slots) {
        if self.kind == Kind::Palette {
            self.set(KEEPS, 1.0);
        }
        self.slots = Some(slots.taken_from(None));
    }
    /// The parts that change what it makes.
    fn settings(&self) -> Node {
        let mut n = Node { at: [0; 2], width: 0, open: vec![], folded: false, ..self.clone() };
        // A Variations node gives one dot for each of its names; elsewhere words are for the eye.
        if n.kind != Kind::Variations {
            n.text.clear();
        }
        // The colours of Flat colours come out of the work, they do not change it.
        if n.kind == Kind::Flats {
            n.kept.clear();
            n.held = 0;
        }
        if let Some(a) = &mut n.adjust {
            a.params.show_as(&Params::default());
        }
        n
    }
}

/// A picture on its way through the wires.
#[derive(Clone)]
pub struct Pic {
    /// The canvas it is of, or the first one it was made from.
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub dpi: u32,
    pub role: Role,
    /// For a sheet, where its sprites are. A changed picture has lost them.
    pub places: Option<Arc<Places>>,
    pub rgba: Arc<Vec<u8>>,
}

/// The place of "Keep these" among a Palette's settings.
pub const KEEPS: usize = 1;

/// What a picture for the screen has.
const SCREEN_DPI: u32 = 72;
/// Pictures are looked at no larger than this: enough for their colours and for a node on screen.
const LOOKED_AT: usize = 512;

/// Pictures up to this large are taken for pixel art.
const PIXEL_ART: usize = 128;

impl Pic {
    fn img(&self) -> Img {
        Img { w: self.w as i32, h: self.h as i32, d: self.rgba.to_vec() }
    }
    fn small(&self) -> Img {
        let (w, h, d) = ops::thumb(self.w as usize, self.h as usize, &self.rgba, LOOKED_AT);
        Img { w: w as i32, h: h as i32, d }
    }
    /// A picture that was made from no canvas.
    fn new(img: Img, name: &str) -> Pic {
        let (w, h) = (img.w as u32, img.h as u32);
        Pic { id: 0, name: name.to_string(), w, h, dpi: SCREEN_DPI, role: Role::Page, places: None, rgba: Arc::new(img.d) }
    }
    /// `img`, made from this picture.
    fn made(&self, img: Img) -> Pic {
        Pic { w: img.w as u32, h: img.h as u32, rgba: Arc::new(img.d), name: self.name.clone(), places: None, ..*self }
    }
}

/// What a wire brings (`dots::Carries` says which dots fit).
#[derive(Clone)]
pub enum Value {
    Picture(Pic),
    Mask(Mask),
    Colours(Arc<Slots>),
    Correction(Arc<Correction>),
    Frames(Arc<Vec<Pic>>),
    Number(f32),
    Truth(bool),
}

/// A value and the version of it: two with the same version are the same.
#[derive(Clone)]
pub struct Passed {
    pub rev: u64,
    pub value: Value,
}

/// A version that nothing had yet. Those of canvases are below them (`canvas_version`).
pub fn new_version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1 << 63);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub fn canvas_version(id: u32, rev: u32) -> u64 {
    // Only the lower half of the numbers, whatever the canvas's.
    (u64::from(id) << 32 | u64::from(rev)) & (u64::MAX >> 1)
}

/// What a node is asked to work out.
pub struct Job {
    pub node: Node,
    /// What comes in by each of its dots, the first joined first; for Print check the whole booklet, in order.
    pub inputs: Vec<(Dot, Passed)>,
    /// Something takes what it gives.
    pub taken: bool,
    /// The line art Flat colours read before.
    pub read: Option<flats::Read>,
    /// The places of the dots that wires leave from.
    pub wired: Vec<usize>,
    /// The colours Flat colours found the last time.
    pub had: Vec<[u8; 3]>,
    /// And where their strokes were.
    pub marks: flats::Marks,
}

/// The colours of Flat colours: those its dots stand for, in order, and those in its picture now.
pub struct Inks {
    pub table: Vec<[u8; 3]>,
    pub found: Vec<[u8; 3]>,
    pub marks: flats::Marks,
}

pub type Shares = Vec<([u8; 3], f32)>;

/// A canvas's main colours, and how close they are to those of the first canvas, from 0 to 1.
#[derive(Clone, PartialEq, Debug)]
pub struct Matched {
    pub name: String,
    pub colours: Shares,
    pub close: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Finding {
    pub good: bool,
    pub text: String,
}

/// What a node shows.
pub enum Made {
    Colours(Shares),
    Ramps(Vec<Vec<[u8; 3]>>),
    Match(Vec<Matched>),
    /// A picture, and for three tones how much of it each tone takes, the darkest first.
    Picture(Img, Option<[f32; 3]>),
    Print(Vec<Finding>),
    /// Lines of plain information.
    Facts(Vec<String>),
    /// Two pictures of one size, the first above the other.
    Compare(Img),
}

/// The picture a node's settings are about, for their controls.
pub struct Looked {
    pub hist: [[u32; 256]; 4],
    pub size: [f32; 2],
}

/// What a node worked out: what it shows, and what it gives by each of its dots.
#[derive(Default)]
pub struct Worked {
    pub made: Option<Made>,
    pub outs: Vec<Option<Value>>,
    pub looked: Option<Box<Looked>>,
    pub read: Option<flats::Read>,
    pub inks: Option<Inks>,
    /// The node's own colours (`Node::has_own`); None while a palette gives them.
    pub own: Option<Slots>,
}

/// What an answer was for.
#[derive(PartialEq)]
struct Asked {
    node: Node,
    inputs: Vec<(Dot, u64)>,
    /// What Colour match and Print check say of each picture besides how it looks.
    told: Vec<(String, u32, Role)>,
    /// For Flat colours, which of its colours are wired: only those get a picture.
    wired: Vec<usize>,
}

impl Job {
    fn asked(&self) -> Asked {
        let told = |i: &(Dot, Passed)| if let Value::Picture(p) = &i.1.value { Some((p.name.clone(), p.dpi, p.role)) } else { None };
        let tells = matches!(self.node.kind, Kind::Match | Kind::Print | Kind::Booklet | Kind::Info);
        Asked {
            node: self.node.settings(),
            inputs: self.inputs.iter().map(|(dot, v)| (*dot, v.rev)).collect(),
            told: self.inputs.iter().filter(|_| tells).filter_map(told).collect(),
            wired: if self.node.kind == Kind::Flats { self.wired.clone() } else { vec![] },
        }
    }
}

struct Shown {
    asked: Asked,
    made: Option<Made>,
    /// By its dots; None once nothing took them, as whole pictures take much memory.
    outs: Option<Vec<Option<Passed>>>,
    looked: Option<Box<Looked>>,
    own: Option<Slots>,
    texture: Option<egui::TextureHandle>,
    /// The work broke off, so it has nothing to show though all it needs is there.
    failed: bool,
}

/// What a node at work says.
pub const WORKING: &str = "Working…";

/// What the nodes have worked out.
#[derive(Default)]
pub struct Nodes {
    shown: HashMap<u32, Shown>,
    working: HashMap<u32, (Asked, Option<Pending<Worked>>, Instant)>,
    /// The line art each Flat colours node read: reading it takes far longer than colouring it.
    read: HashMap<u32, flats::Read>,
    inks: HashMap<u32, Inks>,
}

impl Nodes {
    pub fn made(&self, node: u32) -> Option<&Made> {
        self.shown.get(&node)?.made.as_ref()
    }
    pub fn texture(&self, node: u32) -> Option<&egui::TextureHandle> {
        self.shown.get(&node)?.texture.as_ref()
    }
    pub fn looked(&self, node: u32) -> Option<&Looked> {
        self.shown.get(&node)?.looked.as_deref()
    }
    /// How long a node has been at work.
    pub fn working_for(&self, node: u32) -> Option<Duration> {
        Some(self.working.get(&node)?.2.elapsed())
    }
    /// What a node with nothing to show says.
    pub fn says(&self, node: &Node) -> &'static str {
        match self.shown.get(&node.id) {
            Some(s) if s.failed => "Did not work: try another setting",
            _ if self.working.contains_key(&node.id) => WORKING,
            _ => node.wants(),
        }
    }
    /// What a node gives by its dot `place`, as last worked out.
    pub fn out(&self, node: u32, place: usize) -> Option<&Passed> {
        self.shown.get(&node)?.outs.as_ref()?.get(place)?.as_ref()
    }
    /// The colours of a Flat colours node, once it has worked.
    pub fn inks(&self, node: u32) -> Option<&Inks> {
        self.inks.get(&node)
    }
    /// The picture of the colour at `place` is still to be made.
    fn owes(&self, node: u32, place: usize) -> bool {
        place > 0 && self.inks.contains_key(&node) && self.shown.get(&node).is_some_and(|s| !s.failed && !s.asked.wired.contains(&place))
    }
    /// What the dot `place` gives is still to come.
    pub fn pending(&self, node: u32, place: usize) -> bool {
        self.waits(node) || self.owes(node, place)
    }
    /// The colours a node passes on.
    pub fn colours(&self, node: u32) -> Vec<[u8; 3]> {
        match self.made(node) {
            Some(Made::Colours(c)) => c.iter().map(|c| c.0).collect(),
            Some(Made::Ramps(r)) => r.concat(),
            _ => vec![],
        }
    }
    /// The colours of its own that a node shows (`Node::has_own`).
    pub fn own(&self, node: u32) -> Option<&Slots> {
        self.shown.get(&node)?.own.as_ref()
    }
    /// The slots of a node whose colours are changed in it, for a change of them: those it keeps, or what it makes now.
    /// None for other nodes.
    pub fn slots(&self, node: &Node) -> Option<Slots> {
        if node.has_own() {
            // What is shown may be a moment behind a colour that is being dragged.
            let shown = self.own(node.id)?.clone();
            return Some(match &node.slots {
                Some(newer) => shown.in_colours_of(newer),
                None => shown,
            });
        }
        if node.kind != Kind::Palette {
            return None;
        }
        let held = node.slots.clone().filter(|_| node.holds());
        held.or_else(|| Slots::of(&self.colours(node.id)).sound())
    }
    /// It has not worked out yet what it gives, and will.
    pub fn waits(&self, node: u32) -> bool {
        self.working.contains_key(&node) || self.shown.get(&node).is_none_or(|s| s.outs.is_none())
    }
    /// Works the node out again when what it reads has changed. What it showed and gave stays until the answer is there.
    pub fn refresh(&mut self, ctx: &egui::Context, mut job: Job) {
        let id = job.node.id;
        if let Some((_, slot, _)) = self.working.get_mut(&id) {
            let Some(worked) = background::done(slot) else { return };
            // What takes it does so in the next frame.
            ctx.request_repaint();
            let failed = worked.is_none();
            let Worked { made, outs, looked, read, inks, own } = worked.unwrap_or_default();
            if let Some(inks) = inks {
                self.inks.insert(id, inks);
            }
            if let Some(read) = read {
                self.read.insert(id, read);
            }
            let texture = match &made {
                Some(Made::Picture(img, _) | Made::Compare(img)) => {
                    // Pixel art keeps its squares.
                    let small = (img.w.max(img.h) as usize) <= PIXEL_ART;
                    let look = if small { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.d);
                    Some(ctx.load_texture(format!("paint_node_{id}"), pixels, look))
                }
                _ => None,
            };
            let had = self.shown.get(&id).and_then(|s| s.outs.as_deref()).unwrap_or_default();
            let passed = |(n, value): (usize, Option<Value>)| {
                let value = value?;
                let same = had.get(n).and_then(Option::as_ref).filter(|had| logic::same(&had.value, &value));
                Some(Passed { rev: same.map_or_else(new_version, |had| had.rev), value })
            };
            let outs = outs.into_iter().enumerate().map(passed).collect();
            if let Some((asked, ..)) = self.working.remove(&id) {
                self.shown.insert(id, Shown { asked, made, outs: Some(outs), looked, own, texture, failed });
            }
        }
        let asked = job.asked();
        if let Some(s) = self.shown.get_mut(&id).filter(|s| s.asked == asked) {
            if !job.taken {
                s.outs = None;
            }
            if !job.taken || s.outs.is_some() {
                return;
            }
        }
        job.read = self.read.get(&id).cloned();
        if let Some(inks) = self.inks.get(&id) {
            // The node of this job was read before the last answer came in, while a colour is dragged, so its own list
            // may be one behind.
            job.node.kept.clone_from(&inks.table);
            (job.had, job.marks) = (inks.found.clone(), inks.marks.clone());
        }
        self.working.insert(id, (asked, Some(background::start(move || background::aside(|| job.run()))), Instant::now()));
    }
    /// Lets go of what nodes that are gone showed.
    pub fn keep(&mut self, there: impl Fn(u32) -> bool) {
        self.shown.retain(|id, _| there(*id));
        self.working.retain(|id, _| there(*id));
        self.read.retain(|id, _| there(*id));
        self.inks.retain(|id, _| there(*id));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/nodes/tests.rs"]
mod tests;
