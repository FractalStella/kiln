//! Nodes that make masks, change them and use them.

use std::sync::Arc;

use kiln_layers::{Pixel, Pixels};
use kiln_nodes::fields::Choice;
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Setting, Takes, amount, choice, colour, tick};

use crate::mask::{Join, MASK, Mask};
use crate::over::{MASK_DOT, mask_in, part};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, offer, picture_in, picture_made};

const ONE_PICTURE: &[Takes] = &[TAKES_PICTURE];
const TAKES: Takes = Takes { key: MASK_DOT, name: "Mask", forms: &[MASK], many: false, needed: true };
const GIVES: &[Gives] = &[gives(MASK_DOT, "Mask")];
const PERCENT: [f64; 2] = [0.0, 100.0];
/// The greys of the dark, the middle and the light part, where the three are shown at once.
const TONES: [u8; 3] = [40, 128, 225];
/// The dots of the channels, in the order of a pixel.
const CHANNELS: [&str; 4] = ["red", "green", "blue", "alpha"];
const INVERT: &str = "invert";

const fn gives(key: &'static str, name: &'static str) -> Gives {
    Gives { key, name, form: MASK }
}

/// One that makes a mask. Nothing is special about it: the nodes below say what differs.
const PLAIN: Kind = Kind {
    key: "",
    name: "",
    icon: "Mask",
    tip: "",
    wants: "Join a picture",
    family: "",
    takes: ONE_PICTURE,
    gives: GIVES,
    gives_first: None,
    settings: &[],
    run: by_shape,
};

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "mask_colour",
        name: "Mask by colour",
        icon: "Eyedropper",
        tip: "Where a picture has one colour",
        settings: &[
            colour("colour", "Colour", [214, 74, 62]),
            amount("reach", "Reach", PERCENT, 12.0, "%").tip("How different a colour can be and still count"),
            amount("soft", "Soften", PERCENT, 4.0, "%"),
        ],
        run: by_colour,
        ..PLAIN
    },
    Kind {
        key: "mask_light",
        name: "Mask by brightness",
        icon: "Light",
        tip: "The dark, middle and light parts of a picture as three masks",
        gives: &[gives("shadows", "Shadows"), gives("middle", "Middle"), gives("highlights", "Highlights")],
        settings: &[
            amount("shadows_to", "Shadows to", PERCENT, 33.0, "%"),
            amount("lights_from", "Highlights from", PERCENT, 66.0, "%"),
            amount("soft", "Soften", PERCENT, 20.0, "%"),
        ],
        run: by_light,
        ..PLAIN
    },
    Kind {
        key: "mask_shape",
        name: "Mask by shape",
        tip: "Where there is paint, and not where the picture is see-through",
        wants: "Join a picture with clear parts",
        settings: &[INSIDE_OUT],
        ..PLAIN
    },
    Kind {
        key: "mask_apply",
        name: "Apply mask",
        icon: "Clip",
        tip: "Only the part of a picture that the mask shows",
        wants: "Join a picture and a mask",
        takes: &[TAKES_PICTURE, TAKES],
        gives: &[GIVES_PICTURE],
        settings: &[INSIDE_OUT],
        run: apply,
        ..PLAIN
    },
    Kind {
        key: "mask_grow",
        name: "Grow or shrink mask",
        icon: "Grow",
        tip: "A mask made wider, tighter, softer or turned inside out",
        wants: "Join a mask",
        takes: &[TAKES],
        settings: &[
            amount("grow", "Grow", [-100.0, 100.0], 8.0, "px").tip("Below zero it shrinks"),
            amount("soft", "Soften", PERCENT, 0.0, "px"),
            INSIDE_OUT,
        ],
        run: grow,
        ..PLAIN
    },
    Kind {
        key: "mask_combine",
        name: "Combine masks",
        icon: "Merge",
        tip: "Several masks as one: added, taken away, or only where they overlap",
        wants: "Join two masks or more",
        takes: &[Takes { many: true, ..TAKES }],
        settings: &[choice(
            "how",
            "How they come together",
            &[
                Choice { key: "add", name: "Add" },
                Choice { key: "take_away", name: "Take away from the first" },
                Choice { key: "overlap", name: "Only the overlap" },
            ],
            "add",
        )],
        run: combine,
        ..PLAIN
    },
    Kind {
        key: "mask_fade",
        name: "Fade between masks",
        icon: "Blend",
        tip: "A smooth fade from one shape out to another, for soft shading",
        wants: "Join an inner and an outer mask",
        takes: &[Takes { key: "inner", name: "Inner", ..TAKES }, Takes { key: "outer", name: "Outer", ..TAKES }],
        settings: &[choice(
            "how",
            "How it fades",
            &[Choice { key: "curve", name: "Curve" }, Choice { key: "straight", name: "Straight" }],
            "curve",
        )],
        run: fade,
        ..PLAIN
    },
    Kind {
        key: "channels_split",
        name: "Split channels",
        icon: "Separate",
        tip: "The red, green, blue and alpha of a picture as four masks",
        gives: &[gives("red", "Red"), gives("green", "Green"), gives("blue", "Blue"), gives("alpha", "Alpha")],
        run: split,
        ..PLAIN
    },
    Kind {
        key: "channels_join",
        name: "Join channels",
        icon: "Layers",
        tip: "One picture from a mask for each of red, green, blue and alpha, as packed game textures are made",
        wants: "Join a mask",
        takes: &[channel("red", "Red"), channel("green", "Green"), channel("blue", "Blue"), channel("alpha", "Alpha")],
        gives: &[GIVES_PICTURE],
        run: join,
        ..PLAIN
    },
];

const INSIDE_OUT: Setting = tick(INVERT, "Inside out", false);

pub(crate) const OFFERS: &[Offer] = &[
    offer("mask_colour", "Where a picture has one colour", "colour to mask select colour range colour key chroma"),
    offer("mask_light", "Shadows, middle and highlights", "light to mask luminosity luma key split"),
    offer("mask_shape", "Where there is paint", "alpha transparency silhouette"),
    offer("mask_apply", "Show a picture only in the mask", "cut out clip set alpha stencil"),
    offer("mask_grow", "Wider, tighter, softer or inverted", "expand contract feather blur invert dilate erode"),
    offer("mask_combine", "Add, take away or overlap masks", "mask maths math add subtract intersect union"),
    offer("mask_fade", "Smooth fade between two shapes", "double edge mask fade between gradient soft shading"),
    offer("channels_split", "Red, green, blue and alpha apart", "separate rgb rgba colour"),
    offer("channels_join", "Four masks into one picture", "combine rgb rgba pack colour orm"),
];

/// None of the channels is needed, as each can be left out.
const fn channel(key: &'static str, name: &'static str) -> Takes {
    Takes { key, name, needed: false, ..TAKES }
}

fn thing(mask: Mask) -> Option<Arc<dyn Thing>> {
    Some(Arc::new(mask))
}

/// Gives a mask, turned inside out when the node is set so.
fn made(asked: &Asked, mask: Mask) -> Made {
    Ok(vec![thing(if asked.is_ticked(INVERT) { mask.inverted() } else { mask })])
}

fn by_colour(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    made(asked, Mask::of_colour(pixels, asked.colour("colour"), part(asked, "reach"), part(asked, "soft")))
}

fn by_light(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let all = Mask::of_light(pixels, ["shadows_to", "lights_from"].map(|key| part(asked, key)), part(asked, "soft"));
    // The three at once, each in a grey of its own.
    let grey = |n: usize| all.iter().zip(TONES).map(|(mask, tone)| f32::from(mask.values()[n]) / 255.0 * f32::from(tone)).sum::<f32>();
    let shown = Mask::new(pixels.size(), (0..all[0].values().len()).map(|n| grey(n).min(255.0) as u8).collect());
    Ok(all.into_iter().map(Some).chain([shown]).map(|mask| mask.and_then(thing)).collect())
}

fn by_shape(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    made(asked, Mask::of_shape(pixels))
}

fn apply(asked: &Asked) -> Made {
    let (Some(pixels), Some(mask)) = (picture_in(asked), mask_in(asked, MASK_DOT)) else { return Ok(vec![None]) };
    let mask = mask.fitted(pixels.size());
    let mut cut = pixels.clone();
    cut.change(pixels.area(), |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let shown = mask.at([x, y]);
                let shown = if asked.is_ticked(INVERT) { 255 - shown } else { shown };
                pixel[3] = (u16::from(pixel[3]) * u16::from(shown) / 255) as u8;
            }
        }
    });
    cut.tidy(pixels.area());
    picture_made(cut)
}

fn grow(asked: &Asked) -> Made {
    let Some(mask) = mask_in(asked, MASK_DOT) else { return Ok(vec![None]) };
    made(asked, mask.grown(asked.number("grow") as f32, asked.number("soft") as f32))
}

/// One after the other, in the order of the wires.
fn combine(asked: &Asked) -> Made {
    let how = match asked.choice("how").as_str() {
        "take_away" => Join::TakeAway,
        "overlap" => Join::Overlap,
        _ => Join::Add,
    };
    let masks = asked.inputs(MASK_DOT).filter_map(is::<Mask>).cloned();
    Ok(vec![masks.reduce(|all, mask| all.joined(&mask, how)).and_then(thing)])
}

fn fade(asked: &Asked) -> Made {
    let (Some(inner), Some(outer)) = (mask_in(asked, "inner"), mask_in(asked, "outer")) else { return Ok(vec![None]) };
    made(asked, inner.faded_to(outer, asked.choice("how") == "curve"))
}

/// Gives the four, and shows the picture itself.
fn split(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let whole = asked.inputs.iter().find(|(dot, _)| dot.key == crate::PICTURE_DOT).map(|(_, thing)| thing.clone());
    Ok((0..CHANNELS.len()).map(|channel| thing(Mask::of_channel(pixels, channel))).chain([whole]).collect())
}

/// As large as the first mask there is. A missing colour is black, and without alpha the picture is solid.
fn join(asked: &Asked) -> Made {
    let masks = CHANNELS.map(|key| mask_in(asked, key));
    let Some(size) = masks.iter().flatten().next().map(|mask| mask.size()) else { return Ok(vec![None]) };
    let masks = masks.map(|mask| mask.map(|mask| mask.fitted(size)));
    let missing: Pixel = [0, 0, 0, 255];
    let pixel = |n: usize| [0, 1, 2, 3].map(|channel| masks[channel].as_ref().map_or(missing[channel], |mask| mask.values()[n]));
    let rows: Vec<Pixel> = (0..size[0] as usize * size[1] as usize).map(pixel).collect();
    picture_made(Pixels::from_rows(size, &rows).ok_or("The masks are of another size")?)
}
