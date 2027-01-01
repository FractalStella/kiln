//! A correction as it is in a file: its kind, and only the settings of that kind.

use kiln_base::colour::{rgb_hex, rgba_hex};
use kiln_base::gradient::Stop;
use kiln_layers::correction::{Correction, Level};
use kiln_nodes::fields::{exact, read_colour, read_pixel, thin};
use serde_json::{Map, Value, json};

use crate::fields::{Fields, of_correction};

/// The names of the channels, in the order of `Correction`.
const CHANNELS: [&str; 4] = ["all", "red", "green", "blue"];
const TONES: [&str; 3] = ["shadows", "middle", "highlights"];
const HUES: [&str; 6] = ["reds", "yellows", "greens", "cyans", "blues", "magentas"];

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
    thin(of_correction(correction.key()).unwrap_or_default(), &mut fields);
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
