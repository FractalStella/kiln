//! Nodes that put line art and pixel art right.

use kiln_filters::{drop_corners, drop_strays, lines_only, repair as fill};
use kiln_nodes::form::is;
use kiln_nodes::kind::{Asked, Kind, Offer, Takes, amount, tick, whole};

use crate::mask::Mask;
use crate::over::{MASK_DOT, TAKES_MASK, part};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, filters, from_rows, offer, picture_in, picture_made, rows_of};

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "extract_lines",
        name: "Extract line art",
        icon: "PenNib",
        tip: "The lines of a scan or of blue pencil, without the paper",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[amount("white", "Paper white", [10.0, 100.0], 85.0, "%"), tick("drop_colour", "Drop colour", true)],
        run: extract_lines,
    },
    Kind {
        key: "fill_holes",
        name: "Fill holes",
        icon: "Hole",
        tip: "Fills what the mask shows with what is around it",
        wants: "Join a picture and a mask",
        family: "",
        takes: &[TAKES_PICTURE, Takes { needed: true, ..TAKES_MASK }],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[whole("reach", "Reach", [4, 200], 24, "px")],
        run: fill_holes,
    },
    Kind {
        key: "clean_pixels",
        name: "Pixel clean-up",
        icon: "Tidy",
        tip: "Tidies pixel art after scaling or indexing",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[tick("strays", "Stray pixels", true), tick("corners", "Double corners", true)],
        run: clean_pixels,
    },
];

pub(crate) const OFFERS: &[Offer] = &[
    offer("extract_lines", "Lines of a scan, without paper", "clean lines extract lines from paper scan sketch blue pencil"),
    offer("flat_colours", "Colour line art from rough strokes", "flatting scribble flats colourise fill bucket"),
    offer("fill_holes", "Fill a masked part from round it", "inpaint repair content aware heal smart patch remove"),
    filters::DESPECKLE,
];

fn extract_lines(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = rows_of(pixels);
    lines_only(&mut rows, part(asked, "white"), asked.is_ticked("drop_colour"));
    picture_made(from_rows(&rows)?)
}

fn fill_holes(asked: &Asked) -> Made {
    let mask = asked.input(MASK_DOT).and_then(is::<Mask>);
    let (Some(pixels), Some(mask)) = (picture_in(asked), mask) else { return Ok(vec![None]) };
    let mut rows = rows_of(pixels);
    fill(&mut rows, mask.fitted(pixels.size()).values(), asked.number("reach") as i32);
    picture_made(from_rows(&rows)?)
}

fn clean_pixels(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = rows_of(pixels);
    if asked.is_ticked("strays") {
        drop_strays(&mut rows);
    }
    if asked.is_ticked("corners") {
        drop_corners(&mut rows);
    }
    picture_made(from_rows(&rows)?)
}
