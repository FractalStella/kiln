//! Nodes that put pictures together, and that move and frame them.

use kiln_layers::resample::{Moved, Rows, moved, resized, straight};
use kiln_layers::{Area, Pixels};
use kiln_nodes::form::is;
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Takes, amount, tick, whole};
use kiln_nodes::wires::Took;

use crate::forms::{PICTURE, Picture};
use crate::over::{MODE, Over, STRENGTH, TAKES_MASK, part};
use crate::{GIVES_PICTURE, Made, PICTURE_DOT, TAKES_PICTURE, offer, picture_in, picture_made};

const GIVES: &[Gives] = &[GIVES_PICTURE];
const ONE: &[Takes] = &[TAKES_PICTURE];
/// The dots for the second picture of the nodes that take two.
const UPPER: &str = "upper";
const BY: &str = "by";
/// No node makes a picture wider or higher than this.
pub(crate) const MOST_SIDE: u32 = 8192;
/// How far a picture can be moved, in pixels.
const FAR: [f64; 2] = [-2000.0, 2000.0];
pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "blend",
        name: "Blend two pictures",
        icon: "Blend",
        tip: "One picture over another with a blend mode and an opacity; a mask says where. The upper one lies in the middle",
        wants: "Join two pictures",
        family: "",
        takes: &[
            Takes { name: "Lower", ..TAKES_PICTURE },
            Takes { key: UPPER, name: "Upper", forms: &[PICTURE], many: false, needed: true },
            TAKES_MASK,
        ],
        gives: GIVES,
        gives_by: None,
        settings: &[MODE, STRENGTH],
        run: blend,
    },
    Kind {
        key: "transform",
        name: "Transform",
        icon: "Move",
        tip: "Moves, scales, turns or flips a picture round its middle; its canvas size stays",
        wants: "Join a picture",
        family: "",
        takes: ONE,
        gives: GIVES,
        gives_by: None,
        settings: &[
            amount("x", "Move across", FAR, 0.0, "px"),
            amount("y", "Move down", FAR, 0.0, "px"),
            amount("size", "Size", [1.0, 400.0], 100.0, "%"),
            amount("turn", "Turn", [-180.0, 180.0], 0.0, "°"),
            tick("flip_across", "Flip left to right", false),
            tick("flip_down", "Flip upside down", false),
            tick("sharp", "Keep pixels sharp", false),
        ],
        run: transform,
    },
    Kind {
        key: "resize",
        name: "Resize",
        icon: "Scale",
        tip: "Makes the picture itself larger or smaller. For pixel art keep the pixels sharp",
        wants: "Join a picture",
        family: "",
        takes: ONE,
        gives: GIVES,
        gives_by: None,
        settings: &[amount("size", "Size", [5.0, 800.0], 200.0, "%"), tick("sharp", "Keep pixels sharp", false)],
        run: resize,
    },
    Kind {
        key: "trim",
        name: "Trim and pad",
        icon: "Crop",
        tip: "Cuts off the see-through edges, then adds even space all round",
        wants: "Join a picture",
        family: "",
        takes: ONE,
        gives: GIVES,
        gives_by: None,
        settings: &[tick("trim", "Trim clear edges", true), whole("space", "Space round it", [0, 512], 0, "px")],
        run: trim,
    },
    Kind {
        key: "displace",
        name: "Displacement map",
        icon: "Wind",
        tip: "Ripples, folds or heat: a picture bent by the colours of another",
        wants: "Join a picture, and one to displace it by",
        family: "",
        takes: &[TAKES_PICTURE, Takes { key: BY, name: "Displace by", forms: &[PICTURE], many: false, needed: true }],
        gives: GIVES,
        gives_by: None,
        settings: &[amount("strength", "Strength", [0.0, 300.0], 24.0, "px")],
        run: displace,
    },
    Kind {
        key: "switch",
        name: "Switch pictures",
        icon: "Switch",
        tip: "Passes on one of its pictures: day or night, one costume or another",
        wants: "Join two pictures or more",
        family: "",
        takes: &[Takes { many: true, ..TAKES_PICTURE }],
        gives: GIVES,
        gives_by: None,
        settings: &[whole(SHOWS, "Picture shown", [1, i32::MAX as i64], 1, "").among(PICTURE_DOT)],
        run: switch,
    },
];

const SHOWS: &str = "shows";

pub(crate) const OFFERS: &[Offer] = &[
    offer("blend", "One over another, blend modes", "merge mix composite alpha over multiply screen overlay add"),
    offer("transform", "Move, scale, turn or flip", "rotate mirror position"),
    offer("resize", "Larger or smaller, also pixel art", "scale upscale downscale image size"),
    offer("trim", "Cut clear edges, or add space", "crop margin padding border"),
    offer("switch", "Choose which picture goes on", "variant choose toggle"),
    offer("displace", "One picture bends another", "displace warp distort ripple heat"),
];

/// The picture that came in by one of the other dots.
pub(crate) fn second<'a>(asked: &'a Asked, dot: &str) -> Option<&'a Pixels> {
    asked.input(dot).and_then(is::<Picture>).map(|picture| &picture.0)
}

fn blend(asked: &Asked) -> Made {
    let (Some(lower), Some(upper)) = (picture_in(asked), second(asked, UPPER)) else { return Ok(vec![None]) };
    let [x, y] = [0, 1].map(|n| (lower.size()[n] as i32 - upper.size()[n] as i32) / 2);
    picture_made(Over::of(asked, lower.size()).lay(lower, |at| upper.get([at[0] - x, at[1] - y])))
}

fn transform(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let number = |key: &str| asked.number(key) as f32;
    let scale = part(asked, "size");
    let flipped = |key: &str| if asked.is_ticked(key) { -scale } else { scale };
    picture_made(moved(
        pixels,
        &Moved {
            by: [number("x"), number("y")],
            scale: [flipped("flip_across"), flipped("flip_down")],
            turn: number("turn"),
            smooth: !asked.is_ticked("sharp"),
        },
    ))
}

fn resize(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let size = pixels.size();
    let scale = part(asked, "size").min(MOST_SIDE as f32 / size[0].max(size[1]).max(1) as f32);
    picture_made(resized(pixels, size.map(|side| ((side as f32 * scale).round() as u32).max(1)), !asked.is_ticked("sharp")))
}

fn trim(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let kept = if asked.is_ticked("trim") { pixels.drawn() } else { pixels.area() };
    // Of a picture with nothing on it one clear pixel stays.
    let kept = if kept.is_empty() { Area::new(0, 0, 1, 1) } else { kept };
    let room = ((MOST_SIDE as i32 - kept.w.max(kept.h)) / 2).max(0);
    let space = (asked.number("space") as i32).clamp(0, room);
    let mut framed = Pixels::new([kept.w, kept.h].map(|side| (side + 2 * space) as u32));
    framed.write(Area { x: space, y: space, ..kept }, &pixels.read(kept));
    picture_made(framed)
}

/// Each pixel is read from so far away as the other picture says there: its red to the right and its green down, where middle
/// grey is no move. That one is stretched over the picture.
fn displace(asked: &Asked) -> Made {
    /// The value of a colour that moves nothing, and how far it is from there to the last one.
    const MIDDLE: [f32; 2] = [128.0, 127.0];
    let (Some(pixels), Some(by)) = (picture_in(asked), second(asked, BY)) else { return Ok(vec![None]) };
    let (rows, moves, most) = (Rows::new(pixels), Rows::new(by), asked.number("strength") as f32);
    let size = by.size().map(|side| side as f32);
    let stretched = [0, 1].map(|n| size[n] / pixels.size()[n].max(1) as f32);
    picture_made(Pixels::make(pixels.size(), [0; 4], |part, square| {
        for ([x, y], row) in part.rows() {
            for (pixel, x) in square[row].iter_mut().zip(x..) {
                let at = [x, y].map(|v| v as f32 + 0.5);
                // At the edge the last pixel goes on.
                let [u, v] = [0, 1].map(|n| (at[n] * stretched[n]).max(0.5).min(size[n] - 0.5));
                let says = moves.sample(u, v, true);
                // Its colour is multiplied by its opacity. What is clear moves nothing.
                let far = |v: f32| if says[3] > 0.0 { (v / says[3] - MIDDLE[0]) / MIDDLE[1] * says[3] / 255.0 * most } else { 0.0 };
                let found = rows.sample(at[0] + far(says[0]), at[1] + far(says[1]), true);
                *pixel = straight(found, found[3]);
            }
        }
    }))
}

fn switch(asked: &Asked) -> Made {
    let Some(Took::Many(wires)) = asked.node.takes.get(PICTURE_DOT) else { return Ok(vec![None]) };
    // The last one when there are fewer.
    let picked = (asked.number(SHOWS) as usize).clamp(1, wires.len().max(1)) - 1;
    let from = wires.get(picked).map(|(id, _)| *id);
    let found = asked.inputs.iter().find(|(dot, _)| dot.key == PICTURE_DOT && dot.of == from).map(|(_, thing)| thing.clone());
    Ok(vec![found])
}
