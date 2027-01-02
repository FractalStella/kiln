//! Bends a picture by a grid of points.

use kiln_layers::corners::Point;
use kiln_layers::resample::{Rows, straight};
use kiln_layers::{Area, Pixels};

/// The most points that one side of a grid has.
pub const MOST_POINTS: usize = 6;

/// A grid of points, as many across as down, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub side: usize,
    pub points: Vec<Point>,
}

/// A smooth curve through four values, between the two in the middle.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
}

/// The corner of a triangle: which point of the grid it is, and where that is over the picture, from 0 to 1.
type Corner = (usize, Point);

impl Grid {
    /// All points in one place.
    pub fn flat(side: usize) -> Grid {
        Grid { side, points: vec![[0.0; 2]; side * side] }
    }

    /// Whether any point is somewhere else than nowhere.
    pub fn is_flat(&self) -> bool {
        self.points.iter().all(|point| *point == [0.0; 2])
    }

    /// A smooth surface through all points, at a place from 0 to 1 across and down.
    pub fn at(&self, place: Point) -> Point {
        let side = self.side;
        if side < 2 {
            return [0.0; 2];
        }
        let cell = |v: f32| {
            let v = v.clamp(0.0, 1.0) * (side - 1) as f32;
            let first = (v.floor() as usize).min(side - 2);
            (first, v - first as f32)
        };
        let ([column, row], [across, down]) = {
            let [(column, across), (row, down)] = place.map(cell);
            ([column, row], [across, down])
        };
        // Past its edge, the last point goes on.
        let near = |first: usize, n: usize| (first + n).saturating_sub(1).min(side - 1);
        [0, 1].map(|axis| {
            let value = |x: usize, y: usize| self.points[y * side + x][axis];
            let rows = [0, 1, 2, 3].map(|down| curve([0, 1, 2, 3].map(|right| value(near(column, right), near(row, down))), across));
            curve(rows, down)
        })
    }

    /// With another number of points on the same surface.
    pub fn with_side(&self, side: usize) -> Grid {
        let last = side.saturating_sub(1).max(1) as f32;
        let points = (0..side).flat_map(|y| (0..side).map(move |x| [x as f32 / last, y as f32 / last]));
        Grid { side, points: points.map(|place| self.at(place)).collect() }
    }

    /// Two triangles for each cell.
    fn triangles(&self) -> impl DoubleEndedIterator<Item = [Corner; 3]> + use<> {
        let (side, cells) = (self.side, self.side.saturating_sub(1));
        let step = 1.0 / cells.max(1) as f32;
        (0..cells * cells * 2).map(move |n| {
            let (x, y) = (n / 2 % cells, n / 2 / cells);
            let corner = |x: usize, y: usize| (y * side + x, [x as f32 * step, y as f32 * step]);
            match n % 2 {
                0 => [corner(x, y), corner(x + 1, y), corner(x + 1, y + 1)],
                _ => [corner(x, y), corner(x + 1, y + 1), corner(x, y + 1)],
            }
        })
    }

    /// The picture stretched over the grid, on a clear canvas. Where the grid folds, what comes later in it is on top.
    pub fn stretch(&self, picture: &Pixels, smooth: bool, canvas: [u32; 2]) -> Pixels {
        let mut out = Pixels::new(canvas);
        if self.side < 2 || picture.size().contains(&0) {
            return out;
        }
        let triangles: Vec<([Point; 3], [Point; 3])> =
            self.triangles().map(|corners| (corners.map(|corner| self.points[corner.0]), corners.map(|corner| corner.1))).collect();
        let area = around(&self.points).meet(&out.area());
        let whole = Rows::new(picture);
        let rows = if smooth { self.reduced(whole) } else { (whole, [1, 1]) };
        // The whole picture in pixels of the reduced one: no round number when the last step was cut short at the edge.
        let size = [0, 1].map(|n| picture.size()[n] as f32 / rows.1[n] as f32);
        out.change(area, |part, square| {
            let (top, bottom) = (part.area.y, part.area.end()[1]);
            for (at, over) in triangles.iter().filter(|(at, _)| !around(at).meet(&part.area).is_empty()) {
                let covers = around(at);
                for ([x, y], row) in part.rows().filter(|([_, y], _)| (covers.y.max(top)..covers.end()[1].min(bottom)).contains(y)) {
                    for (pixel, x) in square[row].iter_mut().zip(x..).filter(|(_, x)| (covers.x..covers.end()[0]).contains(x)) {
                        let Some(shares) = shares(at, [x as f32 + 0.5, y as f32 + 0.5]) else { continue };
                        let [u, v] = mixed(over, shares);
                        let sample = rows.0.sample(u * size[0], v * size[1], smooth);
                        *pixel = straight(sample, sample[3]);
                    }
                }
            }
        });
        out.tidy(area);
        out
    }

    /// The picture made smaller first when it is drawn at half its size or less, so that no pixel of it is skipped, and by how
    /// much.
    fn reduced(&self, picture: Rows) -> (Rows, [i32; 2]) {
        let (side, last) = (self.side, self.side - 1);
        let long = |place: &dyn Fn(usize) -> usize| {
            (1..side).fold(0.0, |all, n| {
                let [a, b] = [n - 1, n].map(|n| self.points[place(n)]);
                all + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
            })
        };
        let across = (long(&|n| n) + long(&|n| last * side + n)) / 2.0;
        let down = (long(&|n| n * side) + long(&|n| n * side + last)) / 2.0;
        let step = |long: f32, size: i32| ((1.0 / (long / size as f32).max(1e-3)).floor() as i32).clamp(1, size.max(1));
        let steps = [step(across, picture.size[0]), step(down, picture.size[1])];
        (if steps == [1, 1] { picture } else { picture.reduced(steps) }, steps)
    }

    /// Where a point of the canvas is over the picture, from 0 to 1. None beside it.
    pub fn place_in(&self, at: Point) -> Option<Point> {
        self.triangles().rev().find_map(|corners| {
            let shares = shares(&corners.map(|corner| self.points[corner.0]), at)?;
            Some(mixed(&corners.map(|corner| corner.1), shares))
        })
    }
}

/// The whole pixels around some points.
fn around(points: &[Point]) -> Area {
    let end = |pick: fn(f32, f32) -> f32, n: usize| points.iter().map(|point| point[n]).reduce(pick).unwrap_or_default();
    let [left, top] = [0, 1].map(|n| end(f32::min, n).floor() as i32);
    let [right, bottom] = [0, 1].map(|n| end(f32::max, n).ceil() as i32);
    Area::new(left, top, right.saturating_sub(left), bottom.saturating_sub(top))
}

/// How much of each corner of a triangle a point in it has. None beside it, or when the triangle is flat.
fn shares([a, b, c]: &[Point; 3], at: Point) -> Option<[f32; 3]> {
    /// A point on the edge of two triangles is in both, also when counting put it a hair beside them.
    const EDGE: f32 = -1e-4;
    let all = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if all.abs() < 1e-6 {
        return None;
    }
    let of_a = ((b[0] - at[0]) * (c[1] - at[1]) - (b[1] - at[1]) * (c[0] - at[0])) / all;
    let of_b = ((c[0] - at[0]) * (a[1] - at[1]) - (c[1] - at[1]) * (a[0] - at[0])) / all;
    let shares = [of_a, of_b, 1.0 - of_a - of_b];
    shares.iter().all(|share| *share >= EDGE).then_some(shares)
}

fn mixed(corners: &[Point; 3], shares: [f32; 3]) -> Point {
    [0, 1].map(|n| corners[0][n] * shares[0] + corners[1][n] * shares[1] + corners[2][n] * shares[2])
}
