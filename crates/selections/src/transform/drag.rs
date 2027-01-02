//! What the handles of the box do.

use kiln_layers::corners::Point;
use serde::{Deserialize, Serialize};

use super::{FINE, Pose, Transform, one_turn, turned};
use crate::liquify::Does;

/// The corners, from the upper left one on, clockwise: which sides of the box they are on.
pub const CORNERS: [[i32; 2]; 4] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
/// The handles that stretch the box: the corners and the middles of its sides.
pub const HANDLES: [[i32; 2]; 8] = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];
/// The two corners of each side: top, right, bottom, left.
const SIDES: [[usize; 2]; 4] = [[0, 1], [1, 2], [2, 3], [3, 0]];
/// How near a handle the pointer has to be, and how far beside the box it still turns it, in points of the screen.
const NEAR: f32 = 14.0;
const TURN_NEAR: f32 = 48.0;
/// How far past each corner there is a handle to turn it, in points of the screen.
pub const TURN_OUT: f32 = 20.0;
/// What a turn goes in steps of while Shift is held, in degrees.
const TURN_STEP: f32 = 15.0;
/// A stroke of Liquify lays many dabs, so each has only this part of its strength. Held still, it goes on like so many a second.
const DAB: f32 = 0.3;
const DABS_A_SECOND: f32 = 20.0;
/// The way between two dabs, as a part of how wide the brush is.
const DAB_STEP: f32 = 0.15;

/// What the handles do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Mode {
    /// They stretch the box.
    #[default]
    Free,
    /// They move a side along itself.
    Skew,
    /// They take a corner or a side anywhere.
    Distort,
    /// They take a corner anywhere, and those beside it the other way.
    Perspective,
    /// They are the points of a grid that bends it.
    Warp,
    /// A brush pushes its pixels about.
    Liquify,
}

/// What the pointer took hold of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grab {
    Move,
    Turn,
    /// A handle that stretches it, one of [`HANDLES`].
    Stretch([i32; 2]),
    /// A corner, one of [`CORNERS`].
    Corner(usize),
    /// A side: top, right, bottom, left.
    Side(usize),
    /// A point of the grid, row by row.
    Point(usize),
    Liquify,
}

/// The brush of Liquify.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tip {
    pub does: Does,
    /// How wide it is, in pixels of the canvas.
    pub size: f32,
    /// From 0 to 1.
    pub strength: f32,
}

/// Where the pointer is and what is held with it.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    /// On the canvas.
    pub at: Point,
    pub shift: bool,
    pub alt: bool,
    pub tip: Tip,
}

/// A drag that is going on.
#[derive(Clone, Debug)]
pub struct Held {
    pub grab: Grab,
    /// How the piece lay when it began.
    from: Pose,
    /// Where it began. Liquify: where the last dab was.
    at: Point,
    /// Whether the brush works the other way.
    reverse: bool,
}

fn far(a: Point, b: Point) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// How far a point is from a line between two others.
fn far_from_line(at: Point, [a, b]: [Point; 2]) -> f32 {
    let way = [b[0] - a[0], b[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let part = if long <= f32::EPSILON { 0.0 } else { (((at[0] - a[0]) * way[0] + (at[1] - a[1]) * way[1]) / long).clamp(0.0, 1.0) };
    far(at, [a[0] + way[0] * part, a[1] + way[1] * part])
}

impl Transform {
    /// Where a handle is: a corner, the middle of a side, or that of the box. It stays on a box that was pulled out of shape.
    pub fn handle(&self, [x, y]: [i32; 2]) -> Point {
        let corners = self.corners();
        let (across, down) = ((x + 1) as f32 / 2.0, (y + 1) as f32 / 2.0);
        let between = |a: Point, b: Point, part: f32| [0, 1].map(|n| a[n] + (b[n] - a[n]) * part);
        between(between(corners[0], corners[1], across), between(corners[3], corners[2], across), down)
    }

    /// The middle of a side.
    fn side(&self, side: usize) -> Point {
        let [a, b] = SIDES[side].map(|corner| self.corners()[corner]);
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    }

    /// The handle that turns it, so far past a corner.
    pub fn turn_handle(&self, corner: [i32; 2], out: f32) -> Point {
        let at = self.handle(corner);
        let way = [0, 1].map(|n| at[n] - self.pose.middle[n]);
        let long = far(way, [0.0; 2]).max(f32::EPSILON);
        [0, 1].map(|n| at[n] + way[n] / long * out)
    }

    /// The handles that are shown now, and what each of them is.
    pub fn handles(&self) -> Vec<(Grab, Point)> {
        let corners = || self.corners().into_iter().enumerate().map(|(n, at)| (Grab::Corner(n), at));
        let sides = || (0..SIDES.len()).map(|n| (Grab::Side(n), self.side(n)));
        match self.mode {
            Mode::Free => HANDLES.iter().map(|handle| (Grab::Stretch(*handle), self.handle(*handle))).collect(),
            Mode::Skew => sides().collect(),
            Mode::Distort => corners().chain(sides()).collect(),
            Mode::Perspective => corners().collect(),
            Mode::Warp => self.grid(1).points.into_iter().enumerate().map(|(n, at)| (Grab::Point(n), at)).collect(),
            Mode::Liquify => vec![],
        }
    }

    /// The line round the piece.
    pub fn outline(&self) -> Vec<Point> {
        if !self.is_bent() {
            return self.corners().to_vec();
        }
        let grid = self.grid(FINE);
        let last = grid.side - 1;
        let top = (0..last).map(|n| [n, 0]);
        let right = (0..last).map(|n| [last, n]);
        let bottom = (1..=last).rev().map(|n| [n, last]);
        let left = (1..=last).rev().map(|n| [0, n]);
        top.chain(right).chain(bottom).chain(left).map(|[x, y]| grid.points[y * grid.side + x]).collect()
    }

    /// What a press on the canvas takes hold of. `zoom` is how many points of the screen a pixel of the canvas has. None is away
    /// from the box.
    pub fn grab(&self, at: Point, zoom: f32) -> Option<Grab> {
        if let Some(held) = &self.held {
            return Some(held.grab);
        }
        if self.mode == Mode::Liquify {
            return Some(Grab::Liquify);
        }
        let is_near = |to: Point| far(at, to) * zoom <= NEAR;
        if let Some((grab, _)) = self.handles().into_iter().find(|(_, to)| is_near(*to)) {
            return Some(grab);
        }
        if CORNERS.iter().any(|corner| is_near(self.turn_handle(*corner, TURN_OUT / zoom))) {
            return Some(Grab::Turn);
        }
        let corners = self.corners();
        let line = |n: usize| [corners[n], corners[(n + 1) % corners.len()]];
        // On the same side of all four lines.
        let ways = [0, 1, 2, 3].map(|n| {
            let [a, b] = line(n);
            (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
        });
        let is_in = match self.is_bent() {
            true => self.on_piece(at).is_some(),
            false => ways.iter().all(|way| *way >= 0.0) || ways.iter().all(|way| *way <= 0.0),
        };
        if is_in {
            return Some(Grab::Move);
        }
        let near = (0..corners.len()).map(|n| far_from_line(at, line(n))).fold(f32::MAX, f32::min);
        (near * zoom <= TURN_NEAR).then_some(Grab::Turn)
    }

    /// Begins a drag.
    pub fn press(&mut self, grab: Grab, drag: &Drag) {
        self.held = Some(Held { grab, from: self.pose.clone(), at: drag.at, reverse: drag.alt });
        if grab == Grab::Liquify && drag.tip.does != Does::Push {
            self.liquify([drag.at; 2], &drag.tip, drag.tip.strength * DAB, drag.alt);
        }
    }

    /// Goes on with it.
    pub fn drag(&mut self, drag: &Drag) {
        let Some(mut held) = self.held.take() else { return };
        if held.grab == Grab::Liquify {
            let tip = &drag.tip;
            let step = (tip.size * DAB_STEP).max(1.0);
            let strength = if tip.does == Does::Push { tip.strength } else { tip.strength * DAB };
            loop {
                let (from, long) = (held.at, far(held.at, drag.at));
                if long < step {
                    break;
                }
                let to = [0, 1].map(|n| from[n] + (drag.at[n] - from[n]) * step / long);
                self.liquify([from, to], tip, strength, drag.alt);
                held.at = to;
            }
            held.reverse = drag.alt;
        } else {
            self.pull(&held, drag);
        }
        self.held = Some(held);
    }

    /// Liquify goes on while the brush is held still. True when it did something. `seconds` is the time since the last call.
    pub fn hold(&mut self, tip: &Tip, seconds: f32) -> bool {
        let Some(held) = self.held.clone().filter(|held| held.grab == Grab::Liquify && tip.does != Does::Push) else { return false };
        self.liquify([held.at; 2], tip, tip.strength * DAB * DABS_A_SECOND * seconds, held.reverse);
        true
    }

    /// Ends the drag, with what it did so far.
    pub fn let_go(&mut self) {
        self.held = None;
    }

    /// What a drag does with the box, from how that lay when it began.
    fn pull(&mut self, held: &Held, drag: &Drag) {
        let (from, at) = (&held.from, drag.at);
        // How far the pointer went along the sides of the box.
        let [end, start] = [at, held.at].map(|at| turned([0, 1].map(|n| at[n] - from.middle[n]), -from.turn));
        let by = [end[0] - start[0], end[1] - start[1]];
        let mut pose = from.clone();
        let mut pull = |corner: usize, by: Point| (0..2).for_each(|n| pose.pulls[corner][n] += by[n]);
        match held.grab {
            Grab::Liquify => return,
            Grab::Move => pose.middle = [0, 1].map(|n| from.middle[n] + at[n] - held.at[n]),
            Grab::Turn => {
                let [now, then] = [at, held.at].map(|at| (at[1] - from.middle[1]).atan2(at[0] - from.middle[0]));
                let turn = from.turn + (now - then).to_degrees();
                pose.turn = one_turn(if drag.shift { (turn / TURN_STEP).round() * TURN_STEP } else { turn });
            }
            Grab::Corner(corner) => {
                pull(corner, by);
                if self.mode == Mode::Perspective {
                    pull(corner ^ 1, [-by[0], 0.0]);
                    pull(3 - corner, [0.0, -by[1]]);
                }
            }
            Grab::Side(side) => {
                let slides = self.mode == Mode::Skew;
                let by = match (slides, side % 2) {
                    (false, _) => by,
                    (true, 0) => [by[0], 0.0],
                    (true, _) => [0.0, by[1]],
                };
                SIDES[side].into_iter().for_each(|corner| pull(corner, by));
                if slides && drag.alt {
                    SIDES[(side + 2) % 4].into_iter().for_each(|corner| pull(corner, by.map(|v| -v)));
                }
            }
            Grab::Point(point) => {
                // Half the box keeps its sign, for one that is mirrored.
                let half = self.half().map(|half| half.abs().max(f32::EPSILON).copysign(half));
                if let Some(to) = pose.grid.points.get_mut(point) {
                    (0..2).for_each(|n| to[n] += by[n] / half[n]);
                }
            }
            Grab::Stretch(handle) => {
                let size = self.size();
                let was = [0, 1].map(|n| size[n] * from.scale[n]);
                // Past the other side it is mirrored.
                let both = if drag.alt { 2.0 } else { 1.0 };
                let mut now = [0, 1].map(|n| was[n] + by[n] * handle[n] as f32 * both);
                if drag.shift && handle[0] != 0 && handle[1] != 0 {
                    let parts = [0, 1].map(|n| now[n] / was[n]);
                    let larger = parts[0].abs().max(parts[1].abs());
                    now = [0, 1].map(|n| was[n] * larger * parts[n].signum());
                }
                self.pose = pose;
                self.rescale([0, 1].map(|n| now[n] / size[n]));
                let off = [0, 1].map(|n| match drag.alt {
                    true => 0.0,
                    false => handle[n] as f32 * (size[n] * self.pose.scale[n] - was[n]) / 2.0,
                });
                let by = turned(off, from.turn);
                self.pose.middle = [0, 1].map(|n| from.middle[n] + by[n]);
                return;
            }
        }
        self.pose = pose;
    }
}
