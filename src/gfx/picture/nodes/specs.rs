//! What each kind of node is: its name, its dots and its settings. links.rs joins by the dots, nodes_ui.rs draws them, and
//! `Job::run` works by the settings' order here, which saved boards count on too: new ones go at the end.
use super::super::dots::{Carries, Dot, Gives, Takes, many, one};
use super::super::layers::MODES;
use super::colours::INKS;
use super::flats;
use super::logic::{ASKS, RULES, SUMS, VARIATIONS};
use super::{Kind, Node};
use crate::theme::NodeUse;
use Carries::{Colours, Frames, Mask, Number, Picture, Truth};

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
    /// A number without ends, typed or dragged.
    Number {
        name: &'static str,
        start: f32,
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
            Set::Amount { start, .. } | Set::Number { start, .. } => *start,
            Set::Choice { start, .. } => *start as f32,
            Set::Tick { start, .. } => f32::from(u8::from(*start)),
            Set::Colour { start, .. } => packed(*start),
            Set::Words { .. } => 0.0,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Set::Amount { name, .. }
            | Set::Number { name, .. }
            | Set::Choice { name, .. }
            | Set::Tick { name, .. }
            | Set::Colour { name, .. }
            | Set::Words { name } => name,
        }
    }
    /// What a wire must bring to set it.
    fn takes(&self) -> &'static [Carries] {
        match self {
            Set::Amount { .. } | Set::Number { .. } | Set::Choice { .. } => &[Number],
            Set::Tick { .. } => &[Truth],
            Set::Colour { .. } => &[Colours],
            Set::Words { .. } => &[],
        }
    }
}

/// A colour as the number a setting keeps, which a float holds exactly.
pub fn packed([r, g, b]: [u8; 3]) -> f32 {
    u32::from_be_bytes([0, r, g, b]) as f32
}

impl Node {
    /// What it is called: a filter, a pattern or a way of recolouring by its own name.
    pub fn label(&self) -> &'static str {
        match (&self.adjust, self.kind.spec().sets.first()) {
            (Some(a), _) => a.kind.name(),
            (None, Some(Set::Choice { of, .. })) if self.kind.named_by_choice() => of[self.picked(0).min(of.len() - 1)],
            _ => self.kind.label(),
        }
    }
    pub fn icon(&self) -> &'static str {
        let own = || super::offers::icon_of_choice(self.kind, self.picked(0)).unwrap_or(self.kind.spec().glyph);
        self.adjust.as_ref().map_or_else(own, |a| a.kind.icon())
    }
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
    /// Its dots on the side a wire goes out. Colour separation has one for each ink it is set to, and `wired`, the first so many,
    /// as long as wires hold on to them. Slice has always one piece more than wires take.
    pub fn gives(&self, wired: usize) -> &'static [Gives] {
        let all = self.kind.gives();
        let shown = match self.kind {
            Kind::Split => self.picked(0).max(wired),
            Kind::Slice => wired.max(1) + 1,
            Kind::Flats => wired.max(self.kept.len() + 1),
            Kind::Variations => wired.max(self.variations().len() + 1),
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

pub struct Spec {
    pub kind: Kind,
    pub label: &'static str,
    pub glyph: &'static str,
    pub used_for: NodeUse,
    /// What it does, for the tooltip of its row in the menu.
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
/// The blend modes of Blend two pictures. Dissolve, the last, needs a pixel's place, which `layers::mix` does not take.
const ALL_MODES: &[&str] = &MODES;
const BLENDS: &[&str] = ALL_MODES.split_at(MODES.len() - 1).0;
const TWO_COLOURS: [[u8; 3]; 2] = [[0, 0, 0], [255, 255, 255]];
/// The size of a picture made from nothing.
const WIDE: Set = amount("Width", [16.0, MAX_SIDE], 1024.0, " px");
const HIGH: Set = amount("Height", [16.0, MAX_SIDE], 1024.0, " px");
/// No node makes a picture wider or higher than this.
pub(super) const MAX_SIDE: f32 = 8192.0;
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

/// The number of the variation picked, then whether it is this one: a dot for each, called by its name (`Paint::dot_name`).
const VARIATIONS_OUT: [Gives; VARIATIONS + 1] = {
    let mut all = [gives("This variation", Truth); VARIATIONS + 1];
    all[0] = gives("Which one", Number);
    all
};
const NUMBER_OUT: &[Gives] = &[gives("Number", Number)];
const TRUTH_OUT: &[Gives] = &[gives("Yes or no", Truth)];
const YES: Set = tick("Yes", true);

const fn count(name: &'static str, start: f32) -> Set {
    Set::Number { name, start }
}

/// Every kind. offers.rs has the menu they are added from.
pub static SPECS: &[Spec] = &[
    Spec {
        kind: Kind::Layers,
        label: "Split layers",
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
            choice("What it draws", &["Clouds", "Paper texture", "Cell noise", "Waves", "Speed lines", "Focus lines"]),
            amount("Size", [4.0, 1000.0], 120.0, " px"),
            amount("Variation", [1.0, 100.0], 1.0, ""),
            WIDE,
            HIGH,
        ],
    },
    Spec {
        kind: Kind::CleanLines,
        label: "Extract line art",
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
        label: "Displacement map",
        glyph: "wind",
        used_for: NodeUse::Picture,
        tip: "Ripples, folds or heat: a picture bent by the colours of another",
        wants: "Join a picture, and one to displace it by",
        takes: &[one("Picture", &[Picture]), one("Displace by", &[Picture])],
        gives: PICTURE_OUT,
        sets: &[amount("Strength", [0.0, 300.0], 24.0, " px")],
    },
    Spec {
        kind: Kind::Repair,
        label: "Fill holes",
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
        glyph: "tidy",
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
        label: "Switch pictures",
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
        tip: "The picture in other colours: ones you change here, a palette's, or the mood of another picture",
        wants: "Join a picture, and a palette or another picture",
        takes: &[one("Picture", &[Picture]), one("Palette", &[Colours, Picture])],
        gives: PICTURE_OUT,
        sets: &[choice("How the colours change", &["Snap to palette", "Colour by lightness", "Palette swap", "Match colours"])],
    },
    Spec {
        kind: Kind::Index,
        label: "Index colours",
        glyph: "grid",
        used_for: NodeUse::Colours,
        tip: "The picture in a few colours, its own or a palette's: change one and the picture follows",
        wants: "Join a picture",
        takes: &[one("Picture", &[Picture]), one("Palette", &[Colours])],
        gives: &[gives("Picture", Picture), gives("Palette", Colours)],
        sets: &[amount("Colours", [2.0, 64.0], 16.0, ""), amount("Dither", [0.0, 100.0], 0.0, " %")],
    },
    Spec {
        kind: Kind::Split,
        label: "Colour separation",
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
        label: "Lighter and darker shades",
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
        label: "Mask by colour",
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
        label: "Mask by brightness",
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
        label: "Grow or shrink mask",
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
        label: "Fade between masks",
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
        label: "Apply mask",
        glyph: "clip",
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
        glyph: "grid",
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
        label: "Slice sprite sheet",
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
        label: "Left and right facing",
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
        glyph: "table",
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
        tip: "See the values, the shape or the colour strength, or look at it with fresh eyes",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[choice(
            "How the picture is shown",
            &["Value check", "Three-tone check", "Mirror check", "Blur check", "Silhouette check", "Saturation check"],
        )],
    },
    Spec {
        kind: Kind::ColourBlind,
        label: "Colour-blind check",
        glyph: "colour_blind",
        used_for: NodeUse::Check,
        tip: "How the picture looks to people who tell some colours apart badly",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[choice("Which colours are hard to tell apart", &["Red and green", "Red and green, darker reds", "Blue and yellow"])],
    },
    Spec {
        kind: Kind::Info,
        label: "Picture info",
        glyph: "measure",
        used_for: NodeUse::Check,
        tip: "Size in pixels and in print, number of colours and how much is see-through",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::Match,
        label: "Compare colours",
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
        label: "Before and after",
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
        label: "Export file",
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
            tick("A file for each variation", false),
            Set::Words { name: "File name" },
        ],
    },
    Spec {
        kind: Kind::Booklet,
        label: "Export booklet",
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
            tick("One ZIP file", false),
        ],
    },
    Spec {
        kind: Kind::Blend,
        label: "Blend two pictures",
        glyph: "blend",
        used_for: NodeUse::Picture,
        tip: "One picture over another with a blend mode and a strength; a mask says where. The upper one lies in the middle",
        wants: "Join two pictures",
        takes: &[one("Lower", &[Picture]), one("Upper", &[Picture]), one("Mask", &[Mask])],
        gives: PICTURE_OUT,
        sets: &[choice("Blend mode", BLENDS), amount("Opacity", [0.0, 100.0], 100.0, " %")],
    },
    Spec {
        kind: Kind::Transform,
        label: "Transform",
        glyph: "move",
        used_for: NodeUse::Picture,
        tip: "Moves, scales, turns or flips a picture round its middle; its canvas size stays",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[
            amount("Move across", [-2000.0, 2000.0], 0.0, " px"),
            amount("Move down", [-2000.0, 2000.0], 0.0, " px"),
            amount("Size", [1.0, 400.0], 100.0, " %"),
            amount("Turn", [-180.0, 180.0], 0.0, "°"),
            tick("Flip left to right", false),
            tick("Flip upside down", false),
            tick("Keep pixels sharp", false),
        ],
    },
    Spec {
        kind: Kind::Resize,
        label: "Resize",
        glyph: "scale",
        used_for: NodeUse::Picture,
        tip: "Makes the picture itself larger or smaller. For pixel art keep the pixels sharp",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[amount("Size", [5.0, 800.0], 200.0, " %"), tick("Keep pixels sharp", false)],
    },
    Spec {
        kind: Kind::Trim,
        label: "Trim and pad",
        glyph: "crop",
        used_for: NodeUse::Picture,
        tip: "Cuts off the see-through edges, then adds even space all round",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[tick("Trim clear edges", true), amount("Space round it", [0.0, 512.0], 0.0, " px")],
    },
    Spec {
        kind: Kind::Repeat,
        label: "Repeat",
        glyph: "wrap_grid",
        used_for: NodeUse::Picture,
        tip: "The picture side by side many times: a pattern, or a test of a seamless tile",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[amount("Times across", [1.0, 16.0], 3.0, ""), amount("Times down", [1.0, 16.0], 3.0, "")],
    },
    Spec {
        kind: Kind::Outline,
        label: "Outline",
        glyph: "outline",
        used_for: NodeUse::Picture,
        tip: "A line round the shape in the picture, outside or inside its edge. Sharp pixels suit pixel art",
        wants: "Join a picture with clear parts",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[
            choice("Side of the edge", &["Outside the edge", "Inside the edge"]),
            Set::Colour { name: "Colour", start: TWO_COLOURS[0] },
            amount("Width", [1.0, 64.0], 4.0, " px"),
            tick("Sharp pixels", false),
        ],
    },
    Spec {
        kind: Kind::Shadow,
        label: "Drop shadow",
        glyph: "shadow_shape",
        used_for: NodeUse::Picture,
        tip: "A soft shadow of the shape in the picture, under it",
        wants: "Join a picture with clear parts",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[
            Set::Colour { name: "Colour", start: TWO_COLOURS[0] },
            amount("Move across", [-512.0, 512.0], 12.0, " px"),
            amount("Move down", [-512.0, 512.0], 12.0, " px"),
            amount("Blur", [0.0, 128.0], 12.0, " px"),
            amount("Opacity", [0.0, 100.0], 60.0, " %"),
            tick("Only the shadow", false),
        ],
    },
    Spec {
        kind: Kind::RimLight,
        label: "Rim light",
        glyph: "light",
        used_for: NodeUse::Picture,
        tip: "A lit edge along the side of the shape that faces the light",
        wants: "Join a picture with clear parts",
        takes: PICTURE_IN,
        gives: PICTURE_OUT,
        sets: &[
            Set::Colour { name: "Colour", start: [255, 236, 190] },
            amount("Light from", [0.0, 360.0], 45.0, "°"),
            amount("Width", [1.0, 128.0], 10.0, " px"),
            amount("Soften", [0.0, 64.0], 6.0, " px"),
            amount("Opacity", [0.0, 100.0], 80.0, " %"),
        ],
    },
    Spec {
        kind: Kind::ShapeMask,
        label: "Mask by shape",
        glyph: "mask",
        used_for: NodeUse::Mask,
        tip: "Where there is paint, and not where the picture is see-through",
        wants: "Join a picture with clear parts",
        takes: PICTURE_IN,
        gives: MASK_OUT,
        sets: &[tick("Inside out", false)],
    },
    Spec {
        kind: Kind::Channels,
        label: "Split channels",
        glyph: "separate",
        used_for: NodeUse::Mask,
        tip: "The red, green, blue and alpha of a picture as four masks",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[gives("Red", Mask), gives("Green", Mask), gives("Blue", Mask), gives("Alpha", Mask)],
        sets: &[],
    },
    Spec {
        kind: Kind::JoinChannels,
        label: "Join channels",
        glyph: "layers",
        used_for: NodeUse::Mask,
        tip: "One picture from a mask for each of red, green, blue and alpha, as packed game textures are made",
        wants: "Join a mask",
        takes: &[one("Red", &[Mask]), one("Green", &[Mask]), one("Blue", &[Mask]), one("Alpha", &[Mask])],
        gives: PICTURE_OUT,
        sets: &[],
    },
    Spec {
        kind: Kind::Solid,
        label: "Solid colour",
        glyph: "bucket",
        used_for: NodeUse::Picture,
        tip: "A picture of one colour, for a background or to blend with",
        wants: "This draws by itself",
        takes: &[],
        gives: PICTURE_OUT,
        sets: &[Set::Colour { name: "Colour", start: TWO_COLOURS[1] }, WIDE, HIGH],
    },
    Spec {
        kind: Kind::Gradient,
        label: "Gradient",
        glyph: "opacity",
        used_for: NodeUse::Picture,
        tip: "One colour going over into another, straight or round",
        wants: "This draws by itself",
        takes: &[],
        gives: PICTURE_OUT,
        sets: &[
            choice("Shape", &["Straight", "Round", "Diamond"]),
            Set::Colour { name: "From", start: TWO_COLOURS[0] },
            Set::Colour { name: "To", start: TWO_COLOURS[1] },
            amount("Turn", [0.0, 360.0], 90.0, "°"),
            WIDE,
            HIGH,
        ],
    },
    Spec {
        kind: Kind::Pattern,
        label: "Pattern",
        glyph: "patterns",
        used_for: NodeUse::Picture,
        tip: "Checks, dots, stripes or a grid in two colours",
        wants: "This draws by itself",
        takes: &[],
        gives: PICTURE_OUT,
        sets: &[
            choice("Pattern", &["Checker", "Dots", "Stripes", "Diagonal stripes", "Grid"]),
            Set::Colour { name: "Marks", start: TWO_COLOURS[0] },
            Set::Colour { name: "Between", start: TWO_COLOURS[1] },
            tick("Clear between", false),
            amount("Size", [1.0, 512.0], 32.0, " px"),
            WIDE,
            HIGH,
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
    Spec {
        kind: Kind::Variations,
        label: "Variations",
        glyph: "rows",
        used_for: NodeUse::Logic,
        tip: "Names the variations of a design, such as Day and Night, and says which one shows. Wire it to Switch and If nodes, then change them all here",
        wants: "Pick a variation",
        takes: &[],
        gives: &VARIATIONS_OUT,
        sets: &[choice("The variation that shows", &[]), Set::Words { name: "Names, with commas between" }],
    },
    Spec {
        kind: Kind::IfPicture,
        label: "If, for pictures",
        glyph: "fork",
        used_for: NodeUse::Logic,
        tip: "One picture when it is yes, another when it is no. With nothing at the other dot it gives a clear picture, so a part can be left out",
        wants: "Join a picture",
        takes: &[one("Then", &[Picture]), one("Otherwise", &[Picture])],
        gives: PICTURE_OUT,
        sets: &[YES],
    },
    Spec {
        kind: Kind::IfMask,
        label: "If, for masks",
        glyph: "fork",
        used_for: NodeUse::Logic,
        tip: "One mask when it is yes, another when it is no. With nothing at the other dot it gives an empty mask",
        wants: "Join a mask",
        takes: &[one("Then", &[Mask]), one("Otherwise", &[Mask])],
        gives: MASK_OUT,
        sets: &[YES],
    },
    Spec {
        kind: Kind::IfColour,
        label: "If, for colours",
        glyph: "fork",
        used_for: NodeUse::Logic,
        tip: "One colour when it is yes, another when it is no. Whole palettes can be wired in too",
        wants: "Pick two colours",
        takes: &[],
        gives: &[gives("Palette", Colours)],
        sets: &[YES, Set::Colour { name: "Then", start: [214, 74, 62] }, Set::Colour { name: "Otherwise", start: [70, 110, 200] }],
    },
    Spec {
        kind: Kind::IfNumber,
        label: "If, for numbers",
        glyph: "fork",
        used_for: NodeUse::Logic,
        tip: "One number when it is yes, another when it is no",
        wants: "Type two numbers",
        takes: &[],
        gives: NUMBER_OUT,
        sets: &[YES, count("Then", 1.0), count("Otherwise", 0.0)],
    },
    Spec {
        kind: Kind::YesNo,
        label: "Yes or no",
        glyph: "checkbox",
        used_for: NodeUse::Logic,
        tip: "One tick for many nodes: wire it to If nodes and to the ticks of others",
        wants: "Tick it",
        takes: &[],
        gives: TRUTH_OUT,
        sets: &[YES],
    },
    Spec {
        kind: Kind::Logic,
        label: "And, or, not",
        glyph: "trigger",
        used_for: NodeUse::Logic,
        tip: "One yes or no from several: when all are yes, when any is, or when none is",
        wants: "Join a yes or no",
        takes: &[many("Yes or no", &[Truth])],
        gives: TRUTH_OUT,
        sets: &[choice("When it says yes", RULES)],
    },
    Spec {
        kind: Kind::CompareNumbers,
        label: "Compare numbers",
        glyph: "condition",
        used_for: NodeUse::Logic,
        tip: "Whether a number is the same as another, more or less",
        wants: "Type two numbers",
        takes: &[],
        gives: TRUTH_OUT,
        sets: &[choice("What it asks", ASKS), count("A", 0.0), count("B", 0.0)],
    },
    Spec {
        kind: Kind::Number,
        label: "Number",
        glyph: "variable",
        used_for: NodeUse::Logic,
        tip: "One number for many nodes: wire it to their sliders",
        wants: "Type a number",
        takes: &[],
        gives: NUMBER_OUT,
        sets: &[count("Number", 1.0)],
    },
    Spec {
        kind: Kind::Maths,
        label: "Maths",
        glyph: "plus",
        used_for: NodeUse::Logic,
        tip: "Adds, multiplies, rounds and more. A and B can be typed or wired",
        wants: "Type two numbers",
        takes: &[],
        gives: NUMBER_OUT,
        sets: &[choice("What it works out", SUMS), count("A", 1.0), count("B", 1.0)],
    },
    Spec {
        kind: Kind::Random,
        label: "Random number",
        glyph: "dice",
        used_for: NodeUse::Logic,
        tip: "A number by chance that stays the same until its variation is changed",
        wants: "Type two numbers",
        takes: &[],
        gives: NUMBER_OUT,
        sets: &[count("From", 1.0), count("To", 10.0), amount("Variation", [1.0, 100.0], 1.0, ""), tick("Whole numbers", true)],
    },
    Spec {
        kind: Kind::Measure,
        label: "Measure picture",
        glyph: "measure",
        used_for: NodeUse::Logic,
        tip: "The width and height of a picture, how light it is and how much of it is painted, as numbers for other nodes",
        wants: "Join a picture",
        takes: PICTURE_IN,
        gives: &[gives("Width", Number), gives("Height", Number), gives("Light, %", Number), gives("Painted, %", Number)],
        sets: &[],
    },
];

impl Kind {
    #[cfg(test)]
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
    /// Its first setting says what it is, so each choice has a name and a row in the menu of its own.
    pub(super) fn named_by_choice(self) -> bool {
        matches!(self, Kind::Generate | Kind::Recolour | Kind::Check)
    }
    /// The dots on the side a wire comes in, from the top.
    pub fn takes(self) -> &'static [Takes] {
        self.spec().takes
    }
    /// What a wire must bring to set setting `n`; empty for one that only its control sets.
    pub fn set_takes(self, n: usize) -> &'static [Carries] {
        let Some(set) = self.spec().sets.get(n) else { return &[] };
        let fixed = match self {
            // These are what the file is, or a value of their own.
            Kind::File | Kind::Booklet | Kind::YesNo | Kind::Number => true,
            // The board reads these without the wires: which colours are kept, and how many dots there are.
            Kind::Palette | Kind::Split => true,
            // The first setting is what the node is called.
            _ => n == 0 && self.named_by_choice(),
        };
        if fixed { &[] } else { set.takes() }
    }
    /// Whether the dot of setting `n` shows without a wire. Those of other nodes come up while a wire that fits is pulled.
    pub fn set_shows(self, n: usize) -> bool {
        let choice = matches!(self.spec().sets.get(n), Some(Set::Choice { .. }));
        !self.set_takes(n).is_empty() && (self == Kind::Switch || (self.spec().used_for == NodeUse::Logic && !choice))
    }
    /// What the dot `into` takes, and whether it takes many wires.
    pub fn takes_at(self, into: Dot) -> (&'static [Carries], bool) {
        match into.setting() {
            Some(n) => (self.set_takes(n), false),
            None => into.place().and_then(|p| self.takes().get(p)).map_or((&[], false), |t| (t.what, t.many)),
        }
    }
    /// Every dot a wire can go into: what it takes, and whether it takes many. A wire that names none goes to the first that
    /// fits, so the settings come last, and of them the choices: a number dropped on Maths is its A, not what it works out.
    pub fn ways_in(self) -> impl Iterator<Item = (Dot, &'static [Carries], bool)> {
        let mut order: Vec<usize> = (0..self.spec().sets.len()).collect();
        order.sort_by_key(|n| matches!(self.spec().sets[*n], Set::Choice { .. }));
        let sets = order.into_iter().map(move |n| (Dot::Set(n as u8), self.set_takes(n), false));
        self.takes().iter().enumerate().map(|(n, t)| (t.dot(n), t.what, t.many)).chain(sets.filter(|s| !s.1.is_empty()))
    }
    /// Whether the menu of a wire that brings one of `passes` offers it: by a dot that is there to see.
    pub fn is_for(self, passes: &[Carries]) -> bool {
        let seen = |dot: Dot| dot.setting().is_none_or(|n| self.set_shows(n));
        self.ways_in().any(|(dot, what, _)| seen(dot) && what.iter().any(|w| passes.contains(w)))
    }
    /// The dots on the side a wire goes out, from the top. A Layers node has those of its canvas's layers instead
    /// (`Paint::layer_dots`).
    pub fn gives(self) -> &'static [Gives] {
        self.spec().gives
    }
}
