//! A node for each kind of correction. Wired to a canvas it is a correction layer there; with a picture it also gives that
//! picture, corrected.

use std::sync::Arc;

use kiln_layers::correction::Correction;
use kiln_nodes::board::Node;
use kiln_nodes::fields::{Field, Start};
use kiln_nodes::form::Thing;
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Setting, Takes, amount, colour, setting, tick, whole};

use crate::forms::{CORRECTION, Corrects, Picture};
use crate::over::{TAKES_MASK, masked};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, offer, picture_in, saved};

/// The mask is only for the picture: a correction layer has a mask of its own in its canvas.
const TAKES: &[Takes] = &[Takes { needed: false, ..TAKES_PICTURE }, Takes { name: "Mask for the picture", ..TAKES_MASK }];
/// The picture comes first: that is what a wire most often starts from.
const GIVES: &[Gives] = &[GIVES_PICTURE, Gives { key: "correction", name: "Correction", form: CORRECTION }];

/// Most settings that go both ways.
const BOTH_WAYS: [f64; 2] = [-100.0, 100.0];

const fn kind(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str, settings: &'static [Setting]) -> Kind {
    let wants = "Wire it to a canvas, or join a picture";
    Kind { key, name, icon, tip, wants, family: "correction", takes: TAKES, gives: GIVES, gives_first: None, settings, run }
}

/// Without one it goes from black to white.
const GRADIENT: Field = Field { start: Start::None, ..saved::GRADIENT_MAP[0] };

/// A field that the form for corrections draws.
const fn drawn(fields: &'static [Field], place: usize, name: &'static str) -> Setting {
    setting(fields[place], name)
}

/// The keys and the names are those of `Correction::KINDS`.
pub(crate) const KINDS: &[Kind] = &[
    kind(
        "levels",
        "Levels",
        "Chart",
        "Set the black point, the white point and the middle grey",
        &[
            drawn(saved::LEVELS, 0, "All"),
            drawn(saved::LEVELS, 1, "Red"),
            drawn(saved::LEVELS, 2, "Green"),
            drawn(saved::LEVELS, 3, "Blue"),
        ],
    ),
    kind(
        "curves",
        "Curves",
        "Curve",
        "Bend the tones: drag points on the curve, click to add one, right-click to take it away",
        &[
            drawn(saved::CURVES, 0, "All"),
            drawn(saved::CURVES, 1, "Red"),
            drawn(saved::CURVES, 2, "Green"),
            drawn(saved::CURVES, 3, "Blue"),
        ],
    ),
    kind(
        "hue",
        "Hue, saturation, brightness",
        "Sparkle",
        "Turn colours round the wheel, make them more or less vivid, lighter or darker",
        &[
            tick("one_hue", "Colourise", false)
                .tip("Every pixel takes the one hue and saturation, keeping how light it is (a tinted picture)"),
            amount("turn", "Hue", [-180.0, 180.0], 0.0, "°").tip("Turn every colour round the wheel, or the one hue it takes"),
            amount("vivid", "Saturation", BOTH_WAYS, 0.0, "").tip("How vivid the colours are"),
            amount("bright", "Brightness", BOTH_WAYS, 0.0, "").tip("Lighter or darker"),
            amount("contrast", "Contrast", BOTH_WAYS, 0.0, "").tip("Pull light and dark apart"),
        ],
    ),
    kind(
        "balance",
        "Colour balance",
        "Blend",
        "Push the shadows, middle tones and highlights towards a colour",
        &[
            drawn(saved::BALANCE, 0, "Shadows"),
            drawn(saved::BALANCE, 1, "Middle"),
            drawn(saved::BALANCE, 2, "Highlights"),
            tick("keep_light", "Preserve luminosity", true).tip("Keep each pixel as light as it was, so only its colour moves"),
        ],
    ),
    kind(
        "hue_mix",
        "Colour mixer",
        "PaintDots",
        "Turn, deepen or lighten the reds, yellows, greens and so on one by one",
        &[
            drawn(saved::HUE_MIX, 0, "Reds"),
            drawn(saved::HUE_MIX, 1, "Yellows"),
            drawn(saved::HUE_MIX, 2, "Greens"),
            drawn(saved::HUE_MIX, 3, "Cyans"),
            drawn(saved::HUE_MIX, 4, "Blues"),
            drawn(saved::HUE_MIX, 5, "Magentas"),
        ],
    ),
    kind(
        "split_tone",
        "Split toning",
        "Swap",
        "One colour into the shadows and another into the lights",
        &[
            colour("shadows", "Shadows", [40, 70, 140]),
            amount("shadow_strength", "In the shadows", [0.0, 100.0], 40.0, "%"),
            colour("highlights", "Lights", [250, 180, 90]),
            amount("highlight_strength", "In the lights", [0.0, 100.0], 40.0, "%"),
        ],
    ),
    kind(
        "gradient_map",
        "Gradient map",
        "EffectLayer",
        "Colour the picture by its lightness, from one colour to another",
        &[setting(GRADIENT, "Gradient")],
    ),
    kind(
        "threshold",
        "Threshold",
        "Mask",
        "Only black and white: lighter than the level turns white",
        &[amount("level", "Level", [1.0, 255.0], 128.0, "")],
    ),
    kind("posterize", "Posterise", "Layers", "Cut each channel to this many levels", &[whole("steps", "Levels", [2, 16], 4, "")]),
    kind("invert", "Invert colours", "Invert", "Swap every colour for its opposite", &[]),
];

pub(crate) const OFFERS: &[Offer] = &[
    offer("curves", "Lighten or darken along a curve", "tones contrast brightness"),
    offer("levels", "Set black, white and middle grey", "contrast brightness exposure gamma"),
    offer(
        "hue",
        "Shift colours, more vivid or grey",
        "contrast hsv hsl hsb desaturate black and white greyscale colourise colorize vibrance",
    ),
    offer("balance", "Tint shadows, middle, highlights", "grading temperature tint"),
    offer("hue_mix", "Change only the reds, blues, etc.", "selective colour hue correct hsl colour by hue"),
    offer("split_tone", "Tint shadows and highlights apart", "duotone grading toning"),
    offer("gradient_map", "Greys become a ramp of colours", "colour ramp gradient ramp duotone tint"),
    crate::palettes::MATCH,
    offer("posterize", "Only a few steps, like cel shading", "toon steps bands"),
    offer("threshold", "Only pure black and white", "binary one bit black and white"),
    offer("invert", "Each colour becomes its opposite", "negative"),
];

/// What a correction node does, as it is set. None for any other kind of node.
pub fn correction_of(kind: &Kind, node: &Node) -> Option<Correction> {
    let settings = kind.settings.iter().map(|setting| (setting.field.key.to_string(), kind.value(node, setting.field.key)));
    saved::with(kind.key, settings.collect())
}

fn run(asked: &Asked) -> Made {
    let correction = correction_of(asked.kind, &asked.node).ok_or("This Kiln does not know this correction")?;
    let map = correction.map();
    let corrected = picture_in(asked).map(|pixels| {
        let corrected = pixels.map(|[r, g, b, a]| {
            let [r, g, b] = map.at([r, g, b]);
            [r, g, b, a]
        });
        masked(asked, pixels, corrected)
    });
    let picture = corrected.map(|pixels| Arc::new(Picture(pixels)) as Arc<dyn Thing>);
    Ok(vec![picture, Some(Arc::new(Corrects(correction)))])
}
