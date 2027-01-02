//! Free transform: a piece of a layer in a box that can be moved, turned, stretched, pulled out of shape and bent. The layer is
//! drawn anew from what was lifted after each change, so nothing gets worse on the way.

mod drag;
mod history;

use std::sync::Arc;

use kiln_layers::corners::{self, Point, point_by, to_corners};
use kiln_layers::resample::{Moved, Rows, moved_onto};
use kiln_layers::turns::mirrored;
use kiln_layers::{Area, Pixels};

use crate::bend::Grid;
use crate::liquify::Field;
use crate::piece::{Piece, clear_in, lay_in};
use crate::selection::Selection;

pub use drag::{CORNERS, Drag, Grab, HANDLES, Mode, TURN_OUT, Tip};
use history::History;

/// The box is never made smaller than this part of the piece, or it could not be made larger again.
const LEAST: f32 = 0.02;
/// How many pieces of a line there are between two points of a grid, so that it looks round.
pub const FINE: usize = 8;

/// How the piece lies. Undo inside the box goes back to one of these.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// The middle of the box on the canvas.
    pub middle: Point,
    /// Below zero, it is mirrored.
    pub scale: [f32; 2],
    /// In degrees, clockwise.
    pub turn: f32,
    /// Mixes pixels. Without, they stay hard, for pixel art.
    pub smooth: bool,
    /// How far each corner was pulled from where it would be, in pixels of the canvas along the sides of the box. From the upper
    /// left one on, clockwise.
    pub pulls: [Point; 4],
    /// How far each point of the grid that bends it was pulled, in halves of the box.
    pub grid: Grid,
    /// What Liquify did.
    pub field: Option<Field>,
    /// Mirrored left to right, and top to bottom.
    pub flipped: [bool; 2],
}

/// A piece of a layer that is being transformed.
#[derive(Clone, Debug)]
pub struct Transform {
    /// The layer before.
    before: Pixels,
    /// What was lifted. None for a picture that came from somewhere else.
    source: Option<Selection>,
    /// The piece as it was lifted, and how much of it was selected, as opacity.
    lifted: [Pixels; 2],
    /// The same, mirrored as the pose says.
    piece: [Pixels; 2],
    pub mode: Mode,
    pose: Pose,
    history: History,
    held: Option<drag::Held>,
    /// The piece once more, as Liquify reads it.
    rows: Option<Arc<Rows>>,
    /// The piece as Liquify left it.
    image: Option<Pixels>,
    /// What Liquify changed of the piece since the layer was drawn the last time.
    patch: Area,
    /// The layer as it was drawn the last time, in which pose, and where the corner of the piece is when that lies as it is.
    drawn: Option<(Pixels, Pose, [i32; 2])>,
}

/// Turns a point round the corner of the canvas, clockwise.
fn turned([x, y]: Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

/// Between -180 and 180 degrees.
fn one_turn(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

fn least_scale(scale: f32) -> f32 {
    if scale.abs() < LEAST { LEAST.copysign(scale) } else { scale }
}

impl Transform {
    /// Lifts what is selected from a layer. None when nothing of it is on the canvas. `grid` is how many points each side of the
    /// grid has, and `smooth` whether it mixes pixels at first.
    pub fn of_selection(layer: &Pixels, selection: &Selection, grid: usize, smooth: bool) -> Option<Transform> {
        let source = selection.on(layer.size())?;
        let piece = Piece::of(layer, &source);
        let mut mask = Pixels::filled(piece.pixels.size(), [u8::MAX; 4]);
        if !source.is_rectangle() {
            let cover = source.covers(source.area()).into_iter().map(|much| [u8::MAX, u8::MAX, u8::MAX, much]);
            mask = Pixels::from_rows(mask.size(), &cover.collect::<Vec<_>>())?;
        }
        let area = source.area();
        let middle = [area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0];
        Some(Transform::new(layer, Some(source), [piece.pixels, mask], (middle, 1.0, smooth), grid))
    }

    /// A picture from somewhere else, in the middle of the layer, and not larger than that.
    pub fn of_picture(layer: &Pixels, picture: Pixels, grid: usize) -> Transform {
        let [own, all] = [picture.size(), layer.size()].map(|size| size.map(|side| side.max(1) as f32));
        let fit = (all[0] / own[0]).min(all[1] / own[1]).min(1.0);
        let mask = Pixels::filled(picture.size(), [u8::MAX; 4]);
        Transform::new(layer, None, [picture, mask], (all.map(|side| side / 2.0), fit, true), grid)
    }

    fn new(layer: &Pixels, source: Option<Selection>, lifted: [Pixels; 2], lies: (Point, f32, bool), grid: usize) -> Transform {
        let (middle, scale, smooth) = lies;
        let pose = Pose {
            middle,
            scale: [scale; 2],
            turn: 0.0,
            smooth,
            pulls: [[0.0; 2]; 4],
            grid: Grid::flat(grid),
            field: None,
            flipped: [false; 2],
        };
        Transform {
            before: layer.clone(),
            source,
            piece: lifted.clone(),
            lifted,
            mode: Mode::Free,
            history: History::new(pose.clone()),
            pose,
            held: None,
            rows: None,
            image: None,
            patch: Area::default(),
            drawn: None,
        }
    }

    /// The layer as it was before.
    pub fn before(&self) -> &Pixels {
        &self.before
    }

    pub fn pose(&self) -> &Pose {
        &self.pose
    }

    /// How large the piece was when it was lifted.
    pub fn size(&self) -> [f32; 2] {
        self.lifted[0].size().map(|side| side as f32)
    }

    /// Changes the pose, as one step of undo once [`Transform::settle`] is called.
    pub fn change(&mut self, change: impl FnOnce(&mut Pose)) {
        let mut pose = self.pose.clone();
        change(&mut pose);
        pose.scale = pose.scale.map(least_scale);
        pose.turn = one_turn(pose.turn);
        self.set(pose);
    }

    /// Takes another pose, with the piece mirrored as it says.
    fn set(&mut self, pose: Pose) {
        if pose.flipped != self.pose.flipped {
            self.piece = [0, 1].map(|n| {
                let across = if pose.flipped[0] { mirrored(&self.lifted[n], true) } else { self.lifted[n].clone() };
                if pose.flipped[1] { mirrored(&across, false) } else { across }
            });
            self.rows = None;
        }
        if pose.flipped != self.pose.flipped || pose.field != self.pose.field || pose.smooth != self.pose.smooth {
            (self.image, self.drawn) = (None, None);
        }
        self.pose = pose;
    }

    /// Mirrors the piece in its box: left to right, or top to bottom.
    pub fn flip(&mut self, left_right: bool) {
        self.change(|pose| {
            let way = usize::from(!left_right);
            pose.flipped[way] = !pose.flipped[way];
            pose.field = pose.field.as_ref().map(|field| field.flipped(left_right));
        });
    }

    /// Scales the box. What its corners were pulled by is in pixels of the canvas, so it grows along.
    pub fn rescale(&mut self, to: [f32; 2]) {
        self.change(|pose| {
            let was = pose.scale;
            pose.scale = to.map(least_scale);
            let by = [0, 1].map(|n| pose.scale[n] / was[n]);
            pose.pulls = pose.pulls.map(|pull| [pull[0] * by[0], pull[1] * by[1]]);
        });
    }

    /// Whether a drag is going on.
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Notes what changed as one step of undo. To be called when nothing is pressed any more.
    pub fn settle(&mut self) {
        if self.held.is_none() {
            self.history.note(&self.pose);
        }
    }

    /// Takes back the last change, or brings one back. False when there is none.
    pub fn step(&mut self, back: bool) -> bool {
        self.let_go();
        self.settle();
        let pose = if back { self.history.back() } else { self.history.forward() };
        pose.map(|pose| self.set(pose)).is_some()
    }

    /// Half the box across and down, from its middle.
    fn half(&self) -> [f32; 2] {
        let size = self.size();
        [0, 1].map(|n| size[n] * self.pose.scale[n] / 2.0)
    }

    /// Where a point of the box, from its middle, is on the canvas.
    fn on_canvas(&self, at: Point) -> Point {
        let by = turned(at, self.pose.turn);
        [0, 1].map(|n| self.pose.middle[n] + by[n])
    }

    /// The four corners on the canvas, from the upper left one on, clockwise.
    pub fn corners(&self) -> [Point; 4] {
        let half = self.half();
        [0, 1, 2, 3].map(|corner| {
            let pull = self.pose.pulls[corner];
            self.on_canvas([0, 1].map(|n| CORNERS[corner][n] as f32 * half[n] + pull[n]))
        })
    }

    /// Whether no corner was pulled.
    pub fn is_plain(&self) -> bool {
        self.pose.pulls == [[0.0; 2]; 4]
    }

    /// Whether the grid bends it.
    pub fn is_bent(&self) -> bool {
        !self.pose.grid.is_flat()
    }

    /// Whether the piece is as large as it was, and straight.
    fn is_straight(&self) -> bool {
        self.pose.turn == 0.0 && self.pose.scale == [1.0; 2] && self.is_plain() && !self.is_bent()
    }

    /// Whether the box is not as it was opened.
    pub fn is_changed(&self) -> bool {
        let is_there = |source: &Selection| {
            let area = source.area();
            self.pose.middle == [area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0]
        };
        !self.is_straight() || self.pose.flipped != [false; 2] || self.pose.field.is_some() || !self.source.as_ref().is_some_and(is_there)
    }

    /// The grid on the canvas, with so many steps between two of its points.
    pub fn grid(&self, steps: usize) -> Grid {
        let side = (self.pose.grid.side - 1) * steps.max(1) + 1;
        let (corners, half) = (self.corners(), self.half());
        let way = to_corners(&corners);
        let places = (0..side * side).map(|n| [n % side, n / side].map(|at| at as f32 / (side - 1) as f32));
        let points = places.map(|place| {
            let (at, pull) = (point_by(way, &corners, place), self.pose.grid.at(place));
            let by = turned([pull[0] * half[0], pull[1] * half[1]], self.pose.turn);
            [at[0] + by[0], at[1] + by[1]]
        });
        Grid { side, points: points.collect() }
    }

    /// Where a point of the canvas is on the piece, in its pixels. None beside it when it is bent.
    pub fn on_piece(&self, at: Point) -> Option<Point> {
        let size = self.size();
        if self.is_plain() && !self.is_bent() {
            let from = turned([0, 1].map(|n| at[n] - self.pose.middle[n]), -self.pose.turn);
            return Some([0, 1].map(|n| from[n] / self.pose.scale[n] + size[n] / 2.0));
        }
        let place = if self.is_bent() { self.grid(FINE).place_in(at) } else { corners::place_in(&self.corners(), at) };
        place.map(|place| [0, 1].map(|n| place[n] * size[n]))
    }

    /// Where the box takes a point of the canvas along that was there before.
    pub fn carried(&self, at: Point) -> Point {
        let Some(source) = &self.source else { return at };
        let (area, size) = (source.area(), self.size());
        let from = [area.x, area.y];
        let place = [0, 1].map(|n| {
            let part = (at[n] - from[n] as f32) / size[n].max(1.0);
            if self.pose.flipped[n] { 1.0 - part } else { part }
        });
        corners::point_in(&self.corners(), place)
    }

    /// A picture as large as the piece, as it lies now, on a canvas.
    fn laid(&self, picture: &Pixels) -> Pixels {
        let (canvas, size) = (self.before.size(), self.size());
        let Pose { middle, scale, turn, smooth, .. } = self.pose;
        if self.is_bent() {
            self.grid(FINE).stretch(picture, smooth, canvas)
        } else if self.is_plain() {
            moved_onto(picture, &Moved { by: [0, 1].map(|n| middle[n] - size[n] / 2.0), scale, turn, smooth }, canvas)
        } else {
            corners::stretched(picture, &self.corners(), smooth, canvas)
        }
    }

    /// Draws the layer with the piece as it lies now.
    pub fn draw(&mut self) -> Pixels {
        // While Liquify works on a piece that lies straight, only what it changed is drawn.
        let still = |drawn: &Pose| Pose { field: None, ..drawn.clone() } == Pose { field: None, ..self.pose.clone() };
        let patch = std::mem::take(&mut self.patch);
        let part = match &self.drawn {
            Some((layer, pose, _)) if pose == &self.pose && patch.is_empty() => return layer.clone(),
            Some((layer, pose, at)) if !patch.is_empty() && self.is_straight() && still(pose) => {
                let image = self.image.clone();
                let area = Area { x: patch.x + at[0], y: patch.y + at[1], ..patch }.meet(&self.before.area());
                image.map(|image| (layer.clone(), Piece { at: *at, pixels: image }, area))
            }
            _ => None,
        };
        let (layer, at) = match part {
            Some((mut layer, piece, area)) => {
                let before = &self.before;
                layer.change(area, |part, square| {
                    let from = before.square(part.square);
                    for (_, row) in part.rows() {
                        match from {
                            Some(from) => square[row.clone()].copy_from_slice(&from[row]),
                            None => square[row].fill(before.empty()),
                        }
                    }
                });
                if let Some(source) = &self.source {
                    clear_in(&mut layer, area, source);
                }
                lay_in(&mut layer, area, &piece);
                layer.tidy(area);
                (layer, piece.at)
            }
            None => self.draw_all(),
        };
        self.drawn = Some((layer.clone(), self.pose.clone(), at));
        layer
    }

    fn draw_all(&mut self) -> (Pixels, [i32; 2]) {
        let size = self.size();
        let at = [0, 1].map(|n| (self.pose.middle[n] - size[n] / 2.0).round() as i32);
        // A piece with a soft edge would not be the same after it was taken out and laid back.
        if !self.is_changed() {
            return (self.before.clone(), at);
        }
        let mut layer = self.before.clone();
        if let Some(source) = &self.source {
            clear_in(&mut layer, source.area(), source);
        }
        let image = match &self.pose.field {
            Some(field) => self.image.get_or_insert_with(|| field.through(&self.piece[0], self.pose.smooth)).clone(),
            None => self.piece[0].clone(),
        };
        let piece = if self.is_straight() { Piece { at, pixels: image } } else { Piece { at: [0; 2], pixels: self.laid(&image) } };
        lay_in(&mut layer, piece.area(), &piece);
        layer.tidy(layer.area());
        (layer, at)
    }

    /// What is selected after it: what was lifted, moved and bent like the pixels. None when nothing of it is on the canvas.
    pub fn selection(&self) -> Option<Selection> {
        if !self.is_changed() {
            return self.source.clone();
        }
        let mask = match &self.pose.field {
            Some(field) => field.through(&self.piece[1], self.pose.smooth),
            None => self.piece[1].clone(),
        };
        Selection::of_pixels(&self.laid(&mask))
    }

    /// Stamps the Liquify brush between two points of the canvas.
    fn liquify(&mut self, [from, to]: [Point; 2], tip: &Tip, strength: f32, reverse: bool) {
        let Some(at) = self.on_piece(to) else { return };
        let push = self.on_piece(from).map_or([0.0; 2], |from| [at[0] - from[0], at[1] - from[1]]);
        let scale = self.pose.scale.map(f32::abs).iter().sum::<f32>() / 2.0;
        let dab = crate::liquify::Dab { does: tip.does, at, radius: tip.size / 2.0 / scale.max(LEAST), strength, push, reverse };
        let piece = &self.piece[0];
        let rows = self.rows.get_or_insert_with(|| Arc::new(Rows::new(piece)));
        let mut field = self.pose.field.clone().unwrap_or_else(|| Field::new(piece.size()));
        let changed = field.dab(&dab);
        if changed.is_empty() {
            return;
        }
        match &mut self.image {
            Some(image) => field.draw(rows, self.pose.smooth, changed, image),
            // The layer is drawn whole once: until now, the piece may not have been taken out of it at all.
            None => (self.image, self.drawn) = (Some(field.through(piece, self.pose.smooth)), None),
        }
        self.patch = self.patch.join(&changed);
        self.pose.field = Some(field);
    }
}
