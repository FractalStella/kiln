//! The fields of a drawing: what each can hold, and what it is at the start. Saving, opening and merging all use these lists.
//! Some are for what Paint does not show yet: they are checked, and saved again as they were.

use kiln_base::blend::Blend;
use kiln_layers::correction::Correction;
use kiln_layers::effects::Effects;
use kiln_layers::fill::Pattern;
use kiln_layers::machines::MACHINES;
use kiln_layers::wiggle::Wiggle;
use kiln_nodes::fields::{Choice, Field, Holds, Start, Wrong, check};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// The most pixels a canvas has across or down.
pub const MOST_SIDE: i64 = 8192;
/// The farthest a place can be. Files hold whole numbers and amounts, and both can hold this exactly.
const FAR: f64 = i32::MAX as f64;
/// The widest bleed or margin of a page, in millimetres.
const MOST_MM: f64 = 50.0;
/// As in `kiln_base::gradient`: a stop is from 0 to 1.
const PART: Holds = Holds::Amount(0.0, 1.0);
/// A value of a channel.
const BYTE: Holds = Holds::Amount(0.0, 255.0);
/// Most settings that go both ways.
const BOTH_WAYS: Holds = Holds::Amount(-100.0, 100.0);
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

/// A list of things that have a name in files and one for the user, as the choices of a field.
macro_rules! choices {
    ($all:expr, $row:ident => $key:expr, $name:expr) => {{
        const COUNT: usize = $all.len();
        const LIST: [Choice; COUNT] = {
            let mut list = [Choice { key: "", name: "" }; COUNT];
            let mut place = 0;
            while place < COUNT {
                let $row = &$all[place];
                list[place] = Choice { key: $key, name: $name };
                place += 1;
            }
            list
        };
        &LIST
    }};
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
];

const COLOUR: &[Field] = &[
    field("id", Holds::Id, Start::Needed),
    field("colour", Holds::Colour, Start::Needed),
    // How it looked at first. Without it, as it looks now.
    field("began", Holds::Colour, Start::None),
];

const GUIDES: &[Field] = &[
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
    // It is checked when it is read, with the list for its kind: see `of_correction`.
    field("correction", Holds::Other, Start::None),
    // Of a layer that a wire brings only. `from` is read by `kiln_nodes::save::read_from`.
    field("from", Holds::Other, Start::None),
    field("received", Holds::Item(RECEIVED), Start::None),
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

/// The fields of each kind of correction. None for a kind that this Kiln does not know.
pub fn of_correction(kind: &str) -> Option<&'static [Field]> {
    const LEVEL: &[Field] = &[
        field("black", BYTE, Start::Amount(0.0)),
        amount("middle", 0.1, 9.99, 1.0),
        field("white", BYTE, Start::Amount(255.0)),
        field("out_black", BYTE, Start::Amount(0.0)),
        field("out_white", BYTE, Start::Amount(255.0)),
    ];
    const LEVELS: Holds = Holds::Item(LEVEL);
    const CURVE: Holds = Holds::List(&Holds::Row(2, &BYTE));
    const STOP: &[Field] = &[field("at", PART, Start::Needed), field("colour", Holds::Pixel, Start::Needed)];
    const fn three(key: &'static str) -> Field {
        field(key, Holds::Row(3, &BOTH_WAYS), Start::Zeros(3))
    }
    const fn way(key: &'static str) -> Field {
        field(key, BOTH_WAYS, Start::Amount(0.0))
    }
    Some(match kind {
        "levels" => {
            const {
                &[
                    field("all", LEVELS, Start::None),
                    field("red", LEVELS, Start::None),
                    field("green", LEVELS, Start::None),
                    field("blue", LEVELS, Start::None),
                ]
            }
        }
        "curves" => {
            const {
                &[
                    field("all", CURVE, Start::None),
                    field("red", CURVE, Start::None),
                    field("green", CURVE, Start::None),
                    field("blue", CURVE, Start::None),
                ]
            }
        }
        "hue" => const { &[amount("turn", -360.0, 360.0, 0.0), way("vivid"), way("bright"), way("contrast"), tick("one_hue")] },
        "balance" => {
            const { &[three("shadows"), three("middle"), three("highlights"), field("keep_light", Holds::YesNo, Start::YesNo(true))] }
        }
        "hue_mix" => const { &[three("reds"), three("yellows"), three("greens"), three("cyans"), three("blues"), three("magentas")] },
        "split_tone" => {
            const {
                &[
                    field("shadows", Holds::Colour, Start::Needed),
                    field("highlights", Holds::Colour, Start::Needed),
                    amount("shadow_strength", 0.0, 100.0, 40.0),
                    amount("highlight_strength", 0.0, 100.0, 40.0),
                ]
            }
        }
        "gradient_map" => const { &[field("stops", Holds::List(&Holds::Item(STOP)), Start::Needed)] },
        "threshold" => const { &[field("level", BYTE, Start::Amount(128.0))] },
        "posterize" => const { &[whole("steps", 2, 256, 4)] },
        "invert" => const { &[] },
        _ => return None,
    })
}

const _: () = assert!(Correction::KINDS.len() == 10, "a new kind of correction has its fields in of_correction");

/// The fields of an item, checked, to take out one by one. What is left in the end is for a later step, or of a newer Kiln.
pub struct Fields<'a> {
    list: &'static [Field],
    item: Map<String, Value>,
    at: String,
    wrongs: &'a mut Vec<Wrong>,
}

impl<'a> Fields<'a> {
    /// Checks them. `at` is what the item is for the user, such as its name. Fails when the item cannot be used.
    pub fn new(list: &'static [Field], item: Value, at: &str, wrongs: &'a mut Vec<Wrong>) -> Result<Fields<'a>, String> {
        let Value::Object(mut item) = item else { return Err("it has no fields".into()) };
        check(list, &mut item, at, wrongs)?;
        Ok(Fields { list, item, at: at.into(), wrongs })
    }

    /// The value of a field, or what it is at the start.
    pub fn take<T: DeserializeOwned + Default>(&mut self, key: &str) -> T {
        let start = || self.list.iter().find(|field| field.key == key).and_then(|field| field.start.value()).unwrap_or_default();
        let value = self.item.shift_remove(key).unwrap_or_else(start);
        serde_json::from_value(value).unwrap_or_else(|why| {
            // The lists here and the types belong together, and a test compares them. Should they differ, nothing is hidden.
            self.wrong(format!("{key}: {why}"));
            T::default()
        })
    }

    /// Whether a field is there.
    pub fn has(&self, key: &str) -> bool {
        self.item.contains_key(key)
    }

    /// A field that is a word or a colour, read by `read`.
    pub fn read<T>(&mut self, key: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        self.take::<Option<String>>(key).and_then(|text| read(&text))
    }

    /// An item with fields of its own, when it is there. The list of fields says which.
    pub fn item(&mut self, key: &str) -> Option<Fields<'_>> {
        let Holds::Item(list) = self.list.iter().find(|field| field.key == key)?.holds else { return None };
        let item = self.item.shift_remove(key).filter(|item| !item.is_null())?;
        // It was checked with the item that it is in.
        Fields::new(list, item, &self.at, self.wrongs).ok()
    }

    /// Each item of a list, read by `read`.
    pub fn items<T>(&mut self, key: &str, mut read: impl FnMut(Fields) -> T) -> Vec<T> {
        let holds = self.list.iter().find(|field| field.key == key).map(|field| field.holds);
        let Some(Holds::List(Holds::Item(list))) = holds else { return vec![] };
        let mut made = vec![];
        for item in self.take::<Vec<Value>>(key) {
            made.extend(Fields::new(list, item, &self.at, self.wrongs).ok().map(&mut read));
        }
        made
    }

    pub fn wrong(&mut self, says: String) {
        self.wrongs.push(Wrong { at: self.at.clone(), says });
    }

    /// What was not taken, to save it again.
    pub fn rest(self) -> Map<String, Value> {
        self.item
    }

    /// For an item that has no room for what was not taken: the user is told that it goes.
    pub fn end(self) {
        for key in self.item.keys() {
            let says = format!("this Kiln does not know {key}, and loses it when it saves");
            self.wrongs.push(Wrong { at: self.at.clone(), says });
        }
    }
}
