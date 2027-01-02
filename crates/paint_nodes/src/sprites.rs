//! Nodes for the sprites of games.

use std::sync::Arc;

use kiln_filters::looks::mirror;
use kiln_filters::{Layout, Picture as Rows, Pivot, draw_cuts, normals, sheet, slice, tiles};
use kiln_layers::Pixels;
use kiln_nodes::fields::Choice;
use kiln_nodes::form::{Thing, is};
use kiln_nodes::kind::{Asked, Called, Gives, GivesBy, Kind, Offer, Takes, amount, choice, tick, whole};

use crate::combine::{MOST_SIDE, second};
use crate::forms::{FRAMES, Frames, PICTURE, Picture};
use crate::over::part;
use crate::palette::smaller;
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, filters, from_rows, offer, picture_in, picture_made, rows_of};

/// The pieces of a sheet that have a dot of their own. The others are only in its frames.
const PIECES: [&str; 16] = [
    "piece_1", "piece_2", "piece_3", "piece_4", "piece_5", "piece_6", "piece_7", "piece_8", "piece_9", "piece_10", "piece_11", "piece_12",
    "piece_13", "piece_14", "piece_15", "piece_16",
];
/// All pieces at once, then a dot for each.
const GIVES_PIECES: [Gives; PIECES.len() + 1] = {
    let mut all = [Gives { key: "frames", name: "Frames", form: FRAMES }; PIECES.len() + 1];
    let mut n = 0;
    while n < PIECES.len() {
        all[n + 1] = Gives { key: PIECES[n], name: "Piece", form: PICTURE };
        n += 1;
    }
    all
};

const SPRITES: &str = "sprites";
const EDGE: &str = "edge";
const CORNER: &str = "corner";
/// How large a piece of a sheet can be.
const PIECE: [i64; 2] = [4, 1024];
const TIMES: [i64; 2] = [1, 16];

const fn one(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "sprite_sheet",
        name: "Sprite sheet",
        icon: "Grid",
        tip: "Many sprites on one picture",
        wants: "Join sprites or frames",
        family: "",
        takes: &[Takes { key: SPRITES, name: "Sprites", forms: &[PICTURE, FRAMES], many: true, needed: true }],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[
            choice(
                "pivot",
                "The point that stands still",
                &[one("feet", "Pivot: feet"), one("middle", "Pivot: middle"), one("top_left", "Pivot: top left")],
                "feet",
            ),
            choice("layout", "How they are laid out", &[one("packed", "Packed"), one("even", "Places of one size")], "packed"),
            whole("margin", "Margin", [0, 32], 1, "px"),
            tick("trim", "Trim clear edges", true),
        ],
        run: sprite_sheet,
    },
    Kind {
        key: "slice_sheet",
        name: "Slice sprite sheet",
        icon: "Knife",
        tip: "Cuts a sheet into its pieces",
        wants: "Join a sheet",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &GIVES_PIECES,
        // There is always one piece more than wires take.
        gives_by: Some(GivesBy {
            first: |_, wired| wired.max(1) + 1,
            called: |_, dot| (dot > 0).then(|| Called::new(format!("Piece {dot}"))),
        }),
        settings: &[whole("width", "Width", PIECE, 32, "px"), whole("height", "Height", PIECE, 32, "px")],
        run: slice_sheet,
    },
    Kind {
        key: "facing",
        name: "Left and right facing",
        icon: "Mirror",
        tip: "A sprite facing left and right from one drawing",
        wants: "Join a sprite",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[Gives { key: "left", name: "Left", form: PICTURE }, Gives { key: "right", name: "Right", form: PICTURE }],
        gives_by: None,
        settings: &[choice(DRAWN, "The way it is drawn", &[one("left", "Drawn facing left"), one("right", "Drawn facing right")], "left")],
        run: facing,
    },
    Kind {
        key: "tileset",
        name: "Tileset",
        icon: "Table",
        tip: "The 47 tiles of ground from its middle and its upper edge",
        wants: "Join a middle and an edge",
        family: "",
        takes: &[
            Takes { name: "Middle", ..TAKES_PICTURE },
            Takes { key: EDGE, name: "Edge", ..TAKES_PICTURE },
            Takes { key: CORNER, name: "Corner", needed: false, ..TAKES_PICTURE },
        ],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[],
        run: tileset,
    },
    Kind {
        key: "repeat",
        name: "Repeat",
        icon: "WrapGrid",
        tip: "The picture side by side many times: a pattern, or a test of a seamless tile",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[whole("across", "Times across", TIMES, 3, ""), whole("down", "Times down", TIMES, 3, "")],
        run: repeat,
    },
    Kind {
        key: "normal_map",
        name: "Normal map",
        icon: "Axes",
        tip: "For lights in a game: light parts stand out, dark ones are deep",
        wants: "Join a picture",
        family: "",
        takes: &[TAKES_PICTURE],
        gives: &[GIVES_PICTURE],
        gives_by: None,
        settings: &[amount("depth", "Depth", [0.0, 100.0], 50.0, "%")],
        run: normal_map,
    },
];

const DRAWN: &str = "drawn";

pub(crate) const OFFERS: &[Offer] = &[
    filters::PIXELATE,
    offer("clean_pixels", "Remove stray pixels and corners", "clean up jaggies pixel perfect"),
    offer("sprite_sheet", "Pack sprites on one picture", "atlas spritesheet pack frames"),
    offer("slice_sheet", "Cut a sheet into its sprites", "cut split frames unpack"),
    offer("facing", "Both ways from one drawing", "directions flip mirror walk"),
    offer("tileset", "47 ground tiles from two or three", "autotile blob terrain"),
    filters::SEAMLESS,
    filters::OFFSET,
    offer("repeat", "Side by side many times", "tile preview pattern"),
    offer("normal_map", "Lets game lights fall on a drawing", "bump height relief"),
];

fn thing(pixels: Pixels) -> Option<Arc<dyn Thing>> {
    Some(Arc::new(Picture(pixels)))
}

fn sprite_sheet(asked: &Asked) -> Made {
    let of = |thing| match (is::<Picture>(thing), is::<Frames>(thing)) {
        (Some(picture), _) => vec![rows_of(&picture.0)],
        (_, Some(frames)) => frames.0.iter().map(rows_of).collect(),
        _ => vec![],
    };
    let sprites: Vec<Rows> = asked.inputs(SPRITES).flat_map(of).collect();
    if sprites.is_empty() {
        return Ok(vec![None]);
    }
    let pivot = match asked.choice("pivot").as_str() {
        "middle" => Pivot::Middle,
        "top_left" => Pivot::TopLeft,
        _ => Pivot::Feet,
    };
    let layout =
        Layout { pivot, trim: asked.is_ticked("trim"), space: asked.whole("margin") as u32, is_even: asked.choice("layout") == "even" };
    let made = sheet(&sprites.iter().collect::<Vec<_>>(), &layout).ok_or("They are too large for one sheet")?;
    picture_made(from_rows(&made.picture)?)
}

/// Gives the pieces, and shows where the sheet is cut.
fn slice_sheet(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let (rows, piece) = (rows_of(pixels), [asked.whole("width"), asked.whole("height")]);
    let pieces = slice(&rows, piece).iter().map(from_rows).collect::<Result<Vec<_>, _>>()?;
    let (size, small) = smaller(pixels);
    let mut cut = Rows { size: size.map(|side| side as usize), pixels: small, ..rows };
    draw_cuts(&mut cut, pixels.size().map(|side| side as usize), piece);
    let dots = (0..PIECES.len()).map(|n| pieces.get(n).cloned().and_then(thing)).collect::<Vec<_>>();
    Ok([Some(Arc::new(Frames(pieces)) as Arc<dyn Thing>)].into_iter().chain(dots).chain([thing(from_rows(&cut)?)]).collect())
}

/// Shows the one that is not drawn.
fn facing(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = rows_of(pixels);
    mirror(&mut rows);
    let (own, other) = (thing(pixels.clone()), thing(from_rows(&rows)?));
    let [left, right] = if asked.choice(DRAWN) == "left" { [own, other.clone()] } else { [other.clone(), own] };
    Ok(vec![left, right, other])
}

fn tileset(asked: &Asked) -> Made {
    let (Some(middle), Some(edge)) = (picture_in(asked), second(asked, EDGE)) else { return Ok(vec![None]) };
    picture_made(from_rows(&tiles(&rows_of(middle), &rows_of(edge), second(asked, CORNER).map(rows_of).as_ref()))?)
}

fn repeat(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let size = pixels.size();
    let times = |key: &str, side: u32| (asked.whole(key) as u32).min(MOST_SIDE / side.max(1)).max(1);
    let (across, down) = (times("across", size[0]), times("down", size[1]));
    let once: Vec<_> = pixels.read(pixels.area()).chunks(size[0].max(1) as usize).flat_map(|row| row.repeat(across as usize)).collect();
    let all = Pixels::from_rows([size[0] * across, size[1] * down], &once.repeat(down as usize));
    picture_made(all.ok_or("It made a picture that is too large")?)
}

fn normal_map(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let mut rows = rows_of(pixels);
    normals(&mut rows, part(asked, "depth"));
    picture_made(from_rows(&rows)?)
}
