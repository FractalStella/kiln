//! The fields of a drawing: what each can hold, and what it is at the start. Saving, opening and merging all use these lists.
//! Some are for what Paint does not show yet: they are checked, and saved again as they were.

use kiln_base::blend::Blend;
use kiln_layers::effects::Effects;
use kiln_layers::fill::Pattern;
use kiln_layers::flats::WIDTHS;
use kiln_layers::machines::MACHINES;
use kiln_layers::rulers;
use kiln_layers::symmetry::{self, COUNTS};
use kiln_layers::wiggle::Wiggle;
use kiln_nodes::choices;
use kiln_nodes::fields::{Choice, Field, Holds, Start};
use kiln_paint_nodes::saved::COLOUR;

/// The most pixels a canvas has across or down.
pub const MOST_SIDE: i64 = 8192;
/// The farthest a place can be. Files hold whole numbers and amounts, and both can hold this exactly.
const FAR: f64 = i32::MAX as f64;
/// The widest bleed or margin of a page, in millimetres.
const MOST_MM: f64 = 50.0;
const PLACE: Holds = Holds::Whole(i32::MIN as i64, i32::MAX as i64);
/// How wide or soft an effect is.
const REACH: Holds = Holds::Whole(0, Effects::MOST_SIZE as i64);

const fn field(key: &'static str, holds: Holds, start: Start) -> Field {
    Field { key, holds, start }
}

/// A tick that is off at the start.
const fn tick(key: &'static str) -> Field {
    field(key, Holds::YesNo, Start::YesNo(false))
}

const fn amount(key: &'static str, least: f64, most: f64, start: f64) -> Field {
    field(key, Holds::Amount(least, most), Start::Amount(start))
}

const fn whole(key: &'static str, least: i64, most: i64, start: i64) -> Field {
    field(key, Holds::Whole(least, most), Start::Whole(start))
}

const fn only(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

/// The drawing itself. Its canvases, nodes, comments and groups are read by `kiln_nodes`.
pub const DRAWING: &[Field] = &[
    field("main", Holds::Id, Start::None),
    field("palette", Holds::List(&Holds::Colour), Start::Empty),
    tick("right_to_left"),
    whole("grid_step", 1, MOST_SIDE, 32),
    amount("bleed_mm", 0.0, MOST_MM, 3.0),
    amount("margin_mm", 0.0, MOST_MM, 5.0),
    tick("hard_pixels"),
    field("paper", Holds::Item(PAPER), Start::None),
];

const PAPER: &[Field] =
    &[field("kind", Holds::Words, Start::Words("Paper")), amount("scale", 10.0, 400.0, 100.0), amount("depth", 0.0, 100.0, 60.0)];

/// What a canvas has besides the fields that `kiln_nodes` checks.
pub const CANVAS: &[Field] = &[
    field("size", Holds::Row(2, &Holds::Whole(1, MOST_SIDE)), Start::Needed),
    amount("dpi", 1.0, 10_000.0, 72.0),
    tick("linear"),
    field("role", Holds::Choice(ROLES), Start::Words("page")),
    field("blend", Holds::Choice(SPACES), Start::Words("linear")),
    // The layers are read one by one, so that one that is wrong does not take the others with it.
    field("layers", Holds::List(&Holds::Other), Start::Empty),
    field("frames", Holds::Id, Start::None),
    field("colours", Holds::Item(COLOURS), Start::None),
    field("guides", Holds::Item(GUIDES), Start::None),
    field("references", Holds::List(&Holds::Item(REFERENCE)), Start::Empty),
    field("animation", Holds::Item(ANIMATION), Start::None),
];

const ROLES: &[Choice] = &[only("page", "Page"), only("cover", "Cover"), only("double", "Double page"), only("back_cover", "Back cover")];
/// The names that `BlendSpace::key` gives.
const SPACES: &[Choice] = &[only("linear", "Real light"), only("gamma", "Screen values")];

/// Of a canvas with few colours.
pub const COLOURS: &[Field] = &[
    field("list", Holds::List(&Holds::Item(COLOUR)), Start::Empty),
    field("machine", Holds::Choice(choices!(MACHINES, machine => machine.key, machine.name)), Start::None),
    // Of a canvas that follows a palette. `kiln_nodes::save::read_from` reads it.
    field("from", Holds::Other, Start::None),
];

pub const GUIDES: &[Field] = &[
    field("upright", Holds::List(&Holds::Amount(-FAR, FAR)), Start::Empty),
    field("level", Holds::List(&Holds::Amount(-FAR, FAR)), Start::Empty),
];

const REFERENCE: &[Field] = &[
    field("id", Holds::Id, Start::Needed),
    field("name", Holds::Words, Start::Words("")),
    field("at", Holds::Row(2, &Holds::Amount(-FAR, FAR)), Start::Zeros(2)),
    field("width", Holds::Amount(1.0, FAR), Start::None),
];

const ANIMATION: &[Field] = &[
    field("kind", Holds::Choice(ANIMATIONS), Start::Needed),
    amount("speed", -FAR, FAR, 1.0),
    amount("strength", -FAR, FAR, 0.5),
    field("direction", Holds::Row(2, &PLACE), Start::None),
    whole("columns", 1, MOST_SIDE, 4),
    whole("rows", 1, MOST_SIDE, 4),
    amount("fps", 0.0, 1000.0, 8.0),
    whole("spin", i32::MIN as i64, i32::MAX as i64, 1),
];

const ANIMATIONS: &[Choice] = &[
    only("scroll", "Scroll"),
    only("water", "Water"),
    only("pulse", "Pulse"),
    only("flicker", "Flicker"),
    only("flipbook", "Flipbook"),
    only("spin", "Spin"),
    only("blink", "Blink"),
    only("breathe", "Breathe"),
];

/// What every layer has.
pub const LAYER: &[Field] = &[
    field("id", Holds::Id, Start::Needed),
    field("name", Holds::Words, Start::Words("")),
    // One that is not known is of a newer Kiln.
    field("kind", Holds::Words, Start::Needed),
    field("folder", Holds::Id, Start::None),
    field("shown", Holds::YesNo, Start::YesNo(true)),
    amount("opacity", 0.0, 1.0, 1.0),
    field("mode", Holds::Choice(choices!(Blend::ALL, row => row.1, row.2)), Start::Words("normal")),
    field("tint", Holds::Colour, Start::None),
    tick("clipped"),
    tick("keep_alpha"),
    tick("lock_pixels"),
    tick("lock_position"),
    tick("reference"),
    tick("has_dot"),
    tick("only_here"),
    field("time", Holds::Whole(1, i32::MAX as i64), Start::None),
    field("panel", Holds::Id, Start::None),
    field("mask", Holds::Item(MASK), Start::None),
    field("effects", Holds::Item(EFFECTS), Start::None),
    PLAIN,
    // Of a folder, a fill and a correction only.
    tick("isolated"),
    field("fill", Holds::Item(FILL), Start::None),
    // It is checked when it is read, with the list for its kind: see `kiln_paint_nodes::saved`.
    field("correction", Holds::Other, Start::None),
    // Of a layer that a wire brings only. `from` is read by `kiln_nodes::save::read_from`.
    field("from", Holds::Other, Start::None),
    field("received", Holds::Item(RECEIVED), Start::None),
    // Of a flats layer only.
    field("flats", Holds::Item(FLATS), Start::None),
    // Of a layer of rulers only.
    field("rulers", Holds::List(&Holds::Item(RULER)), Start::Empty),
    field("symmetry", Holds::Item(SYMMETRY), Start::None),
];

pub const FLATS: &[Field] = &[
    tick("below"),
    // Its picture does not show all of its strokes yet.
    tick("due"),
    field("scribbles", Holds::List(&Holds::Item(SCRIBBLE)), Start::Empty),
];

pub const SCRIBBLE: &[Field] = &[
    // Without one, nothing is filled there.
    field("ink", Holds::Colour, Start::None),
    field("width", Holds::Amount(*WIDTHS.start() as f64, *WIDTHS.end() as f64), Start::Needed),
    field("points", Holds::List(&Holds::Row(2, &Holds::Amount(-FAR, FAR))), Start::Needed),
];

pub const RULER: &[Field] = &[
    field("kind", Holds::Choice(choices!(rulers::Kind::ALL, row => row.1, row.1)), Start::Needed),
    field("points", Holds::List(&Holds::Row(2, &Holds::Amount(-FAR, FAR))), Start::Needed),
];

pub const SYMMETRY: &[Field] = &[
    field("kind", Holds::Choice(choices!(symmetry::Kind::ALL, row => row.1, row.2)), Start::Words("mirror")),
    tick("across"),
    tick("down"),
    whole("count", *COUNTS.start() as i64, *COUNTS.end() as i64, 6),
    amount("angle", -180.0, 180.0, 0.0),
    // Without one, the middle of the canvas.
    field("middle", Holds::Row(2, &Holds::Amount(0.0, 1.0)), Start::None),
];

/// Where a picture lies that a wire brings.
pub const RECEIVED: &[Field] = &[
    // Of the picture that the corners are for. Zeros as long as none came.
    field("size", Holds::Row(2, &Holds::Whole(0, MOST_SIDE)), Start::Needed),
    field("corners", Holds::Row(4, &Holds::Row(2, &Holds::Amount(-FAR, FAR))), Start::Needed),
    field("smooth", Holds::YesNo, Start::YesNo(true)),
];

/// A layer or a mask that is this everywhere has no picture.
const PLAIN: Field = field("plain", Holds::Pixel, Start::None);

pub const MASK: &[Field] = &[field("on", Holds::YesNo, Start::YesNo(true)), PLAIN];

pub const EFFECTS: &[Field] = &[
    field("outlines", Holds::List(&Holds::Item(OUTLINE)), Start::Empty),
    field("shadow", Holds::Item(SHADOW), Start::None),
    field("glow", Holds::Item(GLOW), Start::None),
    field("wiggle", Holds::Item(WIGGLE), Start::None),
];

/// Everything of an effect is written, also what is as usual: the usual outline can become another one.
const OUTLINE: &[Field] = &[field("colour", Holds::Pixel, Start::Needed), field("size", REACH, Start::Needed)];

const SHADOW: &[Field] = &[
    field("colour", Holds::Pixel, Start::Needed),
    field("moved", Holds::Row(2, &Holds::Whole(-(Effects::MOST_MOVED as i64), Effects::MOST_MOVED as i64)), Start::Needed),
    field("blur", REACH, Start::Needed),
];

const GLOW: &[Field] = &[field("colour", Holds::Pixel, Start::Needed), field("size", REACH, Start::Needed)];

const WIGGLE: &[Field] = &[
    field("amount", Holds::Whole(0, Wiggle::MOST as i64), Start::Needed),
    field("size", Holds::Whole(*Wiggle::SIZES.start() as i64, *Wiggle::SIZES.end() as i64), Start::Needed),
];

pub const FILL: &[Field] = &[
    field("pattern", Holds::Choice(choices!(Pattern::ALL, row => row.1, row.2)), Start::Words("solid")),
    field("ink", Holds::Pixel, Start::Pixel([0, 0, 0, 255])),
    field("paper", Holds::Pixel, Start::Pixel([0; 4])),
    whole("cell", 1, MOST_SIDE, 16),
    field("at", Holds::Row(2, &PLACE), Start::Zeros(2)),
];
