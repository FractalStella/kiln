//! A piece of a layer that is carried about, and the layer as it is without it. The next drag carries the same piece on, so it
//! takes nothing along of what it lay on, and leaves no second hole.

use kiln_layers::Pixels;

use crate::piece::{Piece, clear, lay, put};
use crate::selection::Selection;

/// See the top of the file. Every way it went is counted from where it was lifted.
#[derive(Clone, Debug)]
pub struct Carried {
    /// The layer as it was. None for a copy: that lies on what it was copied from.
    before: Option<Pixels>,
    /// The layer without it.
    under: Pixels,
    piece: Piece,
    selection: Option<Selection>,
}

impl Carried {
    /// Lifts what is selected, or everything that is drawn when nothing is. None when that is nothing. A copy leaves the layer as
    /// it is.
    pub fn lift(layer: &Pixels, selection: Option<&Selection>, copies: bool) -> Option<Carried> {
        let lifted = match selection {
            Some(selection) => selection.on(layer.size())?,
            None => Selection::rectangle(layer.drawn())?,
        };
        let mut under = layer.clone();
        if !copies {
            clear(&mut under, &lifted);
        }
        Some(Carried {
            before: (!copies).then(|| layer.clone()),
            under,
            piece: Piece::of(layer, &lifted),
            selection: selection.map(|_| lifted),
        })
    }

    /// The layer with the piece so far from where it was lifted. With `goes_round`, what leaves at one side comes in at the other.
    pub fn laid(&self, by: [i32; 2], goes_round: bool) -> Pixels {
        // A soft edge would not be the same after it was taken out and laid back.
        if let Some(before) = self.before.as_ref().filter(|_| by == [0; 2]) {
            return before.clone();
        }
        let mut layer = self.under.clone();
        let at = [0, 1].map(|n| self.piece.at[n] + by[n]);
        match &self.selection {
            Some(selection) if !selection.is_rectangle() => lay(&mut layer, &self.piece.moved_to(at)),
            // A rectangle takes its see-through pixels along.
            _ if !goes_round => put(&mut layer, &self.piece.moved_to(at)),
            _ => {
                let size = layer.size().map(|side| side as i32);
                let [x, y] = [0, 1].map(|n| at[n].rem_euclid(size[n]));
                for at in [[x, y], [x - size[0], y], [x, y - size[1]], [x - size[0], y - size[1]]] {
                    put(&mut layer, &self.piece.moved_to(at));
                }
            }
        }
        layer.tidy(layer.area());
        layer
    }

    /// What is selected then. None when nothing was.
    pub fn selection(&self, by: [i32; 2]) -> Option<Selection> {
        self.selection.as_ref().map(|selection| selection.moved(by))
    }
}
