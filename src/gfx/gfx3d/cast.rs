//! What is painted over the view, cast onto the pictures of the meshes in it: which texels of a mesh's picture show
//! under a part of the view, and where in the view each one lies. Every texel looks up its own place in the same
//! painted view, so a stroke runs on across the seams of the map without a gap.
use super::camera::Cam;
use crate::util::geom::nearest_on_segment;
use glam::camera::rh::proj::directx::orthographic as ortho;
use glam::{Mat4, Vec2, Vec3, Vec4};
use rayon::prelude::*;

const NONE: u32 = u32::MAX;
/// How far past the islands paint is laid, by the picture's size: smaller pictures of the picture (mipmaps) then
/// don't show the empty map at the seams.
const BLEED: std::ops::RangeInclusive<i32> = 2..=16;
const BLEED_PART: i32 = 256;
/// Side of the squares of the view that know which triangles touch them, in pixels.
const CELL: i32 = 32;
/// Paint fades out on what is seen this edge-on: a texel there covers so little of the view that it would smear.
const EDGE_ON: (f32, f32) = (0.08, 0.25);
/// A triangle over more repeats of the picture than this takes no paint and no baking: it would take a moment for each
/// stroke.
pub(super) const MOST_REPEATS: f32 = 16.0;
/// The share of every corner above which a texel is surely inside a triangle and not on its edge.
const WELL_IN: f32 = 1e-3;
/// How far outside a triangle the middle of a texel or pixel still counts as on its edge, in texels or pixels: one on
/// the edge between two belongs to both, whatever the rounding says.
const ON_EDGE: f32 = 0.01;
/// How much closer than a surface something must be to stand in front of it, in pixels' worth of the world there: the
/// surface's own bends come this much closer between the middles of two pixels.
const SLACK: f32 = 1.5;

/// One triangle: where it is in the world, and on the picture (0 to 1 from its top left; past that it repeats).
#[derive(Clone, Copy)]
pub struct Tri {
    pub at: [Vec3; 3],
    pub uv: [Vec2; 3],
}

/// The picture's side of a mesh: its triangles, and the texels past the edge of each island.
pub struct Sheet {
    tris: Vec<Tri>,
    size: (i32, i32),
    /// The texels past the islands, in the order of the triangles they go with, and where each one's begin. Counted on
    /// from the triangle, so past the edge of the picture where it repeats.
    bleed: Vec<(i32, i32)>,
    begins: Vec<usize>,
    /// The texels that several places on the mesh share, by place in the picture.
    shared: Vec<bool>,
}

/// A texel under the view.
#[derive(Clone, Copy, Debug)]
pub struct Texel {
    /// Its place in the picture, row after row.
    pub i: u32,
    /// The triangle it is on: with the texel's place, which of the places that share the texel this is.
    pub tri: u32,
    /// Where in the view it lies, in pixels.
    pub at: Vec2,
    /// How much paint it takes, 0 to 1: less where the surface is seen from the side.
    pub takes: f32,
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// The shares at the point of `t` closest to `p`, which lies outside it.
fn nearest(t: &[Vec2; 3], p: Vec2) -> Vec3 {
    let mut best = (f32::INFINITY, Vec3::X);
    for k in 0..3 {
        let next = (k + 1) % 3;
        let (along, far) = nearest_on_segment(p.to_array(), t[k].to_array(), t[next].to_array());
        if far < best.0 {
            let mut s = Vec3::ZERO;
            s[k] = 1.0 - along;
            s[next] = along;
            best = (far, s);
        }
    }
    best.1
}

/// Calls `f` with each whole place whose middle lies in `t` within `lo..=hi`, and the shares of the corners there.
/// A triangle without an area has none.
pub(super) fn inside(t: &[Vec2; 3], lo: Vec2, hi: Vec2, mut f: impl FnMut(i32, i32, Vec3)) {
    let low = t[0].min(t[1]).min(t[2]).max(lo) - 0.5;
    let high = t[0].max(t[1]).max(t[2]).min(hi) - 0.5;
    let whole = cross(t[1] - t[0], t[2] - t[0]);
    if !(low.is_finite() && high.is_finite() && whole.is_finite()) || whole.abs() < 1e-12 {
        return;
    }
    // `ON_EDGE` as a share of each corner, which grows from none on the side across from it.
    let on = Vec3::new(t[1].distance(t[2]), t[2].distance(t[0]), t[0].distance(t[1])) * (-ON_EDGE / whole.abs());
    for y in low.y.ceil() as i32..=high.y.floor() as i32 {
        for x in low.x.ceil() as i32..=high.x.floor() as i32 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - t[0];
            let (b, c) = (cross(p, t[2] - t[0]) / whole, cross(t[1] - t[0], p) / whole);
            let s = Vec3::new(1.0 - b - c, b, c);
            if s.cmpge(on).all() {
                f(x, y, s);
            }
        }
    }
}

impl Sheet {
    pub fn new(mut tris: Vec<Tri>, size: (i32, i32)) -> Sheet {
        for t in &mut tris {
            let span = t.uv[0].max(t.uv[1]).max(t.uv[2]) - t.uv[0].min(t.uv[1]).min(t.uv[2]);
            if span.max_element() > MOST_REPEATS {
                t.uv = [Vec2::NAN; 3];
            }
        }
        let mut sheet = Sheet { tris, size, bleed: vec![], begins: vec![], shared: vec![false; (size.0.max(0) * size.1.max(0)) as usize] };
        let (w, h) = size;
        let mut owner = vec![NONE; (w.max(0) * h.max(0)) as usize];
        let mut islands = vec![];
        let all = Vec2::splat(f32::INFINITY);
        for k in 0..sheet.tris.len() {
            inside(&sheet.on_picture(k), -all, all, |x, y, s| {
                let i = sheet.texel(x, y);
                if owner[i] != NONE {
                    // Two triangles side by side both have the texels on their edge: those are one place.
                    sheet.shared[i] |= s.min_element() > WELL_IN;
                } else {
                    owner[i] = k as u32;
                    islands.push((x, y));
                }
            });
        }
        let mut past: Vec<(u32, (i32, i32))> = vec![];
        let mut ring = islands;
        for _ in 0..(w.max(h) / BLEED_PART).clamp(*BLEED.start(), *BLEED.end()) {
            let mut next = vec![];
            for (x, y) in ring {
                let of = owner[sheet.texel(x, y)];
                for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    let j = sheet.texel(x, y);
                    if owner[j] == NONE {
                        owner[j] = of;
                        past.push((of, (x, y)));
                        next.push((x, y));
                    }
                }
            }
            ring = next;
        }
        past.sort_unstable();
        sheet.begins = (0..=sheet.tris.len()).map(|k| past.partition_point(|p| (p.0 as usize) < k)).collect();
        sheet.bleed = past.into_iter().map(|p| p.1).collect();
        sheet
    }
    pub fn size(&self) -> (i32, i32) {
        self.size
    }
    pub fn tris(&self) -> &[Tri] {
        &self.tris
    }
    /// How many texels there are to a metre of the triangles that `keep` picks, on the whole.
    pub fn density(&self, keep: impl Fn(&Tri) -> bool) -> f32 {
        let area = |k: usize| {
            let ([a, b, c], [u, v, w]) = (self.tris[k].at, self.on_picture(k));
            ((b - a).cross(c - a).length(), (v - u).perp_dot(w - u).abs())
        };
        let known =
            (0..self.tris.len()).filter(|k| keep(&self.tris[*k])).map(area).filter(|(real, texels)| real.is_finite() && texels.is_finite());
        let (real, texels) = known.fold((0.0, 0.0), |a: (f64, f64), b| (a.0 + f64::from(b.0), a.1 + f64::from(b.1)));
        if real > 0.0 { (texels / real).sqrt() as f32 } else { 0.0 }
    }
    /// The texels of the triangles that `keep` picks, by their number, with those past the edges that go with them.
    pub fn texels_of(&self, keep: impl Fn(usize) -> bool) -> Vec<u32> {
        let mut own = vec![false; self.size.0 as usize * self.size.1 as usize];
        let all = Vec2::splat(f32::INFINITY);
        for k in (0..self.tris.len()).filter(|k| keep(*k)) {
            inside(&self.on_picture(k), -all, all, |x, y, _| own[self.texel(x, y)] = true);
            self.bleed[self.begins[k]..self.begins[k + 1]].iter().for_each(|(x, y)| own[self.texel(*x, *y)] = true);
        }
        (0..own.len() as u32).filter(|i| own[*i as usize]).collect()
    }
    /// Where on the mesh a place of the picture is, in texels: the first of them when several share it.
    pub fn on_mesh(&self, place: Vec2) -> Option<Vec3> {
        let at = place / Vec2::new(self.size.0 as f32, self.size.1 as f32);
        self.tris.iter().find_map(|t| {
            let [a, b, c] = t.uv;
            // The repeats of the picture that the triangle reaches; none for one that lies nowhere.
            let (lo, hi) = ((a.min(b).min(c) - at).ceil().as_ivec2(), (a.max(b).max(c) - at).floor().as_ivec2());
            let area = (b - a).perp_dot(c - a);
            (area != 0.0 && area.is_finite()).then_some(())?;
            (lo.y..=hi.y).flat_map(|y| (lo.x..=hi.x).map(move |x| Vec2::new(x as f32, y as f32))).find_map(|repeat| {
                let p = at + repeat - a;
                let (v, w) = (p.perp_dot(c - a) / area, (b - a).perp_dot(p) / area);
                (v >= 0.0 && w >= 0.0 && v + w <= 1.0).then(|| t.at[0] * (1.0 - v - w) + t.at[1] * v + t.at[2] * w)
            })
        })
    }
    /// Whether several places on the mesh take their colour from texel `i`.
    pub fn is_shared(&self, i: u32) -> bool {
        self.shared[i as usize]
    }
    /// Triangle `k` on the picture, in texels.
    fn on_picture(&self, k: usize) -> [Vec2; 3] {
        let size = Vec2::new(self.size.0 as f32, self.size.1 as f32);
        self.tris[k].uv.map(|uv| uv * size)
    }
    /// The place in the picture of texel (x, y), which repeats past its edges.
    fn texel(&self, x: i32, y: i32) -> usize {
        (y.rem_euclid(self.size.1) * self.size.0 + x.rem_euclid(self.size.0)) as usize
    }
}

/// A look at the meshes through one camera: what is in front where, and which triangles show under a part of it.
pub struct Look {
    through: Mat4,
    /// Where the meshes are put to be looked at: mirrored, for the other side of a stroke with symmetry.
    turned: Mat4,
    eye: Vec3,
    ahead: Vec3,
    /// To the right and down in the view, as far as a pixel spans one unit away (anywhere, for a flat camera).
    across: Vec3,
    down: Vec3,
    flat: bool,
    /// How much of the world a pixel spans, one unit away (anywhere, for a flat camera).
    pixel: f32,
    size: (i32, i32),
    /// The distance to what is in front, by pixel.
    front: Vec<f32>,
    /// The triangles of the sheet in each square of the view.
    cells: Vec<Vec<u32>>,
}

/// A corner of a triangle cut off by the view: in clip space, with its shares of the triangle's own corners.
type Cut = (Vec4, Vec3);

/// Cuts `shape` off where `keep` is negative; `keep` must grow evenly over the shape.
fn cut(shape: &[Cut], keep: impl Fn(Vec4) -> f32) -> Vec<Cut> {
    let mut out = Vec::with_capacity(shape.len() + 1);
    for (k, a) in shape.iter().enumerate() {
        let b = &shape[(k + 1) % shape.len()];
        let (ka, kb) = (keep(a.0), keep(b.0));
        if ka >= 0.0 {
            out.push(*a);
        }
        if (ka >= 0.0) != (kb >= 0.0) {
            let t = ka / (ka - kb);
            out.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t)));
        }
    }
    out
}

impl Look {
    /// `others` is what else can stand in front: the triangles of everything seen that is not on the sheet.
    /// `turned` moves it all before it is looked at.
    pub fn new(sheet: &Sheet, others: &[[Vec3; 3]], cam: &Cam, size: (i32, i32), turned: Mat4) -> Look {
        let size = (size.0.max(1), size.1.max(1));
        let eye = cam.view_matrix().inverse().transform_point3(Vec3::ZERO);
        let side = |k: usize| cam.view_matrix().row(k).truncate().normalize_or_zero();
        let ahead = -side(2);
        let pixel = cam.pixel_scale(eye + ahead, size.1 as f32);
        let through = cam.view_proj(size.0 as f32 / size.1 as f32);
        let look = Look {
            through,
            turned,
            eye,
            ahead,
            across: side(0) * pixel,
            down: side(1) * -pixel,
            flat: cam.is_ortho(),
            pixel,
            size,
            front: vec![],
            cells: vec![],
        };
        look.over(sheet, others)
    }
    /// From straight before a small part of the scene, for what is stamped on it. `from` has the way to the right and up, the
    /// way back to the viewer, and the middle; it shows `half` to each side, and nothing further in or out than `deep`.
    pub fn flat(sheet: &Sheet, from: Mat4, half: Vec2, deep: f32, size: (i32, i32), turned: Mat4) -> Look {
        let size = (size.0.max(1), size.1.max(1));
        let side = |k: usize| from.col(k).truncate().normalize_or_zero();
        let eye = from.col(3).truncate() + side(2) * deep;
        let view = Mat4::from_cols(from.col(0), from.col(1), from.col(2), eye.extend(1.0)).inverse();
        // Not square where the scene is stretched.
        let (wide, high) = (2.0 * half.x / size.0 as f32, 2.0 * half.y / size.1 as f32);
        let look = Look {
            through: ortho(-half.x, half.x, -half.y, half.y, 0.0, 2.0 * deep) * view,
            turned,
            eye,
            ahead: -side(2),
            across: side(0) * wide,
            down: side(1) * -high,
            flat: true,
            pixel: wide.max(high),
            size,
            front: vec![],
            cells: vec![],
        };
        look.over(sheet, &[])
    }
    /// Notes what lies where in it.
    fn over(mut self, sheet: &Sheet, others: &[[Vec3; 3]]) -> Look {
        let look = &mut self;
        let (across, down) = look.squares();
        look.cells = vec![vec![]; (across * down) as usize];
        for (k, t) in sheet.tris.iter().enumerate() {
            let Some((lo, hi)) = look.bounds(&look.shape(&t.at)) else { continue };
            let square = |v: f32, n: i32| ((v / CELL as f32) as i32).clamp(0, n - 1);
            for y in square(lo.y, down)..=square(hi.y, down) {
                for x in square(lo.x, across)..=square(hi.x, across) {
                    look.cells[(y * across + x) as usize].push(k as u32);
                }
            }
        }
        look.front = look.fronts(sheet, others);
        self
    }
    pub fn size(&self) -> (i32, i32) {
        self.size
    }
    /// What puts the scene on the view: another one is another camera.
    pub fn through(&self) -> Mat4 {
        self.through
    }
    fn squares(&self) -> (i32, i32) {
        ((self.size.0 - 1) / CELL + 1, (self.size.1 - 1) / CELL + 1)
    }
    /// The triangle as the camera cuts it off, too close and too far away: what it does not show hides nothing.
    fn shape(&self, at: &[Vec3; 3]) -> Vec<Cut> {
        let own = [Vec3::X, Vec3::Y, Vec3::Z];
        let shape: Vec<Cut> = (0..3).map(|k| (self.through * self.turned * at[k].extend(1.0), own[k])).collect();
        cut(&cut(&shape, |c| c.z), |c| c.w - c.z)
    }
    fn on_view(&self, c: Vec4) -> Vec2 {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        Vec2::new((c.x / c.w * 0.5 + 0.5) * w, (0.5 - c.y / c.w * 0.5) * h)
    }
    /// The part of the view a cut shape touches; None when it is outside.
    fn bounds(&self, shape: &[Cut]) -> Option<(Vec2, Vec2)> {
        let seen = Vec2::new(self.size.0 as f32, self.size.1 as f32);
        let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for (c, _) in shape {
            let p = self.on_view(*c);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        let shows = !shape.is_empty() && hi.x >= 0.0 && hi.y >= 0.0 && lo.x <= seen.x && lo.y <= seen.y;
        shows.then(|| (lo.max(Vec2::ZERO), hi.min(seen)))
    }
    fn distance(&self, p: Vec3) -> f32 {
        (p - self.eye).dot(self.ahead)
    }
    /// The distance to what is in front in every pixel.
    fn fronts(&self, sheet: &Sheet, others: &[[Vec3; 3]]) -> Vec<f32> {
        let (w, h) = self.size;
        // How far each corner is comes from the world: a flat camera's depth is far too coarse for it.
        let far = |at: &[Vec3; 3]| Vec3::from(at.map(|p| self.distance(self.turned.transform_point3(p))));
        let shapes: Vec<(Vec<Cut>, Vec3)> =
            sheet.tris.par_iter().map(|t| &t.at).chain(others).map(|at| (self.shape(at), far(at))).collect();
        let rows = (h as usize).div_ceil(rayon::current_num_threads().max(1) * 2).max(1);
        let mut front = vec![f32::INFINITY; (w * h) as usize];
        front.par_chunks_mut(rows * w as usize).enumerate().for_each(|(band, front)| {
            let top = band * rows;
            let lo = Vec2::new(0.0, top as f32);
            let hi = Vec2::new(w as f32, (top + front.len() / w as usize) as f32);
            for (shape, far) in &shapes {
                for k in 2..shape.len() {
                    let t = [shape[0], shape[k - 1], shape[k]];
                    // One over the distance runs evenly across the view; for a flat camera the distance itself does.
                    let depth = Vec3::from(t.map(|(_, s)| if self.flat { far.dot(s) } else { 1.0 / far.dot(s) }));
                    inside(&t.map(|c| self.on_view(c.0)), lo, hi, |x, y, s| {
                        let far = depth.dot(s);
                        let far = if self.flat { far } else { 1.0 / far };
                        let at = &mut front[(y as usize - top) * w as usize + x as usize];
                        *at = at.min(far);
                    });
                }
            }
        });
        front
    }
    /// The place on the picture, in texels, that shows in the middle of every pixel; NaN where the sheet does not show.
    pub fn places(&self, sheet: &Sheet) -> Vec<Vec2> {
        let (w, h) = self.size;
        let far = |at: &[Vec3; 3]| Vec3::from(at.map(|p| self.distance(self.turned.transform_point3(p))));
        // A side that faces away takes no paint, so it shows none either.
        let faces = |k: &usize| {
            let (corners, normal) = self.facing(&sheet.tris[*k].at);
            (if self.flat { -normal.dot(self.ahead) } else { normal.dot(self.eye - corners[0]) }) > 0.0
        };
        let shapes: Vec<(Vec<Cut>, Vec3, [Vec2; 3])> = (0..sheet.tris.len())
            .into_par_iter()
            .filter(faces)
            .map(|k| (self.shape(&sheet.tris[k].at), far(&sheet.tris[k].at), sheet.on_picture(k)))
            .collect();
        let rows = (h as usize).div_ceil(rayon::current_num_threads().max(1) * 2).max(1);
        let mut places = vec![Vec2::NAN; (w * h) as usize];
        places.par_chunks_mut(rows * w as usize).enumerate().for_each(|(band, places)| {
            let top = band * rows;
            let lo = Vec2::new(0.0, top as f32);
            let hi = Vec2::new(w as f32, (top + places.len() / w as usize) as f32);
            let mut nearest = vec![f32::INFINITY; places.len()];
            for (shape, far, on) in &shapes {
                for k in 2..shape.len() {
                    let t = [shape[0], shape[k - 1], shape[k]];
                    inside(&t.map(|c| self.on_view(c.0)), lo, hi, |x, y, s| {
                        // The shares run evenly over the surface, which the view does not.
                        let by = Vec3::from_array([0, 1, 2].map(|k| s[k] / t[k].0.w));
                        let own = (t[0].1 * by.x + t[1].1 * by.y + t[2].1 * by.z) / (by.x + by.y + by.z);
                        let far = far.dot(own);
                        let slack = SLACK * if self.flat { self.pixel } else { self.pixel * far };
                        let at = (y as usize - top) * w as usize + x as usize;
                        if far < nearest[at] && far <= self.front[at + top * w as usize] + slack {
                            nearest[at] = far;
                            places[at] = on[0] * own.x + on[1] * own.y + on[2] * own.z;
                        }
                    });
                }
            }
        });
        places
    }
    /// Whether nothing stands in front of `p`, seen at `at`, on a surface that faces `normal`.
    fn shows(&self, p: Vec3, at: Vec2, normal: Vec3) -> bool {
        let far = self.distance(p);
        let slack = SLACK * if self.flat { self.pixel } else { self.pixel * far };
        let corner = (at - 0.5).floor();
        // Beside the edge of something in front, one of the four pixels around still shows what is behind it.
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().any(|(dx, dy)| {
            let last = Vec2::new(self.size.0 as f32, self.size.1 as f32) - 1.0;
            let pixel = (corner + Vec2::new(*dx, *dy)).clamp(Vec2::ZERO, last);
            // How far the surface itself is in the middle of that pixel, so a leaning one needs no more slack.
            let off = pixel + 0.5 - at;
            let off = self.across * off.x + self.down * off.y;
            let own = if self.flat {
                far - off.dot(normal) / self.ahead.dot(normal)
            } else {
                let to = p - self.eye;
                far * to.dot(normal) / (to + off * far).dot(normal)
            };
            // A pixel the surface never reaches says nothing: it is seen edge-on there.
            own > 0.0 && own <= self.front[(pixel.y as i32 * self.size.0 + pixel.x as i32) as usize] + slack
        })
    }
    /// The texels that show within `lo..hi` of the view. A texel several triangles share comes once for each.
    pub fn texels(&self, sheet: &Sheet, lo: Vec2, hi: Vec2) -> Vec<Texel> {
        let (across, down) = self.squares();
        let (lo, hi) = (lo.max(Vec2::ZERO), hi.min(Vec2::new(self.size.0 as f32, self.size.1 as f32)));
        if lo.x >= hi.x || lo.y >= hi.y {
            return vec![];
        }
        let square = |v: f32, n: i32| ((v / CELL as f32) as i32).clamp(0, n - 1);
        let mut under: Vec<u32> = (square(lo.y, down)..=square(hi.y, down))
            .flat_map(|y| (square(lo.x, across)..=square(hi.x, across)).map(move |x| (y * across + x) as usize))
            .flat_map(|cell| self.cells[cell].iter().copied())
            .collect();
        under.sort_unstable();
        under.dedup();
        under.par_iter().flat_map_iter(|k| self.of_triangle(sheet, *k as usize, lo, hi)).collect()
    }
    /// All texels of the triangles that `keep` picks, each once, with where they lie in the view, also those that something
    /// hides or that lie beside it.
    pub fn spots(&self, sheet: &Sheet, keep: impl Fn(usize) -> bool + Sync) -> Vec<(u32, Vec2)> {
        let all = Vec2::splat(f32::INFINITY);
        let of = |k: usize| {
            let (corners, on) = (sheet.tris[k].at.map(|p| self.turned.transform_point3(p)), sheet.on_picture(k));
            let mut out = vec![];
            let mut take = |i: usize, s: Vec3| {
                let c = self.through * (corners[0] * s.x + corners[1] * s.y + corners[2] * s.z).extend(1.0);
                // Behind the camera there is no such place.
                if c.w > 0.0 {
                    out.push((i as u32, self.on_view(c)));
                }
            };
            inside(&on, -all, all, |x, y, s| take(sheet.texel(x, y), s));
            for (x, y) in &sheet.bleed[sheet.begins[k]..sheet.begins[k + 1]] {
                take(sheet.texel(*x, *y), nearest(&on, Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5)));
            }
            out
        };
        let mut spots: Vec<(u32, Vec2)> = (0..sheet.tris.len()).into_par_iter().filter(|k| keep(*k)).flat_map_iter(of).collect();
        spots.par_sort_by_key(|s| s.0);
        spots.dedup_by_key(|s| s.0);
        spots
    }
    /// The corners of a triangle where they are looked at, and which way it faces.
    fn facing(&self, at: &[Vec3; 3]) -> ([Vec3; 3], Vec3) {
        let corners = at.map(|p| self.turned.transform_point3(p));
        // Mirroring turns a triangle inside out.
        let outward = self.turned.determinant().signum();
        (corners, (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero() * outward)
    }
    fn of_triangle(&self, sheet: &Sheet, k: usize, lo: Vec2, hi: Vec2) -> Vec<Texel> {
        let t = &sheet.tris[k];
        let (corners, normal) = self.facing(&t.at);
        let mut out = vec![];
        let mut take = |i: usize, s: Vec3| {
            let p = corners[0] * s.x + corners[1] * s.y + corners[2] * s.z;
            let c = self.through * p.extend(1.0);
            if c.z < 0.0 || c.z > c.w {
                return;
            }
            let at = self.on_view(c);
            if at.x < lo.x || at.y < lo.y || at.x >= hi.x || at.y >= hi.y {
                return;
            }
            let side = if self.flat { -normal.dot(self.ahead) } else { normal.dot((self.eye - p).normalize_or_zero()) };
            let takes = ((side - EDGE_ON.0) / (EDGE_ON.1 - EDGE_ON.0)).clamp(0.0, 1.0);
            if takes > 0.0 && self.shows(p, at, normal) {
                out.push(Texel { i: i as u32, tri: k as u32, at, takes });
            }
        };
        let on = sheet.on_picture(k);
        // Only the part of the triangle under this part of the view: a big one can hold the whole picture.
        let size = Vec2::new(self.size.0 as f32, self.size.1 as f32);
        let (l, h) = (lo / size * 2.0 - 1.0, hi / size * 2.0 - 1.0);
        let mut part = self.shape(&t.at);
        for keep in [
            Box::new(|c: Vec4| c.x - l.x * c.w) as Box<dyn Fn(Vec4) -> f32>,
            Box::new(|c: Vec4| h.x * c.w - c.x),
            Box::new(|c: Vec4| -l.y * c.w - c.y),
            Box::new(|c: Vec4| c.y + h.y * c.w),
        ] {
            part = cut(&part, keep);
        }
        if !part.is_empty() {
            let reached = part.iter().map(|(_, s)| on[0] * s.x + on[1] * s.y + on[2] * s.z);
            let (low, high) = reached.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)));
            inside(&on, low - 1.0, high + 1.0, |x, y, s| take(sheet.texel(x, y), s));
        }
        for (x, y) in &sheet.bleed[sheet.begins[k]..sheet.begins[k + 1]] {
            take(sheet.texel(*x, *y), nearest(&on, Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5)));
        }
        out
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/cast/tests.rs"]
mod tests;
