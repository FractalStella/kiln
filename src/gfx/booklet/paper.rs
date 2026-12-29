//! The shape of an open booklet lying on a table: leaves that bend while they turn, the stacks beside them and their
//! shadows. The fold runs along z at x = 0, y is up, and a leaf is `HEIGHT` high. A leaf that is not turned lies at the
//! right (at the left when the booklet reads from right to left).
use super::pages::Face;
use std::f32::consts::PI;
use std::ops::Range;

pub const HEIGHT: f32 = 2.0;

/// How finely a leaf is cut across and along the fold.
const ACROSS: usize = 40;
const ALONG: usize = 10;
/// The thickness of a leaf, more than real so that a thin booklet still has body, and the most a whole stack gets.
const LEAF: f32 = 0.009;
const STACK: f32 = 0.24;
/// How much a turning leaf curls, and how much of that a stiff cover does.
const CURL: f32 = 1.15;
const COVER_CURL: f32 = 0.3;
/// How far the near corner runs ahead of the far one while a leaf turns.
const LEAD: f32 = 0.16;
/// How far from the fold an open page dips, and how much darker it gets there.
const DIP: f32 = 0.16;
const DIP_SHADE: f32 = 0.34;
/// The darkest shadow a turning leaf throws on the page below, and how soft its edge is, in page widths.
const CAST: f32 = 0.42;
const CAST_SOFT: f32 = 0.3;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// `PAGE` or `EDGE`.
    pub kind: f32,
    /// How much light reaches it, from 0 to 1.
    pub light: f32,
}
/// A printed or blank face.
pub const PAGE: f32 = 0.0;
/// The cut edges of a stack; `uv.y` counts leaves.
pub const EDGE: f32 = 1.0;

/// Triangles that wear one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The picture, by its place in the list given to `pages::faces`; None for paper.
    pub picture: Option<usize>,
    pub range: Range<u32>,
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub pieces: Vec<Piece>,
    /// The booklet's extent on the table: the middle and half the width across.
    pub middle: f32,
    pub half: f32,
}

pub struct Booklet<'a> {
    pub faces: &'a [Face],
    /// How far each leaf has turned, from 0 to 1. The first leaves turn first.
    pub turns: &'a [f32],
    /// A page's width over its height.
    pub shape: f32,
    pub right_to_left: bool,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The curve of a leaf from the fold to its edge, `turn` of the way round: `ACROSS + 1` points of x and y.
pub fn curve(turn: f32, width: f32, curl: f32) -> Vec<[f32; 2]> {
    let angle = PI * turn;
    // The edge leads while the leaf is lifted and trails while it falls.
    let bend = curl * (2.0 * PI * turn).sin();
    let step = width / ACROSS as f32;
    let mut at = [0.0f32; 2];
    let mut out = vec![at];
    for k in 0..ACROSS {
        let s = (k as f32 + 0.5) / ACROSS as f32;
        // Never past flat, or the paper would go through the table.
        let a = (angle + bend * (s - 0.5)).clamp(0.0, PI);
        at = [at[0] + a.cos() * step, at[1] + a.sin() * step];
        out.push(at);
    }
    out
}

impl Booklet<'_> {
    fn leaves(&self) -> usize {
        self.turns.len()
    }
    fn width(&self) -> f32 {
        HEIGHT * self.shape
    }
    fn leaf(&self) -> f32 {
        LEAF.min(STACK / self.leaves().max(1) as f32)
    }
    /// How far the pages dip at the fold: not at all while the booklet is shut.
    fn dip(&self) -> f32 {
        let left: f32 = self.turns.iter().sum();
        left.min(self.leaves() as f32 - left).clamp(0.0, 1.0)
    }
    /// Shut, the booklet lies in the middle of the table; open, its fold does.
    fn shift(&self) -> f32 {
        let left: f32 = self.turns.iter().sum();
        let last = self.leaves().saturating_sub(1) as f32;
        self.width() * 0.5 * ((left - last).clamp(0.0, 1.0) - (1.0 - left.clamp(0.0, 1.0)))
    }
    /// Where the fold lies on the table.
    pub fn fold(&self) -> f32 {
        if self.right_to_left { -self.shift() } else { self.shift() }
    }
    /// The height of leaf `i` where it lies, `turn` of the way round, away from the fold.
    fn lies(&self, i: usize, turn: f32) -> f32 {
        let (right, left) = ((self.leaves() - i) as f32 - 0.5, i as f32 + 0.5);
        (right + (left - right) * turn) * self.leaf()
    }
    fn sunk(&self, s: f32) -> f32 {
        1.0 - self.dip() * (-s / (DIP * self.width())).exp()
    }
    /// The points of leaf `i`, a row for each step along the fold from the far edge to the near one.
    fn sheet(&self, i: usize) -> Vec<Vec<[f32; 2]>> {
        let stiff = i == 0 || i + 1 == self.leaves();
        let curl = if stiff { COVER_CURL } else { CURL };
        (0..=ALONG)
            .map(|j| {
                let near = j as f32 / ALONG as f32;
                let turn = smooth(self.turns[i] * (1.0 + LEAD) - LEAD * (1.0 - near));
                let base = self.lies(i, turn);
                let points = curve(turn, self.width(), curl).into_iter().enumerate();
                points.map(|(k, p)| [p[0], p[1] + base * self.sunk(k as f32 / ACROSS as f32 * self.width())]).collect()
            })
            .collect()
    }

    /// What a page lying at `side` (1 right, -1 left) loses at `x` to the leaves in the air: their edges, x and y.
    fn shadow(&self, side: f32, x: f32, flying: &[[f32; 2]]) -> f32 {
        let w = self.width();
        let mut light = 1.0;
        for tip in flying.iter().filter(|t| t[0] * side > 0.0) {
            let reach = tip[0].abs();
            let height = tip[1] * (x / reach).min(1.0);
            let under = smooth((reach - x) / (CAST_SOFT * w) + 0.5);
            light *= 1.0 - CAST * under * (-1.6 * height / w).exp();
        }
        // A leaf that stands up still keeps some light from the page it left.
        light
    }

    pub fn mesh(&self) -> Mesh {
        let mut mesh = Mesh::default();
        let n = self.leaves();
        if n == 0 {
            return mesh;
        }
        let w = self.width();
        let resting_right = self.turns.iter().position(|t| *t <= 0.0);
        let resting_left = self.turns.iter().rposition(|t| *t >= 1.0);
        let in_air: Vec<usize> = (0..n).filter(|i| self.turns[*i] > 0.0 && self.turns[*i] < 1.0).collect();
        let sheets: Vec<(usize, Vec<Vec<[f32; 2]>>)> = in_air.iter().map(|i| (*i, self.sheet(*i))).collect();
        let tips: Vec<[f32; 2]> = sheets.iter().filter_map(|(_, s)| s[ALONG / 2].last().copied()).collect();
        if let Some(i) = resting_right {
            self.face(&mut mesh, i, true, &self.sheet(i), &|x| self.shadow(1.0, x, &tips));
            self.block(&mut mesh, 1.0, n - i);
        }
        if let Some(i) = resting_left {
            self.face(&mut mesh, i, false, &self.sheet(i), &|x| self.shadow(-1.0, x, &tips));
            self.block(&mut mesh, -1.0, i + 1);
        }
        for (i, sheet) in &sheets {
            self.face(&mut mesh, *i, true, sheet, &|_| 1.0);
            self.face(&mut mesh, *i, false, sheet, &|_| 1.0);
        }
        let shift = self.shift();
        for v in &mut mesh.vertices {
            v.pos[0] += shift;
            if self.right_to_left {
                v.pos[0] = -v.pos[0];
                v.normal[0] = -v.normal[0];
            }
        }
        let left: f32 = self.turns.iter().sum();
        let (from, to) = (-w * left.clamp(0.0, 1.0) + shift, w * (n as f32 - left).clamp(0.0, 1.0) + shift);
        mesh.middle = (from + to) * 0.5 * if self.right_to_left { -1.0 } else { 1.0 };
        mesh.half = (to - from) * 0.5;
        mesh
    }

    /// The front (read first) or the back of leaf `i`.
    fn face(&self, mesh: &mut Mesh, i: usize, front: bool, sheet: &[Vec<[f32; 2]>], shadow: &dyn Fn(f32) -> f32) {
        let face = self.faces.get(2 * i + usize::from(!front)).copied().flatten();
        let span = face.map_or([0.0, 1.0], |(_, part)| part.span(self.right_to_left));
        let side = if front { 1.0 } else { -1.0 };
        let gap = self.leaf() * 0.5 * side;
        let first = mesh.vertices.len() as u32;
        for (j, row) in sheet.iter().enumerate() {
            let along = j as f32 / ALONG as f32;
            for (k, p) in row.iter().enumerate() {
                let (a, b) = (row[k.saturating_sub(1)], row[(k + 1).min(ACROSS)]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx.hypot(dy).max(f32::EPSILON);
                let up = [-dy / len, dx / len];
                let s = k as f32 / ACROSS as f32;
                // The front lies right of the fold, so the fold is at the left of its picture; read from right to left
                // everything is mirrored but the pictures.
                let u = if front != self.right_to_left { s } else { 1.0 - s };
                let fold = 1.0 - DIP_SHADE * self.dip() * (-s / (DIP * 0.6)).exp();
                mesh.vertices.push(Vertex {
                    pos: [p[0] + up[0] * gap, p[1] + up[1] * gap, (along - 0.5) * HEIGHT],
                    normal: [up[0] * side, up[1] * side, 0.0],
                    uv: [span[0] + (span[1] - span[0]) * u, along],
                    kind: PAGE,
                    light: fold * shadow(p[0].abs()),
                });
            }
        }
        let start = mesh.indices.len() as u32;
        let row = ACROSS as u32 + 1;
        for j in 0..ALONG as u32 {
            for k in 0..ACROSS as u32 {
                let a = first + j * row + k;
                mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
        mesh.pieces.push(Piece { picture: face.map(|f| f.0), range: start..mesh.indices.len() as u32 });
    }

    /// The cut edges of `leaves` leaves lying at `side`.
    fn block(&self, mesh: &mut Mesh, side: f32, leaves: usize) {
        let w = self.width();
        let top = leaves as f32 * self.leaf();
        let start = mesh.indices.len() as u32;
        let mut quad = |a: [f32; 2], b: [f32; 2], za: f32, zb: f32, normal: [f32; 3]| {
            let first = mesh.vertices.len() as u32;
            for (x, y, z) in [(a[0], 0.0, za), (b[0], 0.0, zb), (b[0], b[1], zb), (a[0], a[1], za)] {
                let uv = [0.0, y / self.leaf()];
                mesh.vertices.push(Vertex { pos: [x * side, y, z], normal, uv, kind: EDGE, light: 1.0 });
            }
            mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        };
        let at = |k: usize| {
            let s = k as f32 / ACROSS as f32 * w;
            [s, top * self.sunk(s)]
        };
        let half = HEIGHT * 0.5;
        for k in 0..ACROSS {
            quad(at(k), at(k + 1), half, half, [0.0, 0.0, 1.0]);
            quad(at(k), at(k + 1), -half, -half, [0.0, 0.0, -1.0]);
        }
        quad(at(ACROSS), at(ACROSS), -half, half, [side, 0.0, 0.0]);
        quad(at(0), at(0), -half, half, [-side, 0.0, 0.0]);
        mesh.pieces.push(Piece { picture: None, range: start..mesh.indices.len() as u32 });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/booklet/paper.rs"]
mod tests;
