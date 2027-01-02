//! What nodes and canvases save in the same way: a correction, which is its kind and only the settings of that kind, and the
//! colours of a palette.

use kiln_base::colour::{rgb_hex, rgba_hex};
use kiln_base::gradient::Stop;
use kiln_layers::correction::{Correction, Level};
use kiln_layers::few::Own;
use kiln_nodes::fields::{Field, Fields, Holds, Start, Wrong, exact, read_colour, read_pixel, thin};
use kiln_nodes::id::Id;
use serde_json::{Map, Value, json};

/// The names of the channels, in the order of `Correction`.
const CHANNELS: [&str; 4] = ["all", "red", "green", "blue"];
const TONES: [&str; 3] = ["shadows", "middle", "highlights"];
const HUES: [&str; 6] = ["reds", "yellows", "greens", "cyans", "blues", "magentas"];

/// A value of a channel.
const BYTE: Holds = Holds::Amount(0.0, 255.0);
/// Most settings that go both ways.
const BOTH_WAYS: Holds = Holds::Amount(-100.0, 100.0);
const LEVEL: &[Field] = &[
    field("black", BYTE, Start::Amount(0.0)),
    amount("middle", 0.1, 9.99, 1.0),
    field("white", BYTE, Start::Amount(255.0)),
    field("out_black", BYTE, Start::Amount(0.0)),
    field("out_white", BYTE, Start::Amount(255.0)),
];
const ONE_LEVEL: Holds = Holds::Item(LEVEL);
const CURVE: Holds = Holds::List(&Holds::Row(2, &BYTE));
/// As in `kiln_base::gradient`: a stop is from 0 to 1.
const STOP: &[Field] = &[field("at", Holds::Amount(0.0, 1.0), Start::Needed), field("colour", Holds::Pixel, Start::Needed)];

pub(crate) const LEVELS: &[Field] = &[
    field("all", ONE_LEVEL, Start::None),
    field("red", ONE_LEVEL, Start::None),
    field("green", ONE_LEVEL, Start::None),
    field("blue", ONE_LEVEL, Start::None),
];
pub(crate) const CURVES: &[Field] = &[
    field("all", CURVE, Start::None),
    field("red", CURVE, Start::None),
    field("green", CURVE, Start::None),
    field("blue", CURVE, Start::None),
];
const HUE: &[Field] = &[
    amount("turn", -360.0, 360.0, 0.0),
    amount("vivid", -100.0, 100.0, 0.0),
    amount("bright", -100.0, 100.0, 0.0),
    amount("contrast", -100.0, 100.0, 0.0),
    field("one_hue", Holds::YesNo, Start::YesNo(false)),
];
pub(crate) const BALANCE: &[Field] =
    &[three("shadows"), three("middle"), three("highlights"), field("keep_light", Holds::YesNo, Start::YesNo(true))];
pub(crate) const HUE_MIX: &[Field] = &[three("reds"), three("yellows"), three("greens"), three("cyans"), three("blues"), three("magentas")];
const SPLIT_TONE: &[Field] = &[
    field("shadows", Holds::Colour, Start::Needed),
    field("highlights", Holds::Colour, Start::Needed),
    amount("shadow_strength", 0.0, 100.0, 40.0),
    amount("highlight_strength", 0.0, 100.0, 40.0),
];
pub(crate) const GRADIENT_MAP: &[Field] = &[field("stops", Holds::List(&Holds::Item(STOP)), Start::Needed)];
const THRESHOLD: &[Field] = &[field("level", BYTE, Start::Amount(128.0))];
const POSTERIZE: &[Field] = &[field("steps", Holds::Whole(2, 256), Start::Whole(4))];

const fn field(key: &'static str, holds: Holds, start: Start) -> Field {
    Field { key, holds, start }
}
const fn amount(key: &'static str, least: f64, most: f64, start: f64) -> Field {
    field(key, Holds::Amount(least, most), Start::Amount(start))
}
const fn three(key: &'static str) -> Field {
    field(key, Holds::Row(3, &BOTH_WAYS), Start::Zeros(3))
}

/// The fields of each kind of correction. None for a kind that this Kiln does not know.
pub fn fields_of(kind: &str) -> Option<&'static [Field]> {
    Some(match kind {
        "levels" => LEVELS,
        "curves" => CURVES,
        "hue" => HUE,
        "balance" => BALANCE,
        "hue_mix" => HUE_MIX,
        "split_tone" => SPLIT_TONE,
        "gradient_map" => GRADIENT_MAP,
        "threshold" => THRESHOLD,
        "posterize" => POSTERIZE,
        "invert" => &[],
        _ => return None,
    })
}

const _: () = assert!(Correction::KINDS.len() == 10, "a new kind of correction has its fields in fields_of");

/// Numbers as short as they can be written.
fn numbers(list: &[f32]) -> Value {
    list.iter().map(|v| exact(*v)).collect()
}

/// The fields of a correction, without those that are as at the start.
pub fn write(correction: &Correction) -> Map<String, Value> {
    let named = |keys: &[&str], values: Vec<Value>| -> Value {
        keys.iter().map(|key| (*key).to_string()).zip(values).collect::<Map<_, _>>().into()
    };
    let fields = match correction {
        Correction::Levels(levels) => named(&CHANNELS, levels.iter().map(write_level).collect()),
        Correction::Curves(curves) => {
            let curve = |curve: &Vec<[f32; 2]>| curve.iter().map(|point| numbers(point)).collect();
            named(&CHANNELS, curves.iter().map(curve).collect())
        }
        Correction::Hue { hue, vivid, bright, contrast, one_hue } => json!({
            "turn": exact(*hue), "vivid": exact(*vivid), "bright": exact(*bright), "contrast": exact(*contrast), "one_hue": one_hue
        }),
        Correction::Balance { push, keep_light } => {
            let mut fields = named(&TONES, push.iter().map(|tone| numbers(tone)).collect());
            fields["keep_light"] = (*keep_light).into();
            fields
        }
        Correction::HueMix(six) => named(&HUES, six.iter().map(|hue| numbers(hue)).collect()),
        Correction::SplitTone { colours, strength } => json!({
            "shadows": rgb_hex(colours[0]), "highlights": rgb_hex(colours[1]),
            "shadow_strength": exact(strength[0]), "highlight_strength": exact(strength[1])
        }),
        Correction::GradientMap(stops) => {
            let stops: Value = stops.iter().map(|stop| json!({ "at": exact(stop.at), "colour": rgba_hex(stop.colour) })).collect();
            json!({ "stops": stops })
        }
        Correction::Threshold(level) => json!({ "level": exact(*level) }),
        Correction::Posterize(steps) => json!({ "steps": steps }),
        Correction::Invert => json!({}),
    };
    let Value::Object(mut fields) = fields else { unreachable!("every kind has fields") };
    thin(fields_of(correction.key()).unwrap_or_default(), &mut fields);
    let usual = Correction::new(correction.key()).filter(|_| matches!(correction, Correction::Levels(_) | Correction::Curves(_)));
    match (correction, usual) {
        // A channel that changes nothing is left out.
        (Correction::Levels(own), Some(Correction::Levels(usual))) => drop_same(&mut fields, own, &usual),
        (Correction::Curves(own), Some(Correction::Curves(usual))) => drop_same(&mut fields, own, &usual),
        _ => {}
    }
    fields
}

/// Takes the channels out that are as at the start.
fn drop_same<T: PartialEq>(fields: &mut Map<String, Value>, own: &[T; 4], usual: &[T; 4]) {
    for (key, (own, usual)) in CHANNELS.iter().zip(own.iter().zip(usual)) {
        if own == usual {
            fields.shift_remove(*key);
        }
    }
}

/// All of a level: one that differs in something has its own line for everything.
fn write_level(level: &Level) -> Value {
    let Level { black, middle, white, out_black, out_white } = *level;
    json!({
        "black": exact(black), "middle": exact(middle), "white": exact(white),
        "out_black": exact(out_black), "out_white": exact(out_white)
    })
}

/// Reads the settings of a correction of this kind, which were checked. None for a kind that this Kiln does not know.
pub fn read(kind: &str, fields: &mut Fields) -> Option<Correction> {
    Some(match Correction::new(kind)? {
        Correction::Levels(mut levels) => {
            for (key, level) in CHANNELS.iter().zip(&mut levels) {
                let Some(mut own) = fields.item(key) else { continue };
                *level = Level {
                    black: own.take("black"),
                    middle: own.take("middle"),
                    white: own.take("white"),
                    out_black: own.take("out_black"),
                    out_white: own.take("out_white"),
                };
                own.end();
            }
            Correction::Levels(levels)
        }
        Correction::Curves(mut curves) => {
            for (key, curve) in CHANNELS.iter().zip(&mut curves) {
                if let Some(own) = fields.take(key) {
                    *curve = own;
                }
            }
            Correction::Curves(curves)
        }
        Correction::Hue { .. } => Correction::Hue {
            hue: fields.take("turn"),
            vivid: fields.take("vivid"),
            bright: fields.take("bright"),
            contrast: fields.take("contrast"),
            one_hue: fields.take("one_hue"),
        },
        Correction::Balance { .. } => {
            Correction::Balance { push: TONES.map(|key| fields.take(key)), keep_light: fields.take("keep_light") }
        }
        Correction::HueMix(_) => Correction::HueMix(HUES.map(|key| fields.take(key))),
        Correction::SplitTone { .. } => Correction::SplitTone {
            colours: ["shadows", "highlights"].map(|key| fields.read(key, read_colour).unwrap_or_default()),
            strength: ["shadow_strength", "highlight_strength"].map(|key| fields.take(key)),
        },
        Correction::GradientMap(_) => {
            let stop = |mut stop: Fields| {
                let read = Stop { at: stop.take("at"), colour: stop.read("colour", read_pixel).unwrap_or_default() };
                stop.end();
                read
            };
            Correction::GradientMap(fields.items("stops", stop))
        }
        Correction::Threshold(_) => Correction::Threshold(fields.take("level")),
        Correction::Posterize(_) => Correction::Posterize(fields.take("steps")),
        Correction::Invert => Correction::Invert,
    })
}

/// A correction of this kind with these settings; where one is missing it is as at the start. None for a kind that this Kiln
/// does not know.
pub fn with(kind: &str, settings: Map<String, Value>) -> Option<Correction> {
    let mut item = write(&Correction::new(kind)?);
    item.extend(settings.into_iter().filter(|(_, value)| !value.is_null()));
    // They were checked when they were set.
    let mut wrongs: Vec<Wrong> = vec![];
    let mut fields = Fields::new(fields_of(kind)?, item.into(), kind, &mut wrongs).ok()?;
    read(kind, &mut fields)
}

/// One of the colours of a palette, and of a canvas with few colours.
pub const COLOUR: &[Field] = &[
    field("id", Holds::Id, Start::Needed),
    field("colour", Holds::Colour, Start::Needed),
    // How it looked at first. Without it, as it looks now.
    field("began", Holds::Colour, Start::None),
];

/// The colours of a palette, as `COLOUR` says.
pub fn write_colour_list(list: &[Own]) -> Value {
    let own = |Own { id, colour, began }: &Own| match began == colour {
        true => json!({ "id": id, "colour": rgb_hex(*colour) }),
        false => json!({ "id": id, "colour": rgb_hex(*colour), "began": rgb_hex(*began) }),
    };
    list.iter().map(own).collect()
}

/// Reads one of them.
pub fn read_list_colour(mut item: Fields) -> Own {
    let colour = item.read("colour", read_colour).unwrap_or_default();
    let began = item.read("began", read_colour).unwrap_or(colour);
    // It was checked: an item without an id is not in the list.
    let own = Own { id: item.take::<Option<Id>>("id").unwrap_or_else(Id::random), colour, began };
    item.end();
    own
}
