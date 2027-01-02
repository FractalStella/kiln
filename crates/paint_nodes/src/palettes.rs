//! Nodes that find colours, and that give a picture other ones.

use std::collections::HashSet;
use std::sync::Arc;

use kiln_base::colour::main_shares;
use kiln_layers::Pixels;
use kiln_layers::few::Own;
use kiln_nodes::board::Node;
use kiln_nodes::fields::{Choice, Field, Fields, Holds, Start};
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Gives, GivesBy, Kind, Offer, Run, Setting, Takes, amount, choice, setting, whole};
use serde_json::json;

use crate::forms::{PICTURE, Picture};
use crate::mask::{MASK, Mask};
use crate::over::part;
use crate::palette::{PALETTE, Palette, looked_at, main_of, main_of_all, many_of};
use crate::recolour::{Mood, by_light, in_mood, nearest, swap};
use crate::saved::{COLOUR, read_list_colour, write_colour_list};
use crate::{GIVES_PICTURE, Made, PICTURE_DOT, TAKES_PICTURE, offer, picture_in, picture_made};

/// The key of the dots for a palette.
pub const PALETTE_DOT: &str = "palette";
/// The setting for the colours that the user changed in a node. Paint draws it, on the node's own colours.
pub const COLOURS: &str = "colours";
/// The kind that keeps the colours in that setting, and finds none while there are any.
pub const PALETTE_KIND: &str = "palette";

const TAKES_PALETTE: Takes = Takes { key: PALETTE_DOT, name: "Palette", forms: &[PALETTE], many: false, needed: false };
/// A picture stands for its main colours.
const TAKES_COLOURS: Takes = Takes { forms: &[PALETTE, PICTURE], needed: true, ..TAKES_PALETTE };
const GIVES: &[Gives] = &[GIVES_PALETTE];
const GIVES_PALETTE: Gives = Gives { key: PALETTE_DOT, name: "Palette", form: PALETTE };
const OWN: Setting = setting(Field { key: COLOURS, holds: Holds::List(&Holds::Item(COLOUR)), start: Start::Empty }, "Colours");

/// How many colours are taken from a picture that is joined in place of a palette, and shown of the picture itself to change.
const OTHERS: usize = 8;
/// How many colours of a picture are made lighter and darker.
const SHADED: usize = 6;
/// How far towards white, or below zero black, each step of a colour goes.
const STEPS: [f32; 5] = [0.6, 0.3, 0.0, -0.3, -0.6];
/// The most inks that a picture is split into: each has a dot.
const INKS: [i64; 2] = [2, 8];

/// How many colours a palette can have.
const COUNTS: &[Choice] = &[
    Choice { key: "4", name: "4 colours" },
    Choice { key: "6", name: "6 colours" },
    Choice { key: "8", name: "8 colours" },
    Choice { key: "12", name: "12 colours" },
    Choice { key: "16", name: "16 colours" },
];

/// A node that gives its picture other colours. They can be turned into each other.
const fn recolour(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str, run: Run) -> Kind {
    Kind {
        key,
        name,
        icon,
        tip,
        wants: "Join a picture, and a palette or another picture",
        family: "recolour",
        takes: &[TAKES_PICTURE, TAKES_COLOURS],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[],
        run,
    }
}

const fn ink(key: &'static str, name: &'static str) -> Gives {
    Gives { key, name, form: MASK }
}

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: PALETTE_KIND,
        name: "Palette",
        icon: "PaintDots",
        tip: "Colours for canvases and nodes to share: change one here and it changes in all of them",
        wants: "Join a picture",
        family: "",
        takes: &[Takes { many: true, ..TAKES_PICTURE }],
        gives: GIVES,
        gives_by: None,
        settings: &[
            choice("count", "How many colours", COUNTS, "8").off_while(COLOURS, "The palette keeps its colours"),
            OWN.in_place_of(PICTURE_DOT).keeps(|thing| is::<Palette>(thing).map(|palette| write_colour_list(&palette.0))),
        ],
        run: palette,
    },
    Kind {
        key: "shades",
        name: "Lighter and darker shades",
        icon: "Rows",
        tip: "Lighter and darker steps of each colour",
        wants: "Join a palette or a picture",
        family: "",
        takes: &[TAKES_COLOURS],
        gives: GIVES,
        gives_by: None,
        settings: &[],
        run: shades,
    },
    Kind {
        key: "index",
        name: "Index colours",
        icon: "Grid",
        tip: "The picture in a few colours, its own or a palette's: change one and the picture follows",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE, TAKES_PALETTE],
        gives: &[GIVES_PICTURE, GIVES_PALETTE],
        gives_by: None,
        settings: &[whole("count", "Colours", [2, 64], 16, ""), amount("dither", "Dither", [0.0, 100.0], 0.0, "%"), OWN],
        run: index,
    },
    Kind {
        wants: "Join a picture",
        takes: &[TAKES_PICTURE, Takes { needed: false, ..TAKES_COLOURS }],
        settings: &[OWN],
        ..recolour(
            "palette_swap",
            "Palette swap",
            "Swap",
            "Other colours for those of the picture: ones you change here, or a palette's",
            swapped,
        )
    },
    recolour("palette_snap", "Snap to palette", "Snap", "Each pixel in the colour of the palette that is nearest to it", snapped),
    recolour(
        "palette_light",
        "Colour by lightness",
        "EffectLayer",
        "The darkest pixels in the darkest colour of the palette, up to the lightest in the lightest",
        lit,
    ),
    Kind {
        wants: "Join a picture, and another one for its mood",
        ..recolour("palette_mood", "Match colours", "Eyedropper", "The picture in the mood of another picture, or of a palette", matched)
    },
    Kind {
        key: "ink_split",
        name: "Colour separation",
        icon: "Separate",
        tip: "A mask for every ink, for printing one colour at a time",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE, TAKES_PALETTE],
        gives: &[
            ink("ink_1", "Ink 1"),
            ink("ink_2", "Ink 2"),
            ink("ink_3", "Ink 3"),
            ink("ink_4", "Ink 4"),
            ink("ink_5", "Ink 5"),
            ink("ink_6", "Ink 6"),
            ink("ink_7", "Ink 7"),
            ink("ink_8", "Ink 8"),
        ],
        gives_by: Some(GivesBy::count(inks)),
        settings: &[whole("count", "Inks", INKS, 3, "")],
        run: split,
    },
];

pub(crate) const OFFERS: &[Offer] = &[
    offer(PALETTE_KIND, "Colours canvases and nodes share", "swatches colours extract"),
    offer("shades", "Steps from light to dark", "shades tints ramp"),
    offer("index", "Only a few colours, with dither", "limit palette quantise reduce colours indexed colour"),
    offer("palette_swap", "Change the colours of a picture", "team colours variant swap in order recolour"),
    offer("palette_snap", "The nearest colour of a palette", "nearest colour limit palette recolour"),
    offer("palette_light", "Dark to light, palette colours", "gradient map by lightness recolour"),
    crate::filters::DITHER,
    offer("ink_split", "A mask for each ink, for printing", "split inks spot riso print plates"),
];

/// In the part of the menu for light and colour.
pub(crate) const MATCH: Offer = offer("palette_mood", "Take the mood of another picture", "transfer same mood grading recolour");

/// The colours that the user changed or keeps in a node.
pub fn kept(kind: &Kind, node: &Node) -> Vec<Own> {
    // They were checked when they were set.
    let mut wrongs = vec![];
    let fields = Fields::new(&[OWN.field], json!({ COLOURS: kind.value(node, COLOURS) }), kind.key, &mut wrongs);
    fields.map_or(vec![], |mut fields| fields.items(COLOURS, read_list_colour))
}

/// As `kept` reads them.
pub fn keeping(list: &[Own]) -> serde_json::Value {
    write_colour_list(list)
}

fn thing(palette: Palette) -> Option<Arc<dyn Thing>> {
    Some(Arc::new(palette))
}

/// The palette that came in.
fn palette_in(asked: &Asked) -> Option<&Palette> {
    asked.input(PALETTE_DOT).and_then(is::<Palette>).filter(|palette| !palette.0.is_empty())
}

/// The picture that came in where a palette goes.
fn other_in(asked: &Asked) -> Option<&Pixels> {
    asked.input(PALETTE_DOT).and_then(is::<Picture>).map(|picture| &picture.0)
}

/// Those of the palette, or the ones that the picture in its place is made of.
fn colours_in(asked: &Asked) -> Option<Vec<[u8; 3]>> {
    palette_in(asked).map(Palette::colours).or_else(|| other_in(asked).map(|pixels| many_of(pixels, OTHERS)))
}

/// Gives a palette, and shows how much each colour takes.
fn palette(asked: &Asked) -> Made {
    let kept = kept(asked.kind, &asked.node);
    let pictures: Vec<&Pixels> = asked.inputs(PICTURE_DOT).filter_map(is::<Picture>).map(|picture| &picture.0).collect();
    if !kept.is_empty() {
        let palette = Palette::from_list(&kept);
        let shares = (!pictures.is_empty()).then(|| Arc::new(palette.shares_of(&pictures)) as Arc<dyn Thing>);
        return Ok(vec![thing(palette), shares]);
    }
    let shares = main_of_all(&pictures, asked.choice("count").parse().unwrap_or(OTHERS));
    let colours: Vec<_> = shares.0.iter().map(|(colour, _)| *colour).collect();
    Ok(vec![thing(Palette::new(&colours)), Some(Arc::new(shares))])
}

/// Each colour from light to dark, itself in the middle.
fn shades(asked: &Asked) -> Made {
    let step = |colour: [u8; 3], by: f32| {
        let end = if by > 0.0 { 255.0 } else { 0.0 };
        colour.map(|v| (f32::from(v) + (end - f32::from(v)) * by.abs()).round() as u8)
    };
    let other = || other_in(asked).map(|pixels| Palette::new(&main_of(pixels, SHADED)));
    let colours = palette_in(asked).cloned().or_else(other).unwrap_or_default();
    // Each shade belongs to its colour, so that what follows the shades goes along when that one changes.
    let shade = |own: &Own, (n, by): (u8, f32)| Own { id: own.id.made_of(n), colour: step(own.colour, by), began: step(own.began, by) };
    let all = colours.0.iter().flat_map(|own| (0..).zip(STEPS).map(|by| shade(own, by)));
    Ok(vec![thing(Palette::from_list(&all.collect::<Vec<_>>()))])
}

fn index(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let own = || {
        let (mut found, mut seen) = (many_of(pixels, asked.number("count") as usize), HashSet::new());
        found.retain(|colour| seen.insert(*colour));
        Palette::found(&found, &kept(asked.kind, &asked.node))
    };
    let palette = palette_in(asked).cloned().unwrap_or_else(own);
    let indexed = palette.index(pixels, part(asked, "dither"));
    Ok(vec![Some(Arc::new(Picture(indexed))), thing(palette)])
}

/// With a palette, the first colour of the picture becomes its first, and so on. Without one they become what the user changed
/// them to. It shows what they become.
fn swapped(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    if let Some(to) = colours_in(asked) {
        let own = main_shares(pixels.read(pixels.area()).as_flattened(), to.len());
        let own: Vec<_> = own.into_iter().map(|(colour, _)| colour).collect();
        return Ok(vec![Some(Arc::new(Picture(swap(pixels, &own, &to)))), thing(Palette::new(&to))]);
    }
    let own = Palette::found(&main_of(pixels, OTHERS), &kept(asked.kind, &asked.node));
    let began: Vec<_> = own.0.iter().map(|own| own.began).collect();
    Ok(vec![Some(Arc::new(Picture(swap(pixels, &began, &own.colours())))), thing(own)])
}

fn snapped(asked: &Asked) -> Made {
    let (Some(pixels), Some(to)) = (picture_in(asked), colours_in(asked)) else { return Ok(vec![None]) };
    picture_made(nearest(pixels, &to))
}

fn lit(asked: &Asked) -> Made {
    let (Some(pixels), Some(to)) = (picture_in(asked), colours_in(asked)) else { return Ok(vec![None]) };
    picture_made(by_light(pixels, &to))
}

fn matched(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mood = match palette_in(asked) {
        Some(palette) => Mood::of(palette.colours().into_iter().map(|colour| (colour, 1.0))),
        None => other_in(asked).and_then(|other| Mood::of_pixels(&looked_at(other))),
    };
    // One with nothing on it has no mood.
    picture_made(mood.map_or_else(|| pixels.clone(), |mood| in_mood(pixels, &mood)))
}

/// How many inks a node is set to, or can have when a wire says it.
fn inks(node: &Node, _: usize) -> usize {
    if node.takes.contains_key("count") {
        return INKS[1] as usize;
    }
    let set = node.settings.get("count").and_then(serde_json::Value::as_u64).map_or(3, |count| count as usize);
    set.clamp(INKS[0] as usize, INKS[1] as usize)
}

/// Gives where each ink prints, as every pixel goes to the one nearest to it, and shows the picture in them.
fn split(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let count = asked.number("count") as usize;
    let mut inks = palette_in(asked).map_or_else(|| main_of(pixels, count), Palette::colours);
    inks.truncate(count);
    let printed = nearest(pixels, &inks);
    let rows = printed.read(printed.area());
    let of = |ink: &[u8; 3]| {
        let values = rows.iter().map(|[r, g, b, a]| if [*r, *g, *b] == *ink { *a } else { 0 }).collect();
        Mask::new(pixels.size(), values).map(|mask| Arc::new(mask) as Arc<dyn Thing>)
    };
    let dots = (0..INKS[1] as usize).map(|n| inks.get(n).and_then(of));
    Ok(dots.chain([Some(Arc::new(Picture(printed)) as Arc<dyn Thing>)]).collect())
}
