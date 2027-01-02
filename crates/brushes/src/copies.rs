//! The copies that a stroke is drawn as: those of a symmetry, and on a canvas whose strokes go round its edges, those that come in
//! on the other sides.

use kiln_layers::symmetry::Turn;

use crate::stroke::Pen;

/// Where a copy lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copy {
    turn: Turn,
    /// How far it is moved after that.
    by: (f32, f32),
}

impl Copy {
    /// The pen of this copy, when the hand has it there.
    pub fn pen(&self, pen: &Pen) -> Pen {
        let (x, y) = self.turn.place(pen.at);
        Pen { at: (x + self.by.0, y + self.by.1), direction: self.turn.direction(pen.direction), ..*pen }
    }
}

/// All copies, for a canvas of this size. The first is the stroke itself when `turns` begins with [`Turn::NONE`] or the like.
pub fn copies(turns: &[Turn], goes_round: bool, [w, h]: [u32; 2]) -> Vec<Copy> {
    let (w, h) = (w as f32, h as f32);
    let mut moves = vec![(0.0, 0.0)];
    if goes_round {
        let sides = [-w, 0.0, w].into_iter().flat_map(|x| [-h, 0.0, h].map(|y| (x, y)));
        moves.extend(sides.filter(|by| *by != (0.0, 0.0)));
    }
    turns.iter().flat_map(|turn| moves.iter().map(|by| Copy { turn: *turn, by: *by })).collect()
}
