//! Nodes that only show something: a picture in a way that brings out its mistakes, and what can be said of it. They work on a
//! smaller copy of a large picture, as nobody sees more of it there.

use std::sync::Arc;

use kiln_base::colour::main_shares;
use kiln_filters::Picture as Rows;
use kiln_filters::looks::{Blind, Look, as_colour_blind, closeness, count, look, tone_shares};
use kiln_layers::Pixels;
use kiln_nodes::fields::Choice;
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Kind, Offer, Takes, choice};

use crate::combine::second;
use crate::forms::Picture;
use crate::palette::{looked_at, smaller};
use crate::told::{Compared, Facts, Info, Match, Matches, Toned};
use crate::{Made, PICTURE_DOT, TAKES_PICTURE, from_rows, offer, picture_in};

const AFTER: &str = "after";
/// How many colours of each picture are compared.
const COMPARED: usize = 6;

/// A way to look at a picture. They can be turned into each other.
const fn view(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str) -> Kind {
    Kind {
        key,
        name,
        icon,
        tip,
        wants: "Join a picture",
        family: "view",
        takes: &[TAKES_PICTURE],
        gives: &[],
        gives_by: None,
        settings: &[],
        run: viewed,
    }
}

const TONES: &str = "view_tones";
const MIRROR: &str = "view_mirror";
const BLUR: &str = "view_blur";
const SILHOUETTE: &str = "view_silhouette";
const SATURATION: &str = "view_saturation";

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "before_after",
        name: "Before and after",
        icon: "Columns",
        tip: "Two pictures in one place, with a line to drag between them",
        wants: "Join two pictures",
        takes: &[Takes { name: "Before", ..TAKES_PICTURE }, Takes { key: AFTER, name: "After", ..TAKES_PICTURE }],
        family: "",
        run: before_after,
        ..view("", "", "", "")
    },
    view("view_values", "Value check", "Eye", "How light each colour looks, in greys"),
    view(TONES, "Three-tone check", "Rows", "How much of the picture is dark, middle and light"),
    view(MIRROR, "Mirror check", "Mirror", "The picture the other way round, to find its mistakes with fresh eyes"),
    view(BLUR, "Blur check", "Fog", "The picture as through half-closed eyes: does it still read?"),
    view(SILHOUETTE, "Silhouette check", "Silhouette", "The shape in black: is it clear?"),
    view(SATURATION, "Saturation check", "Saturation", "Where the colours are strongest, strong ones light"),
    Kind {
        family: "",
        settings: &[choice(
            "blind",
            "Which colours are hard to tell apart",
            &[
                Choice { key: "red_green", name: "Red and green" },
                Choice { key: "red_green_dark", name: "Red and green, darker reds" },
                Choice { key: "blue_yellow", name: "Blue and yellow" },
            ],
            "red_green",
        )],
        run: colour_blind,
        ..view("colour_blind", "Colour-blind check", "ColourBlind", "How the picture looks to people who tell some colours apart badly")
    },
    Kind {
        family: "",
        run: info,
        ..view("picture_info", "Picture info", "Info", "Size in pixels and in print, number of colours and how much is see-through")
    },
    Kind {
        wants: "Join two pictures or more",
        family: "",
        takes: &[Takes { many: true, ..TAKES_PICTURE }],
        run: compare_colours,
        ..view("compare_colours", "Compare colours", "Chart", "How close the colours of each picture are to the first one's")
    },
];

pub(crate) const OFFERS: &[Offer] = &[
    offer("before_after", "Two pictures with a line to drag", "compare split viewer difference"),
    offer("view_values", "How light each colour looks", "values greyscale black and white luminance viewer check view"),
    offer(TONES, "How much dark, middle and light", "values notan three tones viewer check view"),
    offer(MIRROR, "Find mistakes with fresh eyes", "flip mirrored viewer check view"),
    offer(BLUR, "Squint: does it still read?", "squint blurred viewer check view"),
    offer(SILHOUETTE, "Is the shape clear in black?", "shape outline readability viewer check view"),
    offer(SATURATION, "Where the colour is strongest", "chroma vivid viewer check view"),
    offer("colour_blind", "See it as colour-blind people do", "colour blindness deuteranopia protanopia tritanopia accessibility"),
    offer("picture_info", "Size, print size and colours", "information dimensions resolution dpi count power of two"),
    offer("compare_colours", "How alike the colours of pages are", "colour match consistency"),
];

/// What a node gives that only shows something.
fn shows(thing: impl Thing) -> Made {
    Ok(vec![Some(Arc::new(thing))])
}

/// The smaller copy that is looked at.
fn small(pixels: &Pixels) -> Rows {
    let (size, pixels) = smaller(pixels);
    Rows { size: size.map(|side| side as usize), pixels, at: [0; 2], whole: None }
}

fn before_after(asked: &Asked) -> Made {
    let (Some(before), Some(after)) = (picture_in(asked), second(asked, AFTER)) else { return Ok(vec![None]) };
    shows(Compared { before: before.clone(), after: after.clone() })
}

fn viewed(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = small(pixels);
    let by = match asked.kind.key {
        TONES => Look::Tones,
        MIRROR => Look::Mirrored,
        BLUR => Look::Blurred,
        SILHOUETTE => Look::Silhouette,
        SATURATION => Look::Saturation,
        _ => Look::Grey,
    };
    if by == Look::Silhouette && rows.pixels.iter().all(|pixel| pixel[3] == u8::MAX) {
        return shows(Facts(vec!["Nothing here is see-through".into(), "Join a picture with a see-through background".into()]));
    }
    look(&mut rows, by);
    let picture = from_rows(&rows)?;
    if by == Look::Tones { shows(Toned { shares: tone_shares(&rows), picture }) } else { shows(Picture(picture)) }
}

fn colour_blind(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = small(pixels);
    let blind = match asked.choice("blind").as_str() {
        "red_green_dark" => Blind::RedGreenDark,
        "blue_yellow" => Blind::BlueYellow,
        _ => Blind::RedGreen,
    };
    as_colour_blind(&mut rows, blind);
    shows(Picture(from_rows(&rows)?))
}

fn info(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let (colours, clear) = count(&pixels.read(pixels.area()));
    shows(Info { size: pixels.size(), colours, clear })
}

fn compare_colours(asked: &Asked) -> Made {
    let pictures = asked.inputs(PICTURE_DOT).filter_map(is::<Picture>);
    let all: Vec<_> = pictures.map(|picture| main_shares(looked_at(&picture.0).as_flattened(), COMPARED)).collect();
    let [first, _, ..] = &all[..] else { return shows(Facts(vec!["Join another picture".into()])) };
    let first = first.clone();
    shows(Matches(all.into_iter().map(|colours| Match { close: closeness(&first, &colours), colours }).collect()))
}
