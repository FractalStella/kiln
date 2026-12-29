//! Scribble flats: flat colours under messy line art, from a few rough strokes. Written for Kiln.
//!
//! The picture is cut into small regions that meet at lines and at the narrowest part of every opening, so an open
//! outline still has a place to end. Then one colour is chosen for each region, so that changes of colour fall on lines
//! or on short openings, and open places wider than what was scribbled stay background.
//!
//! `Lines::read` is the slow part and depends on the line art alone: keep it, and call `Lines::colour` for every change
//! of the strokes. The answer depends on nothing but the lines and the strokes.
mod cut;
mod edges;
mod graph;
mod lines;
mod regions;
mod solve;

pub use lines::Lines;

/// In a stroke map: no stroke here. Every other number is a colour the caller chose.
pub const NONE: u8 = u8::MAX;
/// The background's number, in the stroke map and in the answer.
pub const BACKGROUND: u8 = 0;

/// Asked between the steps of the work: true gives up, and the call returns `None`.
pub type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

impl Lines {
    /// The colour number of every pixel. `strokes` holds one number a pixel of the picture given to `read`: `NONE`, or
    /// the number of the stroke there (`BACKGROUND` keeps a place empty). `None` when `stop` said so.
    pub fn colour(&self, strokes: &[u8], stop: Stop) -> Option<Vec<u8>> {
        let marks = self.marks(strokes);
        if marks.colours.is_empty() {
            return Some(vec![BACKGROUND; self.full_w * self.full_h]);
        }
        let cells = regions::cut(self, &marks);
        if stop() {
            return None;
        }
        let graph = graph::Graph::new(self, &marks, &cells);
        let chosen = solve::choose(&graph, stop)?;
        let small: Vec<u8> = cells.of.iter().map(|r| chosen[*r as usize]).collect();
        let small = edges::smooth(self, small, marks.colours.len());
        if stop() {
            return None;
        }
        Some(edges::enlarge(self, &small, &marks.colours))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/flats/tests.rs"]
mod tests;
