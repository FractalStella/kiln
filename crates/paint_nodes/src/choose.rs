//! Nodes that go on with one thing or another, and that turn a picture into numbers. With the logic that every module has they
//! keep the variations of a design on one board.

use std::sync::Arc;

use kiln_filters::looks::light_and_paint;
use kiln_layers::Pixels;
use kiln_nodes::form::{Form, NUMBER, Number, Thing, is};
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Takes, colour};
use kiln_nodes::logic::YES;

use crate::combine::second;
use crate::forms::PICTURE;
use crate::mask::{MASK, Mask};
use crate::over::MASK_DOT;
use crate::palette::{PALETTE, Palette, looked_at};
use crate::palettes::PALETTE_DOT;
use crate::told::Facts;
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, offer, picture_in, picture_made};

/// The dots for what goes on when it is yes and when it is no. For colours they are settings.
const THEN: &str = "then";
const OTHERWISE: &str = "otherwise";

const fn takes(key: &'static str, name: &'static str, forms: &'static [Form]) -> Takes {
    Takes { key, name, forms, many: false, needed: false }
}

const fn number(key: &'static str, name: &'static str) -> Gives {
    Gives { key, name, form: NUMBER }
}

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "if_picture",
        name: "If, for pictures",
        icon: "Fork",
        tip: "One picture when it is yes, another when it is no. With nothing at the other dot it gives a clear picture, so a part can be left out",
        wants: "Join a picture",
        family: "",
        takes: &[takes(THEN, "Then", &[PICTURE]), takes(OTHERWISE, "Otherwise", &[PICTURE])],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[YES],
        run: if_picture,
    },
    Kind {
        key: "if_colour",
        name: "If, for colours",
        icon: "Fork",
        tip: "One colour when it is yes, another when it is no. Whole palettes can be wired in too",
        wants: "Pick two colours",
        family: "",
        takes: &[],
        gives: &[Gives { key: PALETTE_DOT, name: "Palette", form: PALETTE }],
        gives_by: None,
        settings: &[YES, colour(THEN, "Then", [214, 74, 62]), colour(OTHERWISE, "Otherwise", [70, 110, 200])],
        run: if_colour,
    },
    Kind {
        key: "if_mask",
        name: "If, for masks",
        icon: "Fork",
        tip: "One mask when it is yes, another when it is no. With nothing at the other dot it gives an empty mask",
        wants: "Join a mask",
        family: "",
        takes: &[takes(THEN, "Then", &[MASK]), takes(OTHERWISE, "Otherwise", &[MASK])],
        gives: &[Gives { key: MASK_DOT, name: "Mask", form: MASK }],
        gives_by: None,
        settings: &[YES],
        run: if_mask,
    },
    Kind {
        key: "measure",
        name: "Measure picture",
        icon: "Measure",
        tip: "The width and height of a picture, how light it is and how much of it is painted, as numbers for other nodes",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[number("width", "Width"), number("height", "Height"), number("light", "Light, %"), number("painted", "Painted, %")],
        gives_by: None,
        settings: &[],
        run: measure,
    },
];

pub(crate) const OFFERS: &[Offer] = &[
    offer("if_picture", "One picture or another, or none", "condition conditional branch switch boolean show hide visible toggle"),
    offer("if_colour", "One colour or palette, or another", "condition conditional branch switch boolean if colour then red"),
    offer("if_mask", "One mask or another, or none", "condition conditional branch switch boolean"),
    offer("measure", "Its size, light and paint as numbers", "width height brightness average coverage statistics"),
];

/// The dot of what goes on, and the one of what does not.
fn picked(asked: &Asked) -> [&'static str; 2] {
    if asked.is_ticked(YES.field.key) { [THEN, OTHERWISE] } else { [OTHERWISE, THEN] }
}

fn if_picture(asked: &Asked) -> Made {
    let [own, other] = picked(asked).map(|dot| second(asked, dot));
    own.cloned().or_else(|| other.map(|other| Pixels::new(other.size()))).map_or(Ok(vec![None]), picture_made)
}

fn if_mask(asked: &Asked) -> Made {
    let [own, other] = picked(asked).map(|dot| asked.input(dot).and_then(is::<Mask>));
    let mask = own.cloned().or_else(|| other.map(|other| other.map(|_| 0)));
    Ok(vec![mask.map(|mask| Arc::new(mask) as Arc<dyn Thing>)])
}

fn if_colour(asked: &Asked) -> Made {
    let [own, _] = picked(asked);
    // A palette goes on whole, though the setting shows only its first colour.
    let palette = asked.input(own).and_then(is::<Palette>).cloned();
    Ok(vec![Some(Arc::new(palette.unwrap_or_else(|| Palette::new(&[asked.colour(own)]))))])
}

/// Its size, how light it is where there is paint, and how much of it has paint.
fn measure(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let [light, painted] = light_and_paint(&looked_at(pixels)).map(|part| part * 100.0);
    let [w, h] = pixels.size();
    let short = |v: f64| (v * 10.0).round() / 10.0;
    let facts = vec![format!("{w} × {h} pixels"), format!("{}% light", short(light)), format!("{}% painted", short(painted))];
    let numbers = [f64::from(w), f64::from(h), light, painted].map(|number| Some(Number::thing(number)));
    Ok(numbers.into_iter().chain([Some(Arc::new(Facts(facts)) as Arc<dyn Thing>)]).collect())
}
