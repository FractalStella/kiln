//! What the strokes of a flats layer make of its lines. The layer itself is in `kiln_layers::flats`, and the work is done by
//! `kiln_filters::flats`.

use std::sync::Arc;

use kiln_base::geom::segment_distance;
use kiln_filters::flats::{BACKGROUND, Lines, NONE};
use kiln_layers::Pixels;
use kiln_layers::flats::{MOST_COLOURS, Scribble, Scribbles};

use crate::rows_of;

// Each colour has a number of its own, beside the two that are taken.
const _: () = assert!(MOST_COLOURS + BACKGROUND as usize + 1 == NONE as usize);

/// Lines as they were read, which is the slow part. They hold as long as their picture stays as it is.
#[derive(Clone)]
pub struct ReadLines {
    picture: Pixels,
    lines: Arc<Lines>,
}

impl ReadLines {
    /// Reads the lines of a picture.
    pub fn of(picture: Pixels) -> Option<ReadLines> {
        // It never says stop.
        let lines = Arc::new(Lines::read(&rows_of(&picture), &|| false)?);
        Some(ReadLines { picture, lines })
    }

    /// Whether they are those of this picture.
    pub fn is_of(&self, picture: &Pixels) -> bool {
        self.picture == *picture
    }

    /// The flat colours that strokes make of them.
    pub fn coloured(&self, scribbles: &Scribbles) -> Option<Pixels> {
        let size = self.picture.size();
        let colours = scribbles.colours();
        let apart = |a: [u8; 3], b: [u8; 3]| (0..3).map(|n| u32::from(a[n].abs_diff(b[n])).pow(2)).sum::<u32>();
        // One colour more than there can be counts as the nearest.
        let number = |ink: [u8; 3]| {
            let nearest = (0..colours.len()).min_by_key(|n| apart(colours[*n], ink));
            nearest.map_or(BACKGROUND, |n| n as u8 + BACKGROUND + 1)
        };
        let [w, h] = size.map(|side| side as usize);
        let mut map = vec![NONE; w * h];
        for scribble in &scribbles.list {
            draw(scribble, &mut map, [w, h], scribble.ink.map_or(BACKGROUND, number));
        }
        let flat = self.lines.colour(&map, &|| false)?;
        let pixel = |number: u8| {
            let colour = usize::from(number).checked_sub(usize::from(BACKGROUND) + 1).and_then(|n| colours.get(n));
            colour.map_or([0; 4], |[r, g, b]| [*r, *g, *b, u8::MAX])
        };
        Pixels::from_rows(size, &flat.into_iter().map(pixel).collect::<Vec<_>>())
    }
}

/// Puts `number` in each place of a map that the stroke covers.
fn draw(scribble: &Scribble, map: &mut [u8], [w, h]: [usize; 2], number: u8) {
    let reach = (scribble.width * 0.5).max(0.5);
    for (a, b) in scribble.pieces() {
        let side = |n: usize, most: usize| {
            let place = |at: f32| (at.floor().max(0.0) as usize).min(most);
            place(a[n].min(b[n]) - reach)..place(a[n].max(b[n]) + reach + 1.0)
        };
        for y in side(1, h) {
            for x in side(0, w) {
                if segment_distance([x as f32 + 0.5, y as f32 + 0.5], a, b) <= reach {
                    map[y * w + x] = number;
                }
            }
        }
    }
}
