//! Baking: the fine detail of one model as a normal map for a simpler one. From every texel of the simple model a ray goes
//! in from a little outside, and the map gets how the detailed surface it meets leans, as seen from the simple one.
use super::{
    cast::{MOST_REPEATS, inside},
    pick::{Bvh, corner_shares, tri_hit},
};
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use std::{
    collections::HashMap,
    ops::Range,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

/// Rays to each side of a texel.
const FINE: i32 = 2;
/// How many rows of texels are baked in one go: each has its own part of the picture, so nothing has to be kept for later.
const BAND: usize = 16;
/// How far the colours go on past the edge of a part, of the size of the picture, and at least in texels.
const MARGIN: i32 = 128;
const LEAST_MARGIN: i32 = 2;
/// A surface that looks straight out: what a texel without any detail gets.
const FLAT: [u8; 4] = [128, 128, 255, 255];

/// A triangle with the smooth normal of each corner.
#[derive(Clone, Copy)]
pub struct Face {
    pub at: [Vec3; 3],
    pub normal: [Vec3; 3],
}
impl Face {
    fn area(&self) -> Vec3 {
        (self.at[1] - self.at[0]).cross(self.at[2] - self.at[0])
    }
}

/// Where to look for the detail, along the normal of the simple model.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reach {
    pub out: f32,
    pub within: f32,
}

/// The way a picture runs over a surface: to its right, and whether it is mirrored there.
type Across = (Vec3, f32);

/// The picture that is baked, and what lies on it: triangles with their places there, from the top left and 1 across.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub size: (i32, i32),
    /// The simple model.
    pub low: &'a [(Face, [Vec2; 3])],
    /// Of other models, which keep what they have.
    pub others: &'a [[Vec2; 3]],
}
/// Calls `f` for every ray through a triangle on these rows of the picture: with its texel, counted from the first of them,
/// and the shares of the corners there.
fn rays(uv: &[Vec2; 3], (w, h): (i32, i32), rows: &Range<i32>, mut f: impl FnMut(usize, Vec3)) {
    let (low, high) = (uv[0].min(uv[1]).min(uv[2]), uv[0].max(uv[1]).max(uv[2]));
    if !(high - low).cmple(Vec2::splat(MOST_REPEATS)).all() {
        return;
    }
    let at = uv.map(|p| p * Vec2::new((w * FINE) as f32, (h * FINE) as f32));
    // Past its edge the picture begins again.
    for repeat in low.y.floor() as i32..=high.y.floor() as i32 {
        let edge = |row: i32| ((repeat * h + row) * FINE) as f32;
        let (from, to) = (Vec2::new(f32::NEG_INFINITY, edge(rows.start)), Vec2::new(f32::INFINITY, edge(rows.end)));
        inside(&at, from, to, |x, y, s| {
            let row = y.div_euclid(FINE).rem_euclid(h) - rows.start;
            f((row * w + x.div_euclid(FINE).rem_euclid(w)) as usize, s);
        });
    }
}

/// `share` goes up to 1000 while it works. None when `stop` was set.
pub fn normals(picture: Picture, high: &[Face], reach: Reach, share: &AtomicU32, stop: &AtomicBool) -> Option<Baked> {
    let Picture { size, low, others } = picture;
    let (w, h) = size;
    let detail = Detail::new(high);
    let across = tangents(low);
    let done = AtomicU32::new(0);
    let is_stopped = || stop.load(Ordering::Relaxed);
    let seen = |k: usize, s: Vec3| {
        let (face, mix) = (&low[k].0, |v: [Vec3; 3]| v[0] * s.x + v[1] * s.y + v[2] * s.z);
        let (at, normal) = (mix(face.at), mix(face.normal));
        let way = normal.try_normalize()?;
        let leans = detail.normal(at + way * reach.out, -way, reach.out + reach.within);
        let right = mix(across[k].map(|(right, _)| right));
        // As the game does it: the third way comes from the two, before they are made one long.
        let up = normal.cross(right) * across[k][0].1;
        Some(leans.map_or(Vec3::Z, |n| from_axes(n, right, up, normal)))
    };
    let mut sum = vec![(Vec3::ZERO, false); w as usize * h as usize];
    let bands = (h as usize).div_ceil(BAND).max(1) as u32;
    sum.par_chunks_mut(w as usize * BAND).enumerate().for_each(|(band, sum)| {
        let from = (band * BAND) as i32;
        let rows = from..from + (sum.len() / w as usize) as i32;
        for (k, (_, uv)) in low.iter().enumerate() {
            rays(uv, size, &rows, |texel, s| {
                if !is_stopped() {
                    sum[texel].0 += seen(k, s).unwrap_or_default();
                }
            });
        }
        for uv in others {
            rays(uv, size, &rows, |texel, _| sum[texel].1 = true);
        }
        share.store((done.fetch_add(1, Ordering::Relaxed) + 1) * 1000 / bands, Ordering::Relaxed);
    });
    if is_stopped() {
        return None;
    }
    let mut out: Vec<Option<[u8; 4]>> = sum.par_iter().map(|(n, _)| n.try_normalize().map(colour)).collect();
    // Where both lie, this model has it.
    let is_taken = sum.iter().zip(&out).map(|((_, is_taken), px)| *is_taken && px.is_none()).collect();
    go_on(&mut out, size, (w.max(h) / MARGIN).max(LEAST_MARGIN));
    Some(Baked { px: out, is_taken })
}

/// The normal map of one model, on a picture that others can be on too.
pub struct Baked {
    px: Vec<Option<[u8; 4]>>,
    /// Where another model lies.
    is_taken: Vec<bool>,
}
impl Baked {
    /// The whole map. What `was` there stays where this model has nothing.
    pub fn onto(&self, was: Option<&[u8]>) -> Vec<u8> {
        let was = was.filter(|was| was.len() == self.px.len() * 4);
        let mix = |(i, (px, is_taken)): (usize, (&Option<[u8; 4]>, &bool))| {
            let old = was.map_or(FLAT, |was| [0, 1, 2, 3].map(|k| was[i * 4 + k]));
            // Past the edge it covers what an earlier baking left there, but not another model.
            px.filter(|_| !is_taken).unwrap_or(old)
        };
        self.px.iter().zip(&self.is_taken).enumerate().flat_map(mix).collect()
    }
}

fn colour(n: Vec3) -> [u8; 4] {
    let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
    [byte(n.x), byte(n.y), byte(n.z), u8::MAX]
}
/// The parts of `n` along three ways that need not stand upright on each other, so that adding them up gives `n` again.
fn from_axes(n: Vec3, right: Vec3, up: Vec3, out: Vec3) -> Vec3 {
    let whole = right.dot(up.cross(out));
    if whole.abs() < f32::MIN_POSITIVE {
        return Vec3::Z;
    }
    let part = Vec3::new(n.dot(up.cross(out)), n.dot(out.cross(right)), n.dot(right.cross(up))) / whole;
    part.try_normalize().unwrap_or(Vec3::Z)
}

/// The detailed model, ready for rays.
struct Detail<'a> {
    faces: &'a [Face],
    tree: Bvh,
}
impl Detail<'_> {
    fn new(faces: &[Face]) -> Detail<'_> {
        let low: Vec<Vec3> = faces.par_iter().map(|f| f.at[0].min(f.at[1]).min(f.at[2])).collect();
        let high: Vec<Vec3> = faces.par_iter().map(|f| f.at[0].max(f.at[1]).max(f.at[2])).collect();
        Detail { faces, tree: Bvh::build(&low, &high) }
    }
    /// The smooth normal of the first surface that looks at the ray.
    fn normal(&self, from: Vec3, way: Vec3, far: f32) -> Option<Vec3> {
        let test = |i: u32, most: f32| {
            let face = &self.faces[i as usize];
            tri_hit(&face.at, from, way).filter(|t| *t < most && face.area().dot(way) < 0.0)
        };
        let (i, t) = self.tree.closest(from, way, far, test)?;
        let face = &self.faces[i as usize];
        let share = corner_shares(&face.at, from + way * t);
        (face.normal[0] * share.x + face.normal[1] * share.y + face.normal[2] * share.z).try_normalize()
    }
}

/// Which way the picture runs at each corner, worked out the way games do it: corners that share their place, normal and
/// texel share it, by the angle of each.
fn tangents(faces: &[(Face, [Vec2; 3])]) -> Vec<[Across; 3]> {
    type Key = ([u32; 3], [u32; 3], [u32; 2], bool);
    let bits = |v: Vec3| v.to_array().map(f32::to_bits);
    let one = |(face, uv): &(Face, [Vec2; 3])| {
        let (e1, e2) = (face.at[1] - face.at[0], face.at[2] - face.at[0]);
        // Up is positive here, down on the picture.
        let flip = |v: Vec2| Vec2::new(v.x, -v.y);
        let (d1, d2) = (flip(uv[1] - uv[0]), flip(uv[2] - uv[0]));
        let area = d1.perp_dot(d2);
        let right = (e1 * d2.y - e2 * d1.y) * area.signum();
        (right, area >= 0.0)
    };
    let corner = |k: usize, i: usize, is_right: bool| -> Key {
        let (face, uv) = &faces[k];
        (bits(face.at[i]), bits(face.normal[i]), uv[i].to_array().map(f32::to_bits), is_right)
    };
    let ways: Vec<(Vec3, bool)> = faces.par_iter().map(one).collect();
    let mut sums: HashMap<Key, Vec3> = HashMap::new();
    for (k, (way, is_right)) in ways.iter().enumerate() {
        let face = &faces[k].0;
        for i in 0..3 {
            let n = face.normal[i];
            let along = (*way - n * way.dot(n)).normalize_or_zero();
            let side = |j: usize| {
                let side = face.at[j] - face.at[i];
                (side - n * side.dot(n)).normalize_or_zero()
            };
            let angle = side((i + 1) % 3).dot(side((i + 2) % 3)).clamp(-1.0, 1.0).acos();
            *sums.entry(corner(k, i, *is_right)).or_default() += along * angle;
        }
    }
    let of = |(k, (_, is_right)): (usize, &(Vec3, bool))| {
        [0, 1, 2].map(|i| {
            let n = faces[k].0.normal[i];
            let right = sums[&corner(k, i, *is_right)].try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
            (right, if *is_right { 1.0 } else { -1.0 })
        })
    };
    ways.par_iter().enumerate().map(of).collect()
}

/// Lets the edge of what is there go on for `far` texels, so that no line shows where the picture is cut.
fn go_on(px: &mut [Option<[u8; 4]>], (w, h): (i32, i32), far: i32) {
    let around = |i: i32| {
        let (x, y) = (i % w, i / w);
        let beside = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].map(|(dx, dy)| (x + dx, y + dy));
        beside.into_iter().filter(|(x, y)| (0..w).contains(x) && (0..h).contains(y)).map(|(x, y)| y * w + x)
    };
    let mut edge: Vec<i32> = (0..w * h).filter(|i| px[*i as usize].is_some()).collect();
    for _ in 0..far {
        let mut next = vec![];
        for i in edge {
            let colour = px[i as usize];
            for j in around(i) {
                if px[j as usize].is_none() {
                    px[j as usize] = colour;
                    next.push(j);
                }
            }
        }
        edge = next;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/bake/tests.rs"]
mod tests;
