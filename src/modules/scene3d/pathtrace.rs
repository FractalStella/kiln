use glam::{Vec2, Vec3};
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: Arc<Vec<u8>>,
}
impl Picture {
    pub fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let (w, h) = (self.w.max(1) as i64, self.h.max(1) as i64);
        let x = ((u.rem_euclid(1.0) * w as f32) as i64).clamp(0, w - 1);
        let y = (((1.0 - v).rem_euclid(1.0) * h as f32) as i64).clamp(0, h - 1);
        let i = ((y * w + x) * 4) as usize;
        match self.rgba.get(i..i + 4) {
            Some(c) => [lin(c[0]), lin(c[1]), lin(c[2]), f32::from(c[3]) / 255.0],
            None => [0.0; 4],
        }
    }
}
fn lin(c: u8) -> f32 {
    let v = f32::from(c) / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

#[derive(Clone)]
pub struct Surface {
    pub colour: Vec3,
    pub picture: Option<Picture>,
    pub rough: f32,
    pub metal: f32,
    pub rough_map: Option<Picture>,
    pub metal_map: Option<Picture>,
    pub glow: Vec3,
    pub transmission: f32,
    pub ior: f32,
    pub coat: f32,
    pub coat_rough: f32,
    pub cutout: Option<f32>,
    pub blend: bool,
    pub unlit: bool,
}
impl Default for Surface {
    fn default() -> Self {
        Surface {
            colour: Vec3::splat(0.8),
            picture: None,
            rough: 1.0,
            metal: 0.0,
            rough_map: None,
            metal_map: None,
            glow: Vec3::ZERO,
            transmission: 0.0,
            ior: 1.5,
            coat: 0.0,
            coat_rough: 0.03,
            cutout: None,
            blend: false,
            unlit: false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Triangle {
    pub p: [Vec3; 3],
    pub later: [Vec3; 3],
    pub n: [Vec3; 3],
    pub uv: [Vec2; 3],
    pub tint: Vec3,
    pub surface: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LightShape {
    Sun { angle: f32 },
    Point { radius: f32 },
    Spot { radius: f32, cone: f32 },
    Area { right: Vec3, up: Vec3 },
}
#[derive(Clone, Copy)]
pub struct Lamp {
    pub shape: LightShape,
    pub at: Vec3,
    pub toward: Vec3,
    pub colour: Vec3,
    pub range: f32,
}

#[derive(Clone)]
pub enum Sky {
    Plain(Vec3),
    Gradient { top: Vec3, horizon: Vec3, ground: Vec3 },
    Picture(Picture, f32),
}
impl Sky {
    pub fn look(&self, d: Vec3) -> Vec3 {
        match self {
            Sky::Plain(c) => *c,
            Sky::Gradient { top, horizon, ground } => {
                if d.y >= 0.0 {
                    horizon.lerp(*top, d.y.clamp(0.0, 1.0).sqrt())
                } else {
                    horizon.lerp(*ground, (-d.y * 3.0).clamp(0.0, 1.0))
                }
            }
            Sky::Picture(p, strength) => {
                let u = d.x.atan2(-d.z) / std::f32::consts::TAU + 0.5;
                let v = 1.0 - d.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
                let c = p.at(u, v);
                Vec3::new(c[0], c[1], c[2]) * *strength
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Lens {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub half_height: f32,
    pub orthographic: bool,
    pub aperture: f32,
    pub focus: f32,
}
impl Lens {
    pub fn ray(&self, x: f32, y: f32, aspect: f32, disk: Vec2) -> (Vec3, Vec3) {
        let (sx, sy) = (x * self.half_height * aspect, y * self.half_height);
        if self.orthographic {
            return (self.eye + self.right * sx + self.up * sy, self.forward);
        }
        let dir = (self.forward + self.right * sx + self.up * sy).normalize();
        if self.aperture <= 0.0 {
            return (self.eye, dir);
        }
        let point = self.eye + dir * (self.focus / dir.dot(self.forward).max(1e-4));
        let from = self.eye + (self.right * disk.x + self.up * disk.y) * self.aperture;
        (from, (point - from).normalize())
    }
}

#[derive(Clone, Copy)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    start: u32,
    count: u32,
    right: u32,
}

pub struct World {
    tris: Vec<Triangle>,
    nodes: Vec<Node>,
    pub surfaces: Vec<Surface>,
    pub lamps: Vec<Lamp>,
    pub sky: Sky,
    pub ambient: Vec3,
    moving: bool,
}

fn bounds(t: &Triangle) -> (Vec3, Vec3) {
    let mut lo = t.p[0];
    let mut hi = t.p[0];
    for p in t.p.iter().chain(&t.later) {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    (lo, hi)
}

fn build(tris: &mut [Triangle], offset: usize, nodes: &mut Vec<Node>) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let (mut clo, mut chi) = (lo, hi);
    for t in tris.iter() {
        let (a, b) = bounds(t);
        lo = lo.min(a);
        hi = hi.max(b);
        let c = (a + b) * 0.5;
        clo = clo.min(c);
        chi = chi.max(c);
    }
    let me = nodes.len();
    nodes.push(Node { lo, hi, start: offset as u32, count: tris.len() as u32, right: 0 });
    let spread = chi - clo;
    if tris.len() <= 4 || spread.max_element() < 1e-7 {
        return;
    }
    let axis = if spread.x >= spread.y && spread.x >= spread.z {
        0
    } else if spread.y >= spread.z {
        1
    } else {
        2
    };
    let half = tris.len() / 2;
    tris.select_nth_unstable_by(half, |a, b| {
        let c = |t: &Triangle| {
            let (l, h) = bounds(t);
            l[axis] + h[axis]
        };
        c(a).total_cmp(&c(b))
    });
    let (left, right) = tris.split_at_mut(half);
    nodes[me].count = 0;
    build(left, offset, nodes);
    nodes[me].right = nodes.len() as u32;
    build(right, offset + half, nodes);
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub index: usize,
    pub u: f32,
    pub v: f32,
}

fn box_hit(n: &Node, o: Vec3, inv: Vec3, limit: f32) -> bool {
    let a = (n.lo - o) * inv;
    let b = (n.hi - o) * inv;
    let near = a.min(b).max_element().max(0.0);
    let far = a.max(b).min_element();
    near <= far * 1.000_001 && near < limit
}

impl World {
    pub fn new(mut tris: Vec<Triangle>, surfaces: Vec<Surface>, lamps: Vec<Lamp>, sky: Sky, ambient: Vec3) -> World {
        let moving = tris.iter().any(|t| t.p != t.later);
        let mut nodes = vec![];
        if !tris.is_empty() {
            build(&mut tris, 0, &mut nodes);
        }
        World { tris, nodes, surfaces, lamps, sky, ambient, moving }
    }
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }
    fn corners(&self, i: usize, time: f32) -> [Vec3; 3] {
        let t = &self.tris[i];
        if self.moving { [0, 1, 2].map(|k| t.p[k].lerp(t.later[k], time)) } else { t.p }
    }
    pub fn hit(&self, o: Vec3, d: Vec3, limit: f32, time: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut best: Option<Hit> = None;
        let mut reach = limit;
        let mut stack = [0u32; 96];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let index = stack[top] as usize;
            let n = &self.nodes[index];
            if !box_hit(n, o, inv, reach) {
                continue;
            }
            if n.count > 0 {
                for i in n.start as usize..(n.start + n.count) as usize {
                    let p = self.corners(i, time);
                    let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
                    let h = d.cross(e2);
                    let det = e1.dot(h);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let f = 1.0 / det;
                    let s = o - p[0];
                    let u = f * s.dot(h);
                    if !(-1e-6..=1.000_001).contains(&u) {
                        continue;
                    }
                    let q = s.cross(e1);
                    let v = f * d.dot(q);
                    if v < -1e-6 || u + v > 1.000_001 {
                        continue;
                    }
                    let t = f * e2.dot(q);
                    if t > 1e-5 && t < reach {
                        reach = t;
                        best = Some(Hit { t, index: i, u, v });
                    }
                }
            } else if top + 2 <= stack.len() {
                stack[top] = index as u32 + 1;
                stack[top + 1] = n.right;
                top += 2;
            }
        }
        best
    }
    fn shade_at(&self, h: &Hit, time: f32) -> (Vec3, Vec3, Vec2, &Surface, Vec3) {
        let t = &self.tris[h.index];
        let w = 1.0 - h.u - h.v;
        let p = self.corners(h.index, time);
        let face = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let smooth = (t.n[0] * w + t.n[1] * h.u + t.n[2] * h.v).normalize_or_zero();
        let uv = t.uv[0] * w + t.uv[1] * h.u + t.uv[2] * h.v;
        (face, if smooth == Vec3::ZERO { face } else { smooth }, uv, &self.surfaces[t.surface as usize], t.tint)
    }
    fn through(&self, mut o: Vec3, d: Vec3, mut limit: f32, time: f32) -> Vec3 {
        let mut passed = Vec3::ONE;
        for _ in 0..8 {
            let Some(h) = self.hit(o, d, limit, time) else { return passed };
            let (_, _, uv, s, tint) = self.shade_at(&h, time);
            let tex = s.picture.as_ref().map_or([1.0; 4], |p| p.at(uv.x, uv.y));
            let alpha = if let Some(cut) = s.cutout {
                if tex[3] < cut { 0.0 } else { 1.0 }
            } else if s.blend {
                tex[3]
            } else {
                1.0
            };
            let clear = (1.0 - alpha) + alpha * s.transmission;
            if clear <= 0.001 {
                return Vec3::ZERO;
            }
            passed *= Vec3::ONE * (1.0 - alpha) + s.colour * tint * Vec3::new(tex[0], tex[1], tex[2]) * alpha * s.transmission;
            o += d * (h.t + 1e-4);
            limit -= h.t;
        }
        Vec3::ZERO
    }
}

pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
    pub fn disk(&mut self) -> Vec2 {
        let r = self.roll().sqrt();
        let a = self.roll() * std::f32::consts::TAU;
        Vec2::new(a.cos(), a.sin()) * r
    }
    pub fn ball(&mut self) -> Vec3 {
        let z = 1.0 - 2.0 * self.roll();
        let r = (1.0 - z * z).max(0.0).sqrt();
        let a = self.roll() * std::f32::consts::TAU;
        Vec3::new(r * a.cos(), r * a.sin(), z)
    }
}

fn around(n: Vec3, local: Vec3) -> Vec3 {
    let t = n.any_orthonormal_vector();
    let b = n.cross(t);
    t * local.x + b * local.y + n * local.z
}
fn cosine(n: Vec3, dice: &mut Dice) -> Vec3 {
    let d = dice.disk();
    around(n, Vec3::new(d.x, d.y, (1.0 - d.length_squared()).max(0.0).sqrt()))
}
fn ggx_half(n: Vec3, rough: f32, dice: &mut Dice) -> Vec3 {
    let a = (rough * rough).max(1e-3);
    let u = dice.roll();
    let phi = dice.roll() * std::f32::consts::TAU;
    let cos = ((1.0 - u) / (1.0 + (a * a - 1.0) * u)).max(0.0).sqrt();
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    around(n, Vec3::new(sin * phi.cos(), sin * phi.sin(), cos))
}
fn schlick(f0: Vec3, cos: f32) -> Vec3 {
    f0 + (Vec3::ONE - f0) * (1.0 - cos.clamp(0.0, 1.0)).powi(5)
}
fn gloss(n: Vec3, v: Vec3, l: Vec3, rough: f32, f0: Vec3) -> Vec3 {
    let nl = n.dot(l);
    if nl <= 0.0 {
        return Vec3::ZERO;
    }
    let h = (l + v).normalize_or_zero();
    let nh = n.dot(h).max(0.0);
    let nv = n.dot(v).max(0.001);
    let a = (rough * rough).max(0.002);
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let spread = a2 / (std::f32::consts::PI * d * d);
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    schlick(f0, v.dot(h)) * (spread * vis * std::f32::consts::PI).min(64.0) * nl
}

#[derive(Clone, Copy)]
pub struct Quality {
    pub bounces: u32,
    pub clamp: f32,
}

pub struct Traced {
    pub colour: Vec3,
    pub alpha: f32,
    pub normal: Vec3,
    pub depth: f32,
}

pub fn trace(world: &World, mut o: Vec3, mut d: Vec3, time: f32, quality: Quality, see_through_sky: bool, dice: &mut Dice) -> Traced {
    let mut light = Vec3::ZERO;
    let mut carried = Vec3::ONE;
    let mut first_normal = Vec3::ZERO;
    let mut first_depth = f32::MAX;
    let mut alpha = 1.0;
    let mut bounce = 0;
    let mut skipped = 0;
    while bounce <= quality.bounces {
        let Some(h) = world.hit(o, d, f32::MAX, time) else {
            if bounce == 0 && see_through_sky {
                alpha = 0.0;
            } else {
                light += carried * (world.sky.look(d) + if bounce == 0 { Vec3::ZERO } else { world.ambient });
            }
            break;
        };
        let (face, smooth, uv, s, tint) = world.shade_at(&h, time);
        let point = o + d * h.t;
        let tex = s.picture.as_ref().map_or([1.0; 4], |p| p.at(uv.x, uv.y));
        let opacity = if let Some(cut) = s.cutout {
            if tex[3] < cut { 0.0 } else { 1.0 }
        } else if s.blend {
            tex[3]
        } else {
            1.0
        };
        if opacity < 1.0 && dice.roll() >= opacity {
            o = point + d * 1e-4;
            skipped += 1;
            if skipped > 16 {
                break;
            }
            continue;
        }
        let entering = face.dot(d) < 0.0;
        let face = if entering { face } else { -face };
        let mut n = if smooth.dot(face) < 0.0 { -smooth } else { smooth };
        if n.dot(-d) <= 0.0 {
            n = face;
        }
        let albedo = s.colour * tint * Vec3::new(tex[0], tex[1], tex[2]);
        if first_depth == f32::MAX {
            first_depth = h.t;
            first_normal = n;
        }
        light += carried * s.glow;
        if s.unlit {
            light += carried * albedo;
            break;
        }
        let rough = s.rough_map.as_ref().map_or(s.rough, |m| s.rough * srgb(m.at(uv.x, uv.y)[0])).clamp(0.02, 1.0);
        let metal = s.metal_map.as_ref().map_or(s.metal, |m| s.metal * srgb(m.at(uv.x, uv.y)[0])).clamp(0.0, 1.0);
        let bend = (s.ior - 1.0) / (s.ior + 1.0);
        let f0 = Vec3::splat(bend * bend).lerp(albedo, metal);
        let v = -d;
        if s.coat > 0.0 && dice.roll() < s.coat * schlick(Vec3::splat(0.04), n.dot(v)).x {
            let half = ggx_half(n, s.coat_rough, dice);
            let out = d - half * 2.0 * d.dot(half);
            if out.dot(face) <= 0.0 {
                break;
            }
            o = point + face * 1e-4;
            d = out.normalize();
            bounce += 1;
            continue;
        }
        let glassy = s.transmission * (1.0 - metal);
        if glassy > 0.0 && dice.roll() < glassy {
            let half = if rough > 0.05 { ggx_half(n, rough, dice) } else { n };
            let eta = if entering { 1.0 / s.ior } else { s.ior };
            let cos = (-d).dot(half).clamp(0.0, 1.0);
            let k = 1.0 - eta * eta * (1.0 - cos * cos);
            let mirror = k < 0.0 || dice.roll() < schlick(Vec3::splat(bend * bend), cos).x;
            if mirror {
                d = (d + half * 2.0 * cos).normalize();
                o = point + face * 1e-4;
            } else {
                d = (d * eta + half * (eta * cos - k.sqrt())).normalize();
                o = point - face * 1e-4;
                carried *= albedo;
            }
            bounce += 1;
            continue;
        }
        for lamp in &world.lamps {
            let (toward, distance, strength) = match lamp.shape {
                LightShape::Sun { angle } => {
                    let dir = (lamp.toward + dice.ball() * angle.to_radians().sin()).normalize();
                    (dir, f32::MAX, lamp.colour)
                }
                LightShape::Point { radius } | LightShape::Spot { radius, .. } => {
                    let target = lamp.at + dice.ball() * radius;
                    let to = target - point;
                    let dist = to.length().max(1e-4);
                    let dir = to / dist;
                    let mut fade = (1.0 - dist / lamp.range.max(0.01)).clamp(0.0, 1.0);
                    fade *= fade;
                    if let LightShape::Spot { cone, .. } = lamp.shape {
                        let inside = (-dir).dot(lamp.toward);
                        let edge = cone.to_radians().cos();
                        fade *= ((inside - edge) / 0.1).clamp(0.0, 1.0);
                    }
                    (dir, dist, lamp.colour * fade)
                }
                LightShape::Area { right, up } => {
                    let target = lamp.at + right * (dice.roll() - 0.5) + up * (dice.roll() - 0.5);
                    let to = target - point;
                    let dist = to.length().max(1e-4);
                    let dir = to / dist;
                    let size = right.cross(up).length();
                    let facing = (-dir).dot(lamp.toward).max(0.0);
                    (dir, dist, lamp.colour * facing * (size / (dist * dist + size * 0.5)))
                }
            };
            if strength.max_element() <= 0.0 || n.dot(toward) <= 0.0 || face.dot(toward) <= 0.0 {
                continue;
            }
            let open = world.through(point + face * 1e-4, toward, distance - 2e-4, time);
            if open.max_element() <= 0.0 {
                continue;
            }
            let spec = gloss(n, v, toward, rough, f0);
            let diffuse = albedo * (1.0 - metal) * n.dot(toward).max(0.0);
            light += (carried * (diffuse + spec) * strength * open).min(Vec3::splat(quality.clamp));
        }
        if bounce == quality.bounces {
            break;
        }
        let shiny = (schlick(f0, n.dot(v)).max_element() * (1.0 - rough * 0.6)).clamp(0.04, 0.96).max(metal);
        if dice.roll() < shiny {
            let half = ggx_half(n, rough, dice);
            let out = d - half * 2.0 * d.dot(half);
            if out.dot(face) <= 0.0 {
                break;
            }
            carried *= schlick(f0, v.dot(half).max(0.0)) / shiny.max(0.04);
            d = out.normalize();
        } else {
            carried *= albedo * (1.0 - metal) / (1.0 - shiny).max(0.04);
            d = cosine(n, dice).normalize();
            if d.dot(face) <= 0.0 {
                break;
            }
        }
        o = point + face * 1e-4;
        if bounce > 2 {
            let keep = carried.max_element().clamp(0.05, 0.95);
            if dice.roll() > keep {
                break;
            }
            carried /= keep;
        }
        bounce += 1;
    }
    if !light.is_finite() {
        light = Vec3::ZERO;
    }
    Traced { colour: light.min(Vec3::splat(quality.clamp * 4.0)), alpha, normal: first_normal, depth: first_depth }
}
fn srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

pub struct Film {
    pub w: u32,
    pub h: u32,
    pub samples: u32,
    pub sum: Vec<[f32; 4]>,
    pub normal: Vec<Vec3>,
    pub depth: Vec<f32>,
}
impl Film {
    pub fn new(w: u32, h: u32) -> Film {
        let n = (w.max(1) * h.max(1)) as usize;
        Film { w: w.max(1), h: h.max(1), samples: 0, sum: vec![[0.0; 4]; n], normal: vec![Vec3::ZERO; n], depth: vec![f32::MAX; n] }
    }
    pub fn pass(&mut self, world: &World, lens: &Lens, quality: Quality, transparent: bool, shutter: bool) {
        let (w, h, pass) = (self.w, self.h, self.samples);
        let aspect = w as f32 / h as f32;
        self.sum
            .par_chunks_mut(w as usize)
            .zip(self.normal.par_chunks_mut(w as usize))
            .zip(self.depth.par_chunks_mut(w as usize))
            .enumerate()
            .for_each(|(y, ((sums, normals), depths))| {
                for x in 0..w as usize {
                    let mut dice = Dice::new(
                        (y as u64 * w as u64 + x as u64 + 1).wrapping_mul(2_654_435_761)
                            ^ u64::from(pass + 1).wrapping_mul(0xD1B5_4A32_D192_ED03),
                    );
                    for _ in 0..3 {
                        dice.roll();
                    }
                    let (jx, jy) = (dice.roll(), dice.roll());
                    let sx = (x as f32 + jx) / w as f32 * 2.0 - 1.0;
                    let sy = 1.0 - (y as f32 + jy) / h as f32 * 2.0;
                    let disk = dice.disk();
                    let (o, d) = lens.ray(sx, sy, aspect, disk);
                    let time = if shutter { dice.roll() } else { 0.0 };
                    let r = trace(world, o, d, time, quality, transparent, &mut dice);
                    let s = &mut sums[x];
                    s[0] += r.colour.x;
                    s[1] += r.colour.y;
                    s[2] += r.colour.z;
                    s[3] += r.alpha;
                    if pass == 0 {
                        normals[x] = r.normal;
                        depths[x] = r.depth;
                    }
                }
            });
        self.samples += 1;
    }
    pub fn linear(&self) -> Vec<[f32; 4]> {
        let k = 1.0 / self.samples.max(1) as f32;
        self.sum.iter().map(|s| [s[0] * k, s[1] * k, s[2] * k, s[3] * k]).collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/pathtrace/tests.rs"]
mod tests;
