//! Fits islands onto the square sheet. Each falls down the sheet until it rests on what lies there already, by its own
//! outline and not by a box around it.
use super::{Mesh, bounds};
use glam::{DVec2, Vec2};
use rayon::prelude::*;
use std::collections::BTreeSet;

/// The columns that outlines are measured in: this many, or more for many small islands.
const COLUMNS: f64 = 256.0;
const COLUMNS_EACH: f64 = 12.0;
const MOST_COLUMNS: f64 = 1024.0;
/// The most space between islands, as a share of the side of the sheet.
pub const MOST_MARGIN: f32 = 0.1;
/// The widths that are tried, as shares of the side of a sheet that would be filled completely.
const WIDTHS: [f64; 10] = [1.0, 1.05, 1.1, 1.15, 1.2, 1.25, 1.3, 1.4, 1.5, 1.7];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pack {
    /// The space between islands and around them all, as a share of the side of the sheet.
    pub margin: f32,
    /// Whether islands may be turned by quarters.
    pub turn: bool,
}
impl Default for Pack {
    fn default() -> Pack {
        Pack { margin: 0.004, turn: true }
    }
}

/// An island with its lowest corner at the origin.
pub struct Shape {
    sides: Vec<[DVec2; 2]>,
    low: DVec2,
    size: DVec2,
}
impl Shape {
    pub fn new(loops: &[Vec<usize>], at: &[DVec2]) -> Shape {
        let sides: Vec<[DVec2; 2]> = loops.iter().flat_map(|l| (0..l.len()).map(|i| [at[l[i]], at[l[(i + 1) % l.len()]]])).collect();
        let low = sides.iter().map(|s| s[0]).reduce(DVec2::min).unwrap_or_default();
        let high = sides.iter().map(|s| s[0]).reduce(DVec2::max).unwrap_or_default();
        Shape { sides, low, size: high - low }
    }
    fn turned(&self, quarter: bool) -> DVec2 {
        if quarter { DVec2::new(self.size.y, self.size.x) } else { self.size }
    }
    fn put(&self, p: DVec2, quarter: bool) -> DVec2 {
        let p = p - self.low;
        if quarter { DVec2::new(self.size.y - p.y, p.x) } else { p }
    }
    /// The lowest and the highest place in each column.
    fn outline(&self, quarter: bool, column: f64) -> Vec<(f64, f64)> {
        let count = ((self.turned(quarter).x / column).ceil() as usize).max(1);
        let mut out = vec![(f64::MAX, f64::MIN); count];
        for side in &self.sides {
            let [a, b] = side.map(|p| self.put(p, quarter));
            let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
            let (first, last) = ((a.x / column) as usize, ((b.x / column) as usize).min(count - 1));
            for (k, (low, high)) in out.iter_mut().enumerate().take(last + 1).skip(first.min(count - 1)) {
                let at = |x: f64| if b.x - a.x > 1e-12 { a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) } else { a.y };
                let ends = if b.x - a.x > 1e-12 { [at(k as f64 * column), at((k + 1) as f64 * column)] } else { [a.y, b.y] };
                *low = low.min(ends[0]).min(ends[1]);
                *high = high.max(ends[0]).max(ends[1]);
            }
        }
        out
    }
}

/// Where an island goes.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    low: DVec2,
    size: DVec2,
    quarter: bool,
    to: DVec2,
    scale: f64,
}
impl Spot {
    pub fn place(&self, p: DVec2) -> DVec2 {
        let p = p - self.low;
        let p = if self.quarter { DVec2::new(self.size.y - p.y, p.x) } else { p };
        (p + self.to) * self.scale
    }
}

/// Puts islands side by side on the whole sheet, all at one scale.
pub fn pack(shapes: &[Shape], how: &Pack) -> Vec<Spot> {
    let total: f64 = shapes.iter().map(|s| s.size.x * s.size.y).sum();
    let longest = shapes.iter().map(|s| if how.turn { s.size.min_element() } else { s.size.x }).fold(0.0, f64::max);
    let ideal = total.sqrt().max(longest).max(1e-9);
    let margin = f64::from(how.margin.clamp(0.0, MOST_MARGIN));
    // The space is a share of a side that is known only afterwards, so the first try is for that.
    let best = |gap: f64| WIDTHS.par_iter().map(|w| fall(shapes, how.turn, longest.max(ideal * w), gap)).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some(first) = best(margin * ideal * 1.2) else { return vec![] };
    let gap = margin * first.1 / (1.0 - 2.0 * margin);
    let (spots, side) = best(gap).unwrap_or(first);
    let scale = 1.0 / (side + 2.0 * gap).max(1e-9);
    let edge = DVec2::splat(gap);
    shapes.iter().zip(spots).map(|(s, (to, quarter))| Spot { low: s.low, size: s.size, quarter, to: to + edge, scale }).collect()
}
/// Lets the islands fall into a strip, the tallest first. Answers their places and the side of the square around them.
fn fall(shapes: &[Shape], turn: bool, width: f64, gap: f64) -> (Vec<(DVec2, bool)>, f64) {
    let count = (COLUMNS_EACH * (shapes.len() as f64).sqrt()).clamp(COLUMNS, MOST_COLUMNS) as usize;
    let column = width / count as f64;
    let beside = (gap / column).ceil() as usize;
    let mut order: Vec<usize> = (0..shapes.len()).collect();
    let tall = |i: &usize| if turn { shapes[*i].size.max_element() } else { shapes[*i].size.y };
    order.sort_by(|a, b| tall(b).total_cmp(&tall(a)).then(a.cmp(b)));
    let mut ground = vec![0.0f64; count];
    let mut places = vec![(DVec2::ZERO, false); shapes.len()];
    let (mut wide, mut high) = (0.0f64, 0.0f64);
    for i in order {
        let shape = &shapes[i];
        let mut best: Option<(f64, f64, usize, bool, f64, Vec<(f64, f64)>)> = None;
        for quarter in [false, true] {
            let size = shape.turned(quarter);
            let fits = size.x <= width * (1.0 + 1e-9);
            if !fits && (turn || quarter) || quarter && !turn {
                continue;
            }
            let outline = shape.outline(quarter, column);
            for x in 0..=count.saturating_sub(outline.len()) {
                let under = &ground[x..count.min(x + outline.len())];
                let y = under.iter().zip(&outline).map(|(g, o)| g - o.0).fold(0.0, f64::max);
                let top = y + size.y;
                if best.as_ref().is_some_and(|b| top > b.0) {
                    continue;
                }
                // Of the places that are as low, the one that leaves the least empty beneath.
                let empty: f64 = under.iter().zip(&outline).map(|(g, o)| y + o.0 - g).sum();
                if best.as_ref().is_none_or(|b| (top, empty) < (b.0, b.1)) {
                    best = Some((top, empty, x, quarter, y, outline.clone()));
                }
            }
        }
        let Some((top, _, x, quarter, y, outline)) = best else { continue };
        for (k, (_, highest)) in outline.iter().enumerate() {
            let near = (x + k).saturating_sub(beside)..(x + k + beside + 1).min(count);
            ground[near].iter_mut().for_each(|g| *g = g.max(y + highest + gap));
        }
        let left = x as f64 * column;
        places[i] = (DVec2::new(left, y), quarter);
        wide = wide.max(left + shape.turned(quarter).x);
        high = high.max(top);
    }
    (places, wide.max(high))
}

impl Mesh {
    /// Packs whole islands: those with one of the faces in them. `same_size`: first gives all the same detail.
    pub fn pack_uv(&self, places: &mut [Vec2], faces: &BTreeSet<u32>, how: &Pack, same_size: bool) {
        let islands: Vec<Vec<u32>> = self.uv_islands(places).into_iter().filter(|i| i.iter().any(|f| faces.contains(f))).collect();
        if same_size {
            self.same_detail(places, &islands);
        }
        let shapes: Vec<Shape> = islands
            .iter()
            .map(|island| {
                let at: Vec<DVec2> = island.iter().flat_map(|f| self.corners(*f)).map(|c| places[c].as_dvec2()).collect();
                let mut next = 0;
                let loops: Vec<Vec<usize>> = island
                    .iter()
                    .map(|f| {
                        let from = next;
                        next += self.corners(*f).len();
                        (from..next).collect()
                    })
                    .collect();
                Shape::new(&loops, &at)
            })
            .collect();
        for (island, spot) in islands.iter().zip(pack(&shapes, how)) {
            for corner in island.iter().flat_map(|f| self.corners(*f)) {
                places[corner] = spot.place(places[corner].as_dvec2()).as_vec2();
            }
        }
    }
    /// Scales islands about their middles until all show a picture equally large on the mesh.
    pub fn same_detail(&self, places: &mut [Vec2], islands: &[Vec<u32>]) {
        let sizes: Vec<(f32, f32)> = islands
            .iter()
            .map(|island| {
                let flat: f32 = island.iter().map(|f| self.uv_area(places, *f).abs()).sum();
                (flat, island.iter().map(|f| self.face_area(*f).length()).sum())
            })
            .collect();
        let (flat, solid) = sizes.iter().fold((0.0, 0.0), |a, s| (a.0 + s.0, a.1 + s.1));
        for (island, (own_flat, own_solid)) in islands.iter().zip(sizes) {
            let by = (flat / solid * own_solid / own_flat).sqrt();
            if !by.is_finite() || by <= 0.0 {
                continue;
            }
            let corners = || island.iter().flat_map(|f| self.corners(*f));
            let Some((low, high)) = bounds(corners().map(|c| places[c])) else { continue };
            let middle = (low + high) / 2.0;
            corners().for_each(|c| places[c] = middle + (places[c] - middle) * by);
        }
    }
}
