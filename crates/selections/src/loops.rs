//! A loop that is filled while it is still being drawn: each new point changes it only in a few squares of the layer.

use std::collections::BTreeMap;

use kiln_layers::corners::Point;
use kiln_layers::{Area, Part, Pixel, Pixels};

use crate::piece::fill;
use crate::selection::{Join, Selection};

/// How a loop is filled.
#[derive(Clone, Copy, Debug)]
pub struct Loop<'a> {
    pub points: &'a [Point],
    /// With soft edges.
    pub smooth: bool,
    /// None as an opacity takes away what is there.
    pub colour: Option<Pixel>,
    pub lock_opacity: bool,
    /// Where anything can change. None is everywhere.
    pub within: Option<&'a Selection>,
}

impl Loop<'_> {
    /// Brings the filled loop up to date, from the layer `before` it. Its first `known` points are in it already.
    pub fn go_on(&self, pixels: &mut Pixels, before: &Pixels, known: usize) {
        for part in changed(pixels, self.points, known) {
            let area = part.area;
            pixels.write(area, &before.read(area));
            let room = self.within.map_or(area, |within| within.area().meet(&area));
            let Some(new) = Selection::in_loop(self.points, room, self.smooth) else { continue };
            let new = match self.within {
                Some(within) => new.joined(within, Join::Both),
                None => Some(new),
            };
            match (new, self.colour) {
                (Some(new), Some(colour)) => fill(pixels, &new, colour, self.lock_opacity),
                (Some(new), None) if !self.lock_opacity => crate::piece::clear(pixels, &new),
                _ => {}
            }
        }
    }
}

/// The squares in which the closed loop through these points is not the one through the first `known` of them. Each new point
/// adds or takes away the triangle that it makes with the point before it and the first one, and nothing else.
fn changed(pixels: &Pixels, points: &[Point], known: usize) -> Vec<Part> {
    let mut parts = BTreeMap::new();
    for n in known.max(2)..points.len() {
        let triangle = [points[0], points[n - 1], points[n]];
        let end = |pick: fn(f32, f32) -> f32, way: usize| pick(pick(triangle[0][way], triangle[1][way]), triangle[2][way]);
        let [x, y] = [0, 1].map(|way| end(f32::min, way).floor() as i32);
        let [right, bottom] = [0, 1].map(|way| end(f32::max, way).ceil() as i32);
        for part in pixels.parts(Area::new(x, y, right - x, bottom - y)) {
            let [left, top] = part.at;
            let [right, bottom] = [left + kiln_layers::SIDE as i32, top + kiln_layers::SIDE as i32];
            let whole = Area::new(left, top, right - left, bottom - top).meet(&pixels.area());
            if reaches(triangle, whole) {
                parts.insert((part.square[1], part.square[0]), whole);
            }
        }
    }
    parts.into_values().flat_map(|area| pixels.parts(area)).collect()
}

/// Whether a triangle may reach into an area: only when a side of one of them has all of the other beyond it, it does not.
fn reaches(triangle: [Point; 3], area: Area) -> bool {
    let [left, top] = [area.x as f32, area.y as f32];
    let [right, bottom] = area.end().map(|side| side as f32);
    let all = |beyond: &dyn Fn(&Point) -> bool| triangle.iter().all(beyond);
    if all(&|at| at[0] < left) || all(&|at| at[0] > right) || all(&|at| at[1] < top) || all(&|at| at[1] > bottom) {
        return false;
    }
    let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
    (0..3).all(|n| {
        let [a, b, c] = [0, 1, 2].map(|next| triangle[(n + next) % 3]);
        let side = |at: Point| (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]);
        let inner = side(c);
        // A flat triangle has no inner side.
        inner == 0.0 || corners.iter().any(|corner| side(*corner) * inner >= 0.0)
    })
}
