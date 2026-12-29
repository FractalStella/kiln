//! What each kind of node is: its name, its dots and its settings. links.rs joins by the dots, nodes_ui.rs draws them, and
//! `Job::run` works by the settings' order here, which saved boards count on too: new ones go at the end.
use super::super::dots::{Carries, Gives, Takes, many, one};
use super::colours::INKS;
use super::flats;
use super::{Kind, Node};
use crate::theme::NodeUse;
use Carries::{Colours, Frames, Mask, Picture};

/// A setting, as a control in the node. Its value is a number whatever it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Set {
    Amount {
        name: &'static str,
        least: f32,
        most: f32,
        start: f32,
        unit: &'static str,
    },
    Choice {
        name: &'static str,
        of: &'static [&'static str],
        start: usize,
    },
    Tick {
        name: &'static str,
        start: bool,
    },
    Colour {
        name: &'static str,
        start: [u8; 3],
    },
    /// Words, which are the node's own (`Node::text`).
    Words {
        name: &'static str,
    },
}

impl Set {
    fn start(&self) -> f32 {
        match self {
            Set::Amount { start, .. } => *start,
            Set::Choice { start, .. } => *start as f32,
            Set::Tick { start, .. } => f32::from(u8::from(*start)),
            Set::Colour { start, .. } => packed(*start),
            Set::Words { .. } => 0.0,
        }
    }
}

/// A colour as the number a setting keeps, which a float holds exactly.
pub fn packed([r, g, b]: [u8; 3]) -> f32 {
    u32::from_be_bytes([0, r, g, b]) as f32
}

impl Node {
    /// Setting `n` of its kind, as it stands.
    pub fn value(&self, n: usize) -> f32 {
        self.values.get(n).copied().or_else(|| self.kind.spec().sets.get(n).map(Set::start)).unwrap_or(0.0)
    }
    pub fn set(&mut self, n: usize, v: f32) {
        while self.values.len() <= n {
            self.values.push(self.value(self.values.len()));
        }
        self.values[n] = v;
    }
    /// Its dots on the side a wire goes out. Split inks has one for each ink it is set to, and `wired`, the first so many,
    /// as long as wires hold on to them. Slice has always one piece more than wires take.
    pub fn gives(&self, wired: usize) -> &'static [Gives] {
        let all = self.kind.gives();
        let shown = match self.kind {
            Kind::Split => self.picked(0).max(wired),
            Kind::Slice => wired.max(1) + 1,
            Kind::Flats => wired.max(self.kept.len() + 1),
            _ => all.len(),
        };
        &all[..shown.min(all.len())]
    }
    pub fn picked(&self, n: usize) -> usize {
        self.value(n).max(0.0) as usize
    }
    pub fn ticked(&self, n: usize) -> bool {
        self.value(n) != 0.0
    }
    pub fn ink(&self, n: usize) -> [u8; 3] {
        let [_, r, g, b] = (self.value(n) as u32).to_be_bytes();
        [r, g, b]
    }
}

/// The groups of the menu that adds a node: icon and name.
pub const NODE_GROUPS: [(NodeUse, &str, &str); 7] = [
    (NodeUse::Canvas, "layers", "Canvas"),
    (NodeUse::Picture, "image", "Pictures"),
    (NodeUse::Colours, "swatches", "Colours"),
    (NodeUse::Mask, "mask", "Masks"),
    (NodeUse::Sprite, "grid", "Sprites"),
    (NodeUse::Check, "eye", "Checks and notes"),
    (NodeUse::Export, "export", "Files"),
];

pub struct Spec {
    pub kind: Kind,
    pub label: &'static str,
    pub glyph: &'static str,
    pub used_for: NodeUse,
    /// What it does, for its row in the menu.
    pub tip: &'static str,
    /// What to join when it has nothing to show.
    pub wants: &'static str,
    pub takes: &'static [Takes],
    pub gives: &'static [Gives],
    pub sets: &'static [Set],
}

const fn gives(name: &'static str, what: Carries) -> Gives {
    Gives { name, what }
}

const fn amount(name: &'static str, [least, most]: [f32; 2], start: f32, unit: &'static str) -> Set {
    Set::Amount { name, least, most, start, unit }
}

const fn choice(name: &'static str, of: &'static [&'static str]) -> Set {
    Set::Choice { name, of, start: 0 }
}

const fn tick(name: &'static str, start: bool) -> Set {
    Set::Tick { name, start }
}

const PICTURE_OUT: &[Gives] = &[gives("Picture", Picture)];
const MASK_OUT: &[Gives] = &[gives("Mask", Mask)];
const PICTURE_IN: &[Takes] = &[one("Picture", &[Picture])];
/// The whole picture of Flat colours, then a dot for each of its colours, shown as their swatches.
const FLATS_OUT: [Gives; flats::INKS + 1] = {
    let mut all = [gives("Colour", Picture); flats::INKS + 1];
    all[0] = gives("Picture", Picture);
    all
};
/// How many colours a palette may show.
pub const COUNTS: &[&str] = &["4 colours", "6 colours", "8 colours", "12 colours", "16 colours"];
pub const COUNT: [usize; 5] = [4, 6, 8, 12, 16];

/// The pieces of a sheet that have a dot of their own.
pub(super) const PIECE_DOTS: usize = 16;
const PIECES: [Gives; PIECE_DOTS + 1] = [
    gives("Frames", Frames),
    gives("Piece 1", Picture),
    gives("Piece 2", Picture),
    gives("Piece 3", Picture),
    gives("Piece 4", Picture),
    gives("Piece 5", Picture),
    gives("Piece 6", Picture),
    gives("Piece 7", Picture),
    gives("Piece 8", Picture),
    gives("Piece 9", Picture),
    gives("Piece 10", Picture),
    gives("Piece 11", Picture),
    gives("Piece 12", Picture),
    gives("Piece 13", Picture),
    gives("Piece 14", Picture),
    gives("Piece 15", Picture),
    gives("Piece 16", Picture),
];

/// Every kind, in menu order.
pub static SPECS: &[Spec] = &[
    Spec {
        kind: Kind::Layers,
        label: "Layers",
        glyph: "layers",
        used_for: NodeUse::Canvas,
        tip: "A dot for every layer of a canvas, to wire them on one by one",
        wants: "Join a canvas",
        takes: &[one("Canvas", &[Picture])],
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::Filter,
        label: "Filter",
        glyph: "filter",
        used_for: NodeUse::Picture,
        tip: "Any filter of Paint, kept up with the picture; a mask says where",
        wants: "Join a picture",
        takes: &[one("Picture", &[Picture]), one("Mask", &[Mask])],
        gives: PICTURE_OUT,
        sets: &[],
    },
    Spec {
        kind: Kind::Generate,
        label: "Generate",
        glyph: "generate",
        used_for: NodeUse::Picture,
        tip: "Clouds, paper, cells, waves, speed lines or focus lines",
        wants: "This draws by itself",
        takes: &[],
        gives: PICTURE_OUT,
        sets: &[
            choice("What it draws", &["Clouds", "Paper", "Cells", "Waves", "Speed lines", "Focus lines"]),
            amount("Size", [4.0, 1000.0], 120.0, " px"),
            amount("Variation", [1.0, 100.0], 1.0, ""),
            amount("Width", [16.0, 8192.0], 1024.0, " px"),
            amount("Height", [16.0, 8192.0], 1024.0, " px"),
        ],
    },
    Spec {
        kind: Kind::CleanLines,
        label: "Clean lines",
        glyph: "nib",
        used_for: NodeUse::Picture,
        tip: "The lines of a scan or of blue pencil, without the paper",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[amount("Paper white", [10.0, 100.0], 85.0, " %"), tick("Drop colour", true)],
    },
    Spec {
        kind: Kind::Warp,
        label: "Warp",
        glyph: "wind",
        used_for: NodeUse::Picture,
        tip: "Ripples, folds or heat: a picture bent by the colours of another",
        wants: "Join a picture, and one to bend it by",
        takes: &[one("Picture", &[Picture]), one("Bend by", &[Picture])],
        gives: PICTURE_OUT,
        sets: &[amount("Strength", [0.0, 300.0], 24.0, " px")],
    },
    Spec {
        kind: Kind::Repair,
        label: "Repair",
        glyph: "hole",
        used_for: NodeUse::Picture,
        tip: "Fills what the mask shows with what is around it",
        wants: "Join a picture and a mask",
        takes: &[one("Picture", &[Picture]), one("Mask", &[Mask])],
        gives: PICTURE_OUT,
        sets: &[amount("Reach", [4.0, 200.0], 24.0, " px")],
    },
    Spec {
        kind: Kind::Tidy,
        label: "Pixel clean-up",
        glyph: "pixels",
        used_for: NodeUse::Picture,
        tip: "Tidies pixel art after scaling or indexing",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[tick("Stray pixels", true), tick("Double corners", true)],
    },
    Spec {
        kind: Kind::Flats,
        label: "Flat colours",
        glyph: "bucket",
        used_for: NodeUse::Picture,
        tip: "Fills line art from a few rough strokes of colour; the first 32 colours get a wire each",
        wants: "Join line art, and strokes of colour",
        takes: &[one("Lines", &[Picture]), one("Colour hints", &[Picture])],
        gives: &FLATS_OUT,
        sets: &[tick("White stays empty", true)],
    },
    Spec {
        kind: Kind::Switch,
        label: "Switch",
        glyph: "switch",
        used_for: NodeUse::Picture,
        tip: "Passes on one of its pictures: day or night, one costume or another",
        wants: "Join two pictures or more",
        takes: &[many("Picture", &[Picture])],
        gives: PICTURE_OUT,
        // The one shown, which `node_form` names.
        sets: &[choice("Shows", &[])],
    },
    Spec {
        kind: Kind::Correction,
        label: "Correction",
        glyph: "sliders",
        used_for: NodeUse::Colours,
        tip: "Curves, levels or hue once for many canvases, or straight on a picture",
        wants: "Wire it to a canvas, or join a picture",
        takes: PICTURE_IN,
        gives: &[gives("Correction", Carries::Correction), gives("Picture", Picture)],
        sets: &[],
    },
    Spec {
        kind: Kind::Recolour,
        label: "Recolour",
        glyph: "swap",
        used_for: NodeUse::Colours,
        tip: "The picture in the colours of a palette, or in the mood of another picture",
        wants: "Join a picture, and a palette or another picture",
        takes: &[one("Picture", &[Picture]), one("Palette", &[Colours, Picture])],
        gives: PICTURE_OUT,
        sets: &[choice("How the colours change", &["Nearest colour", "By lightness", "Swap in order", "Same mood"])],
    },
    Spec {
        kind: Kind::Index,
        label: "Index colours",
        glyph: "grid",
        used_for: NodeUse::Colours,
        tip: "The picture in the slots of a palette: change a colour there and it changes here",
        wants: "Join a picture",
        takes: &[one("Picture", &[Picture]), one("Palette", &[Colours])],
        gives: &[gives("Picture", Picture), gives("Palette", Colours)],
        sets: &[amount("Colours", [2.0, 64.0], 16.0, ""), amount("Dither", [0.0, 100.0], 0.0, " %")],
    },
    Spec {
        kind: Kind::Split,
        label: "Split inks",
        glyph: "separate",
        used_for: NodeUse::Colours,
        tip: "A mask for every ink, for printing one colour at a time",
        wants: "Join a picture",
        takes: &[one("Picture", &[Picture]), one("Palette", &[Colours])],
        gives: &[
            gives("Ink 1", Mask),
            gives("Ink 2", Mask),
            gives("Ink 3", Mask),
            gives("Ink 4", Mask),
            gives("Ink 5", Mask),
            gives("Ink 6", Mask),
            gives("Ink 7", Mask),
            gives("Ink 8", Mask),
        ],
        sets: &[amount("Inks", [2.0, INKS as f32], 3.0, "")],
    },
    Spec {
        kind: Kind::Palette,
        label: "Palette",
        glyph: "swatches",
        used_for: NodeUse::Colours,
        tip: "Colours for canvases and nodes to share: change one here and it changes in all of them",
        wants: "Join a picture",
        takes: &[many("Picture", &[Picture])],
        gives: &[gives("Palette", Colours)],
        sets: &[Set::Choice { name: "How many colours", of: COUNTS, start: 2 }, tick("Keep these", false)],
    },
    Spec {
        kind: Kind::Shades,
        label: "Shades",
        glyph: "rows",
        used_for: NodeUse::Colours,
        tip: "Lighter and darker steps of each colour",
        wants: "Join a palette or a picture",
        takes: &[one("Palette", &[Colours, Picture])],
        gives: &[gives("Palette", Colours)],
        sets: &[],
    },
    Spec {
        kind: Kind::ColourMask,
        label: "Colour to mask",
        glyph: "eyedropper",
        used_for: NodeUse::Mask,
        tip: "Where a picture has one colour",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: MASK_OUT,
        sets: &[
            Set::Colour { name: "Colour", start: [214, 74, 62] },
            amount("Reach", [0.0, 100.0], 12.0, " %"),
            amount("Soften", [0.0, 100.0], 4.0, " %"),
        ],
    },
    Spec {
        kind: Kind::LightMask,
        label: "Light to mask",
        glyph: "light",
        used_for: NodeUse::Mask,
        tip: "The dark, middle and light parts of a picture as three masks",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[gives("Shadows", Mask), gives("Middle", Mask), gives("Highlights", Mask)],
        sets: &[
            amount("Shadows to", [0.0, 100.0], 33.0, " %"),
            amount("Lights from", [0.0, 100.0], 66.0, " %"),
            amount("Edge", [0.0, 100.0], 20.0, " %"),
        ],
    },
    Spec {
        kind: Kind::Grow,
        label: "Grow or shrink",
        glyph: "grow",
        used_for: NodeUse::Mask,
        tip: "A mask made wider, tighter, softer or turned inside out",
        wants: "Join a mask",
        takes: &[one("Mask", &[Mask])],
        gives: MASK_OUT,
        sets: &[amount("Grow", [-100.0, 100.0], 8.0, " px"), amount("Soften", [0.0, 100.0], 0.0, " px"), tick("Inside out", false)],
    },
    Spec {
        kind: Kind::Combine,
        label: "Combine masks",
        glyph: "merge",
        used_for: NodeUse::Mask,
        tip: "Several masks as one: added, taken away, or only where they overlap",
        wants: "Join two masks or more",
        takes: &[many("Mask", &[Mask])],
        gives: MASK_OUT,
        sets: &[choice("How they come together", &["Add", "Take away from the first", "Only the overlap"])],
    },
    Spec {
        kind: Kind::Fade,
        label: "Fade between",
        glyph: "blend",
        used_for: NodeUse::Mask,
        tip: "A smooth fade from one shape out to another, for soft shading",
        wants: "Join an inner and an outer mask",
        takes: &[one("Inner", &[Mask]), one("Outer", &[Mask])],
        gives: MASK_OUT,
        sets: &[choice("How it fades", &["Curve", "Straight"])],
    },
    Spec {
        kind: Kind::CutOut,
        label: "Cut out",
        glyph: "mask",
        used_for: NodeUse::Mask,
        tip: "Only the part of a picture that the mask shows",
        wants: "Join a picture and a mask",
        takes: &[one("Picture", &[Picture]), one("Mask", &[Mask])],
        gives: PICTURE_OUT,
        sets: &[tick("Inside out", false)],
    },
    Spec {
        kind: Kind::Sheet,
        label: "Sprite sheet",
        glyph: "wrap_grid",
        used_for: NodeUse::Sprite,
        tip: "Many sprites on one picture, with a list of where each is",
        wants: "Join sprites or frames",
        takes: &[many("Sprites", &[Picture, Frames])],
        gives: PICTURE_OUT,
        sets: &[
            choice("The point that stands still", &["Pivot: feet", "Pivot: middle", "Pivot: top left"]),
            choice("How they are laid out", &["Packed", "Places of one size"]),
            amount("Margin", [0.0, 32.0], 1.0, " px"),
            tick("Trim clear edges", true),
        ],
    },
    Spec {
        kind: Kind::Slice,
        label: "Slice",
        glyph: "knife",
        used_for: NodeUse::Sprite,
        tip: "Cuts a sheet into its pieces",
        wants: "Join a sheet",
        takes: PICTURE_IN,
        gives: &PIECES,
        sets: &[amount("Width", [4.0, 1024.0], 32.0, " px"), amount("Height", [4.0, 1024.0], 32.0, " px")],
    },
    Spec {
        kind: Kind::Directions,
        label: "Directions",
        glyph: "mirror_h",
        used_for: NodeUse::Sprite,
        tip: "A sprite facing left and right from one drawing",
        wants: "Join a sprite",
        takes: PICTURE_IN,
        gives: &[gives("Left", Picture), gives("Right", Picture)],
        sets: &[choice("The way it is drawn", &["Drawn facing left", "Drawn facing right"])],
    },
    Spec {
        kind: Kind::Tileset,
        label: "Tileset",
        glyph: "patterns",
        used_for: NodeUse::Sprite,
        tip: "The 47 tiles of ground from its middle and its upper edge",
        wants: "Join a middle and an edge",
        takes: &[one("Middle", &[Picture]), one("Edge", &[Picture]), one("Corner", &[Picture])],
        gives: PICTURE_OUT,
        sets: &[],
    },
    Spec {
        kind: Kind::Normals,
        label: "Normal map",
        glyph: "axes",
        used_for: NodeUse::Sprite,
        tip: "For lights in a game: light parts stand out, dark ones are deep",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[amount("Depth", [0.0, 100.0], 50.0, " %")],
    },
    Spec {
        kind: Kind::Check,
        label: "Check view",
        glyph: "eye",
        used_for: NodeUse::Check,
        tip: "The picture in grey, in three tones, mirrored or blurred",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[choice("How the picture is shown", &["Grey", "Three tones", "Mirrored", "Blurred"])],
    },
    Spec {
        kind: Kind::Match,
        label: "Colour match",
        glyph: "chart",
        used_for: NodeUse::Check,
        tip: "How close the colours of each picture are to the first one's",
        wants: "Join two pictures or more",
        takes: &[many("Picture", &[Picture])],
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::Print,
        label: "Print check",
        glyph: "measure",
        used_for: NodeUse::Check,
        tip: "What to put right before the booklet is printed",
        wants: "Join a canvas",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::Compare,
        label: "Compare",
        glyph: "columns",
        used_for: NodeUse::Check,
        tip: "Two pictures in one place, with a line to drag between them",
        wants: "Join two pictures",
        takes: &[one("Before", &[Picture]), one("After", &[Picture])],
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::File,
        label: "File",
        glyph: "export",
        used_for: NodeUse::Export,
        tip: "A picture that Export saves, in one size or several",
        wants: "Join a picture to this node first",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[
            tick("1×", true),
            tick("2×", false),
            tick("4×", false),
            tick("Each picture of the Switch", false),
            Set::Words { name: "File name" },
        ],
    },
    Spec {
        kind: Kind::Booklet,
        label: "Booklet",
        glyph: "booklet",
        used_for: NodeUse::Export,
        tip: "The pages a canvas is joined with, as one file that Export saves",
        wants: "Join a page to this node first",
        takes: &[one("Pages", &[Carries::Page])],
        gives: &[],
        sets: &[
            choice("The kind of file", &["PDF", "PDF to print", "CBZ", "PNG pages"]),
            tick("Keep every pixel", true),
            Set::Words { name: "File name" },
        ],
    },
    Spec {
        kind: Kind::Note,
        label: "Note",
        glyph: "note",
        used_for: NodeUse::Check,
        tip: "Words beside a canvas",
        wants: "Double-click to write",
        takes: &[many("About", &[Picture])],
        gives: &[],
        sets: &[],
    },
];

impl Kind {
    pub fn all() -> impl Iterator<Item = Kind> {
        SPECS.iter().map(|s| s.kind)
    }
    pub fn spec(self) -> &'static Spec {
        // `every_kind_is_listed_once` holds the list to it.
        SPECS.iter().find(|s| s.kind == self).unwrap_or(&SPECS[0])
    }
    pub fn label(self) -> &'static str {
        self.spec().label
    }
    /// The dots on the side a wire comes in, from the top.
    pub fn takes(self) -> &'static [Takes] {
        self.spec().takes
    }
    /// The dots on the side a wire goes out, from the top. A Layers node has those of its canvas's layers instead
    /// (`Paint::layer_dots`).
    pub fn gives(self) -> &'static [Gives] {
        self.spec().gives
    }
}
