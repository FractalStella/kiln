//! Paint's kinds of nodes: what each takes, gives and can be set to, and what it works out. They know no interface.
//!
//! - [`kinds`] is all of them, for the board of a drawing.
//! - [`forms`], [`mask`] and [`palette`] are what goes through their wires: pictures, corrections, masks and colours.
//! - [`palettes`] has the nodes with colours of their own, which the user changes.
//! - [`told`] is what the nodes show that say something of a picture.
//! - [`scribbled`] works out the colours of a flats layer.
//! - [`saved`] has the fields of a correction and of a colour. Nodes and canvases are saved and checked with the same ones.

mod checks;
mod choose;
mod combine;
mod corrections;
mod drawn;
mod fills;
mod filters;
mod flat;
pub mod forms;
pub mod mask;
mod masks;
mod over;
pub mod palette;
pub mod palettes;
mod recolour;
pub mod saved;
pub mod scribbled;
mod shapes;
mod sprites;
mod templates;
pub mod told;

pub use corrections::correction_of;
pub use filters::{effect, filter_of};

use kiln_filters::{Picture as Rows, Pixel};
use kiln_layers::Pixels;
use kiln_nodes::form::Thing;
use kiln_nodes::kind::{Asked, Gives, Kinds, MenuGroup, Offer, Takes};
use kiln_nodes::logic::LOGIC;
use std::sync::{Arc, LazyLock};

use forms::{PICTURE, Picture};

/// What a node works out, for `Kind::run`.
type Made = Result<Vec<Option<Arc<dyn Thing>>>, String>;

/// The key of the dots for the picture that a node works on, and for the one that it makes.
pub const PICTURE_DOT: &str = "picture";

const TAKES_PICTURE: Takes = Takes { key: PICTURE_DOT, name: "Picture", forms: &[PICTURE], many: false, needed: true };
const GIVES_PICTURE: Gives = Gives { key: PICTURE_DOT, name: "Picture", form: PICTURE };

/// All kinds of nodes that a drawing can have.
pub fn kinds() -> Arc<Kinds> {
    static ALL: LazyLock<Arc<Kinds>> = LazyLock::new(|| {
        let all = Kinds::new(
            &[
                corrections::KINDS,
                filters::KINDS,
                shapes::KINDS,
                combine::KINDS,
                fills::KINDS,
                masks::KINDS,
                palettes::KINDS,
                drawn::KINDS,
                flat::KINDS,
                sprites::KINDS,
                checks::KINDS,
                choose::KINDS,
            ],
            MENU,
        );
        Arc::new(all.with_templates(templates::ready))
    });
    ALL.clone()
}

/// The setting of a new node that begins as the colour that the user paints with, when its kind has one.
pub fn ink(kind: &str) -> Option<&'static str> {
    [filters::HALFTONE, shapes::OUTLINE, fills::SOLID].contains(&kind).then_some("colour")
}

/// The menu that adds them, the most used first.
const MENU: &[MenuGroup] = &[
    MenuGroup { name: "Colour and light", colour: 2, offers: corrections::OFFERS },
    MenuGroup { name: "Blur and sharpen", colour: 5, offers: filters::BLURS },
    MenuGroup { name: "Effects", colour: 6, offers: filters::EFFECTS },
    MenuGroup { name: "Round a shape", colour: 1, offers: shapes::OFFERS },
    MenuGroup { name: "Combine and move", colour: 4, offers: combine::OFFERS },
    MenuGroup { name: "Fills and patterns", colour: 7, offers: fills::OFFERS },
    MenuGroup { name: "Line art and repair", colour: 0, offers: drawn::OFFERS },
    MenuGroup { name: "Masks", colour: 3, offers: masks::OFFERS },
    MenuGroup { name: "Palettes", colour: 2, offers: palettes::OFFERS },
    MenuGroup { name: "Pixel art and game sprites", colour: 3, offers: sprites::OFFERS },
    MenuGroup { name: "Check", colour: 5, offers: checks::OFFERS },
    MenuGroup { name: LOGIC, colour: 1, offers: choose::OFFERS },
];

/// A row of the menu for a kind as it is.
const fn offer(kind: &'static str, what: &'static str, also: &'static str) -> Offer {
    Offer { kind, set: None, what, also }
}

/// The picture that came in by the dot for it.
fn picture_in(asked: &Asked) -> Option<&Pixels> {
    asked.input(PICTURE_DOT).and_then(kiln_nodes::form::is::<Picture>).map(|picture| &picture.0)
}

/// What a node gives that makes one picture.
fn picture_made(pixels: Pixels) -> Made {
    Ok(vec![Some(Arc::new(Picture(pixels)))])
}

/// A picture row by row, as whole pictures are worked on.
fn rows_of(pixels: &Pixels) -> Rows {
    Rows { size: pixels.size().map(|side| side as usize), pixels: pixels.read(pixels.area()), at: [0; 2], whole: None }
}

/// The picture that these rows are.
fn from_rows(rows: &Rows) -> Result<Pixels, String> {
    Pixels::from_rows(rows.size.map(|side| side as u32), &rows.pixels).ok_or_else(|| "It made a picture that is too large".into())
}

/// The same picture with other pixels, which `change` makes of all of them, row by row.
fn redrawn(pixels: &Pixels, change: impl FnOnce([usize; 2], Vec<Pixel>) -> Result<Vec<Pixel>, String>) -> Result<Pixels, String> {
    let size = pixels.size();
    let rows = change(size.map(|side| side as usize), pixels.read(pixels.area()))?;
    Pixels::from_rows(size, &rows).ok_or_else(|| "It made a picture of another size".into())
}
