//! Nodes that draw something over all of a picture: a colour, a gradient, a pattern, clouds, the lines of a manga. On an empty
//! canvas it is all there is.

use std::f32::consts::TAU;
use std::sync::Arc;

use kiln_base::chance::{cells, clouds, speck};
use kiln_base::gradient::{Ramp, Shape, Stop};
use kiln_layers::Pixel;
use kiln_layers::fill::{Fill, Pattern};
use kiln_nodes::fields::Choice;
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Setting, Takes, amount, choice, colour, tick, whole};

use crate::forms::Picture;
use crate::over::{MODE, Over, STRENGTH, TAKES_MASK};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, offer, picture_in};

const TAKES: &[Takes] = &[TAKES_PICTURE, TAKES_MASK];
const GIVES: &[Gives] = &[GIVES_PICTURE];
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [255; 3];

pub(crate) const SOLID: &str = "solid";

const fn kind(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str, settings: &'static [Setting]) -> Kind {
    Kind { key, name, icon, tip, wants: "Join a canvas to draw on", family: "fill", takes: TAKES, gives: GIVES, settings, run }
}

const fn one(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

/// About how large the parts of something by chance are.
const SIZE: Setting = amount("size", "Size", [4.0, 1000.0], 120.0, "px");
const VARIATION: Setting = whole("variation", "Variation", [1, 100], 1, "").tip("Each number draws another one of its kind");
const BY_CHANCE: &[Setting] = &[SIZE, VARIATION, MODE, STRENGTH];

pub(crate) const KINDS: &[Kind] = &[
    kind(
        SOLID,
        "Solid colour",
        "Bucket",
        "One colour over the picture, to tint it or as a background",
        &[colour("colour", "Colour", WHITE), MODE, STRENGTH],
    ),
    kind(
        "gradient",
        "Gradient",
        "Opacity",
        "One colour going over into another, straight or round",
        &[
            choice("shape", "Shape", &[one("straight", "Straight"), one("round", "Round"), one("diamond", "Diamond")], "straight"),
            colour("from", "From", BLACK),
            colour("to", "To", WHITE),
            amount("turn", "Turn", [0.0, 360.0], 90.0, "°"),
            MODE,
            STRENGTH,
        ],
    ),
    kind(
        "pattern",
        "Pattern",
        "Patterns",
        "Checks, dots, stripes or a grid in two colours",
        &[
            choice("pattern", "Pattern", &PATTERNS, "checker"),
            colour("marks", "Marks", BLACK),
            colour("between", "Between", WHITE),
            tick("clear", "Clear between", false),
            whole("cell", "Size", [1, 512], 32, "px"),
            MODE,
            STRENGTH,
        ],
    ),
    kind("clouds", "Clouds", "Fog", "Soft random clouds", BY_CHANCE),
    kind("paper", "Paper texture", "Paper", "The grain of drawing paper, lit from the upper left", BY_CHANCE),
    kind("cells", "Cell noise", "Scatter", "Cells, stones or scales", BY_CHANCE),
    kind("waves", "Waves", "Wind", "Wavy bands, like water or wood", BY_CHANCE),
    kind("speed_lines", "Speed lines", "AlignJustify", "Black lines to one side, as in manga", BY_CHANCE),
    kind("focus_lines", "Focus lines", "Radial", "Black lines towards the middle, as in manga", BY_CHANCE),
];

/// Those of fill layers, without the plain colour: that is a node of its own.
const PATTERNS: [Choice; Pattern::ALL.len() - 1] = {
    let mut all = [Choice { key: "", name: "" }; Pattern::ALL.len() - 1];
    let mut n = 0;
    while n < all.len() {
        all[n] = Choice { key: Pattern::ALL[n + 1].1, name: Pattern::ALL[n + 1].2 };
        n += 1;
    }
    all
};

pub(crate) const OFFERS: &[Offer] = &[
    offer(SOLID, "One plain colour", "flat fill background constant tint"),
    offer("gradient", "One colour into another", "ramp fade linear radial"),
    offer("pattern", "Checks, dots, stripes or a grid", "checker checkerboard polka tile generate"),
    offer("clouds", "Soft random clouds", "noise perlin fractal smoke generate"),
    offer("paper", "Grain of drawing paper", "canvas grain generate"),
    offer("cells", "Cells, stones or scales", "voronoi worley cellular cracks generate"),
    offer("waves", "Wavy bands, like water or wood", "water ripple wood generate"),
    offer("speed_lines", "Manga lines to one side", "manga motion action generate"),
    offer("focus_lines", "Manga lines towards the middle", "manga burst radial action generate"),
];

/// What is drawn at each place of a picture.
type Draws = Box<dyn Fn([i32; 2]) -> Pixel + Sync>;

fn run(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let size = pixels.size();
    let draws: Draws = match asked.kind.key {
        SOLID => {
            let [r, g, b] = asked.colour("colour");
            Box::new(move |_| [r, g, b, 255])
        }
        "gradient" => gradient(asked, size),
        "pattern" => {
            let ([r, g, b], [x, y, z]) = (asked.colour("marks"), asked.colour("between"));
            let paper = [x, y, z, if asked.is_ticked("clear") { 0 } else { 255 }];
            let pattern = Pattern::from_key(&asked.choice("pattern")).ok_or("This Kiln does not know this pattern")?;
            let fill = Fill { pattern, ink: [r, g, b, 255], paper, cell: asked.number("cell") as u32, at: [0; 2] };
            Box::new(move |at| fill.at_place(at))
        }
        _ => by_chance(asked, size).ok_or("This Kiln does not know this pattern")?,
    };
    Ok(vec![Some(Arc::new(Picture(Over::of(asked, size).lay(pixels, draws))))])
}

/// One colour into another, `turn` degrees clockwise from left to right. The round ones go outwards from the middle.
fn gradient(asked: &Asked, size: [u32; 2]) -> Draws {
    let shape = match asked.choice("shape").as_str() {
        "round" => Shape::Radial,
        "diamond" => Shape::Diamond,
        _ => Shape::Linear,
    };
    let [w, h] = size.map(|side| side as f32);
    let (sin, cos) = (asked.number("turn") as f32).to_radians().sin_cos();
    let is_straight = shape == Shape::Linear;
    let long = if is_straight { w * cos.abs() + h * sin.abs() } else { w.max(h) / 2.0 };
    let end = [cos * long, sin * long];
    // A straight one goes from edge to edge, so it starts half its length before the middle.
    let before = if is_straight { 0.5 } else { 0.0 };
    let start = [w / 2.0 - end[0] * before, h / 2.0 - end[1] * before];
    let stop = |at: f32, [r, g, b]: [u8; 3]| Stop { at, colour: [r, g, b, 255] };
    let ramp = Ramp::new(&[stop(0.0, asked.colour("from")), stop(1.0, asked.colour("to"))]);
    Box::new(move |[x, y]| ramp.at(shape.place(end, [x as f32 + 0.5 - start[0], y as f32 + 0.5 - start[1]]), 0.0))
}

fn grey(light: f32) -> Pixel {
    let v = (light.clamp(0.0, 1.0) * 255.0).round() as u8;
    [v, v, v, 255]
}

fn black(cover: f32) -> Pixel {
    [0, 0, 0, (cover.clamp(0.0, 1.0) * 255.0).round() as u8]
}

/// What is drawn by chance: shades of grey, or for the lines black on nothing.
fn by_chance(asked: &Asked, canvas: [u32; 2]) -> Option<Draws> {
    /// The noise starts again after so many of its own cells: past the edge of any canvas.
    const FAR: i32 = 1 << 14;
    /// How far clouds and cells are pulled apart into dark and light.
    const CLOUD_CONTRAST: f32 = 2.2;
    const CELL_CONTRAST: f32 = 1.6;
    /// How light paper is where it is flat, and how much its fibres show.
    const PAPER_LIGHT: f32 = 0.92;
    const PAPER_ROUGH: f32 = 1.2;
    /// The widest line, as a part of the size.
    const LINE_PART: f32 = 0.125;
    let (size, seed) = ((asked.number("size") as f32).max(1.0), asked.number("variation") as u32);
    let [w, h] = canvas.map(|side| side as f32);
    let wide = size * LINE_PART;
    let centred = |[x, y]: [i32; 2]| [x as f32 + 0.5, y as f32 + 0.5];
    Some(match asked.kind.key {
        // The noise keeps near its middle, so it is stretched to go from black to white.
        "clouds" => Box::new(move |at| {
            let [x, y] = centred(at);
            grey((clouds(x / size, y / size, FAR, seed, 6) - 0.5) * CLOUD_CONTRAST + 0.5)
        }),
        "paper" => Box::new(move |at| {
            let [x, y] = centred(at);
            let rough = |x: f32, y: f32| clouds(x / size * 8.0, y / size * 5.0, FAR, seed, 4);
            // Lit from the upper left.
            grey(PAPER_LIGHT + (rough(x, y) - rough(x + 1.0, y + 1.0)) * PAPER_ROUGH)
        }),
        "cells" => Box::new(move |at| {
            let [x, y] = centred(at);
            let (near, next, _) = cells(x / size, y / size, FAR, seed);
            grey((next - near) * CELL_CONTRAST)
        }),
        "waves" => Box::new(move |at| {
            let [u, v] = centred(at).map(|v| v / size);
            let bent = (u * 0.4 * TAU).sin() * 0.2 + (clouds(u * 0.5, v * 0.5, FAR, seed, 3) - 0.5) * 0.8;
            grey(0.5 + 0.5 * ((v + bent) * TAU).sin())
        }),
        "speed_lines" => Box::new(move |at| {
            let [x, y] = centred(at);
            black(line([y / wide, x / w], wide, 0.95, FAR, seed))
        }),
        "focus_lines" => {
            let (middle, round) = ([w / 2.0, h / 2.0], TAU * (w / 2.0).max(h / 2.0));
            let count = (round / wide).max(8.0).round();
            Box::new(move |at| {
                let [x, y] = centred(at);
                let (right, down) = ((x - middle[0]) / middle[0], (y - middle[1]) / middle[1]);
                let out = right.hypot(down);
                let turn = (down.atan2(right) / TAU + 0.5) * count;
                /// A little more than from the middle to a corner, so the lines start outside of the picture.
                const CORNER: f32 = 1.42;
                // From the edge inwards, and thinner towards the middle.
                black(line([turn, 1.0 - out / CORNER], round * out / count, 0.6, count as i32, seed))
            })
        }
        _ => return None,
    })
}

/// How much of a pixel the lines cover that lie side by side, one for each whole number of `across`, which are `wide` pixels
/// apart there. Each gets thinner to its end, somewhere between a quarter and `longest` of the way `along` (0 to 1). They
/// repeat after `count`.
fn line([across, along]: [f32; 2], wide: f32, longest: f32, count: i32, seed: u32) -> f32 {
    /// So many of them are there.
    const SHARE: f32 = 0.6;
    /// The shortest line, and the thinnest one.
    const SHORTEST: f32 = 0.25;
    const THINNEST: f32 = 0.2;
    let n = (across.floor() as i32).rem_euclid(count);
    if speck(n, 0, seed) > SHARE {
        return 0.0;
    }
    let end = SHORTEST + (longest - SHORTEST) * speck(n, 1, seed);
    let half = 0.5 * speck(n, 2, seed).max(THINNEST) * (1.0 - along / end);
    let off = (across.fract().abs() - 0.5).abs();
    if half <= 0.0 { 0.0 } else { ((half - off) * wide + 0.5).clamp(0.0, 1.0) }
}
