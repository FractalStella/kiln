//! Nodes that draw along the edge of the shape in a picture: an outline, a shadow, a lit side.

use kiln_base::blend::to_byte;
use kiln_layers::effects::{Effects, Shadow};
use kiln_layers::{Pixel, Pixels};
use kiln_nodes::fields::Choice;
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Setting, Takes, amount, choice, colour, tick, whole};

use crate::mask::{Join, Mask};
use crate::over::{Over, part};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, offer, picture_in, picture_made};

const TAKES: &[Takes] = &[TAKES_PICTURE];
const GIVES: &[Gives] = &[GIVES_PICTURE];
const PERCENT: [f64; 2] = [0.0, 100.0];

/// With hard pixels a line has those that it covers at least this much: beside a straight edge, and not round a corner.
const HARD: u8 = 192;

pub(crate) const OUTLINE: &str = "outline";

const fn kind(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str, settings: &'static [Setting]) -> Kind {
    Kind {
        key,
        name,
        icon,
        tip,
        wants: "Join a picture with clear parts",
        family: "",
        takes: TAKES,
        gives: GIVES,
        gives_first: None,
        settings,
        run,
    }
}

pub(crate) const KINDS: &[Kind] = &[
    kind(
        OUTLINE,
        "Outline",
        "Outline",
        "A line round the shape in the picture, outside or inside its edge. A hard edge suits pixel art",
        &[
            choice(
                "side",
                "Side of the edge",
                &[Choice { key: "outside", name: "Outside the edge" }, Choice { key: "inside", name: "Inside the edge" }],
                "outside",
            ),
            colour("colour", "Colour", [0; 3]),
            amount("width", "Width", [1.0, 64.0], 4.0, "px"),
            tick("sharp", "Hard edge", false),
        ],
    ),
    kind(
        "shadow",
        "Drop shadow",
        "ShadowShape",
        "A soft shadow of the shape in the picture, under it",
        &[
            colour("colour", "Colour", [0; 3]),
            whole("x", "Move across", MOVED, 12, "px"),
            whole("y", "Move down", MOVED, 12, "px"),
            whole("blur", "Blur", [0, Effects::MOST_SIZE as i64], 12, "px"),
            amount("strength", "Opacity", PERCENT, 60.0, "%"),
            tick("alone", "Only the shadow", false),
        ],
    ),
    kind(
        "rim_light",
        "Rim light",
        "Light",
        "A lit edge along the side of the shape that faces the light",
        &[
            colour("colour", "Colour", [255, 236, 190]),
            amount("from", "Light from", [0.0, 360.0], 45.0, "°").tip("0 is from the right, 90 from above"),
            amount("width", "Width", [1.0, 128.0], 10.0, "px"),
            amount("soft", "Soften", [0.0, 64.0], 6.0, "px"),
            amount("strength", "Opacity", PERCENT, 80.0, "%"),
        ],
    ),
];

const MOVED: [i64; 2] = [-(Effects::MOST_MOVED as i64), Effects::MOST_MOVED as i64];

pub(crate) const OFFERS: &[Offer] = &[
    offer(OUTLINE, "A line round a shape, or inside it", "stroke border contour pixel outline sticker"),
    offer("shadow", "A soft shadow under a shape", "shade cast"),
    offer("rim_light", "Lit edge on the side of the light", "edge light backlight inner glow bevel"),
];

fn run(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let made = match asked.kind.key {
        OUTLINE => outline(asked, pixels),
        "shadow" => shadow(asked, pixels)?,
        _ => rim_light(asked, pixels),
    };
    picture_made(made)
}

/// Lays the picture over what was drawn for it, row by row.
fn on_top(pixels: &Pixels, under: &[Pixel]) -> Result<Pixels, String> {
    let under = Pixels::from_rows(pixels.size(), under).ok_or("It drew something of another size than the picture")?;
    Ok(Over::PLAIN.lay(&under, |at| pixels.get(at)))
}

fn outline(asked: &Asked, pixels: &Pixels) -> Pixels {
    let ([r, g, b], width) = (asked.colour("colour"), asked.number("width") as f32);
    let shape = Mask::of_shape(pixels);
    let is_inside = asked.choice("side") == "inside";
    let mut line = if is_inside { shape.joined(&shape.grown(-width, 0.0), Join::TakeAway) } else { shape.grown(width, 0.0) };
    if asked.is_ticked("sharp") {
        line = line.map(|v| if v >= HARD { 255 } else { 0 });
    }
    let ink = |at: [i32; 2]| [r, g, b, line.at(at)];
    if is_inside {
        return Over::PLAIN.lay(pixels, ink);
    }
    let under = Over::PLAIN.lay(&Pixels::new(pixels.size()), ink);
    Over::PLAIN.lay(&under, |at| pixels.get(at))
}

fn shadow(asked: &Asked, pixels: &Pixels) -> Result<Pixels, String> {
    let [r, g, b] = asked.colour("colour");
    let whole = |key: &str| asked.number(key) as i32;
    let shadow =
        Shadow { colour: [r, g, b, to_byte(part(asked, "strength"))], moved: [whole("x"), whole("y")], blur: whole("blur").max(0) as u32 };
    let effects = Effects { shadow: Some(shadow), ..Effects::default() };
    let drawn = effects.draw(Mask::of_shape(pixels).values(), pixels.size().map(|side| side as usize));
    if asked.is_ticked("alone") {
        return Pixels::from_rows(pixels.size(), &drawn).ok_or("The shadow has another size than the picture".into());
    }
    on_top(pixels, &drawn)
}

fn rim_light(asked: &Asked, pixels: &Pixels) -> Pixels {
    let number = |key: &str| asked.number(key) as f32;
    let ([r, g, b], width, strength) = (asked.colour("colour"), number("width"), part(asked, "strength"));
    let shape = Mask::of_shape(pixels);
    let (up, right) = number("from").to_radians().sin_cos();
    // What the shape does not cover any more when it is moved away from the light is on the side of the light.
    let away = [-right * width, up * width].map(|v| v.round() as i32);
    let edge = shape.joined(&shape.moved(away), Join::TakeAway).grown(0.0, number("soft")).joined(&shape, Join::Overlap);
    Over::PLAIN.lay(pixels, |at| [r, g, b, to_byte(f32::from(edge.at(at)) / 255.0 * strength)])
}
