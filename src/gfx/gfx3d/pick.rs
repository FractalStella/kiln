//! What is under the pointer in a 3D view: rays against triangles, planes and lines, and a picker for a scene of any kind.
use super::camera::Cam;
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::{collections::HashMap, hash::Hash, sync::Arc};

pub type Ray = (Vec3, Vec3);

#[derive(Clone, Copy)]
struct Node {
    min: Vec3,
    max: Vec3,
    a: u32,
    b: u32,
    count: u32,
}
pub struct Bvh {
    nodes: Vec<Node>,
    prims: Vec<u32>,
}

fn slab(min: Vec3, max: Vec3, o: Vec3, inv: Vec3, tmax: f32) -> bool {
    let t0 = (min - o) * inv;
    let t1 = (max - o) * inv;
    let tn = t0.min(t1).max_element().max(0.0);
    let tf = t0.max(t1).min_element().min(tmax);
    tn <= tf
}
pub fn ray_aabb(min: Vec3, max: Vec3, o: Vec3, d: Vec3, tmax: f32) -> Option<f32> {
    let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
    let t0 = (min - o) * inv;
    let t1 = (max - o) * inv;
    let tn = t0.min(t1).max_element().max(0.0);
    let tf = t0.max(t1).min_element().min(tmax);
    if tn <= tf { Some(tn) } else { None }
}

fn build_rec(prims: &mut [u32], lo: &[Vec3], hi: &[Vec3], cen: &[Vec3]) -> Vec<Node> {
    let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    let (mut cmn, mut cmx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for &p in prims.iter() {
        mn = mn.min(lo[p as usize]);
        mx = mx.max(hi[p as usize]);
        cmn = cmn.min(cen[p as usize]);
        cmx = cmx.max(cen[p as usize]);
    }
    if prims.len() <= 4 {
        return vec![Node { min: mn, max: mx, a: 0, b: 0, count: prims.len() as u32 }];
    }
    let ext = cmx - cmn;
    let axis = if ext.x >= ext.y && ext.x >= ext.z {
        0
    } else if ext.y >= ext.z {
        1
    } else {
        2
    };
    let mid = prims.len() / 2;
    prims.select_nth_unstable_by(mid, |a, b| {
        cen[*a as usize][axis].partial_cmp(&cen[*b as usize][axis]).unwrap_or(std::cmp::Ordering::Equal)
    });
    let (l, r) = prims.split_at_mut(mid);
    let (ln, rn) = if l.len() + r.len() > 8192 {
        rayon::join(|| build_rec(l, lo, hi, cen), || build_rec(r, lo, hi, cen))
    } else {
        (build_rec(l, lo, hi, cen), build_rec(r, lo, hi, cen))
    };
    let mut nodes = Vec::with_capacity(1 + ln.len() + rn.len());
    nodes.push(Node { min: mn, max: mx, a: 1, b: 1 + ln.len() as u32, count: 0 });
    let (off_l, off_r) = (1u32, 1 + ln.len() as u32);
    for (src, off) in [(ln, off_l), (rn, off_r)] {
        for mut n in src {
            if n.count == 0 {
                n.a += off;
                n.b += off;
            }
            nodes.push(n);
        }
    }
    nodes
}
impl Bvh {
    pub fn build(lo: &[Vec3], hi: &[Vec3]) -> Bvh {
        let cen: Vec<Vec3> = lo.iter().zip(hi).map(|(a, b)| (*a + *b) * 0.5).collect();
        let mut prims: Vec<u32> = (0..lo.len() as u32).collect();
        if prims.is_empty() {
            return Bvh { nodes: vec![], prims };
        }
        let mut nodes = build_rec(&mut prims, lo, hi, &cen);
        fn fix(nodes: &mut [Node], i: usize, first: u32) -> u32 {
            if nodes[i].count > 0 {
                nodes[i].a = first;
                return nodes[i].count;
            }
            let (l, r) = (nodes[i].a as usize, nodes[i].b as usize);
            let nl = fix(nodes, l, first);
            nl + fix(nodes, r, first + nl)
        }
        fix(&mut nodes, 0, 0);
        Bvh { nodes, prims }
    }
    /// The things whose boxes touch this one, and some that lie next to them.
    pub fn touching(&self, low: Vec3, high: Vec3) -> Vec<u32> {
        let mut out = vec![];
        let mut open: Vec<u32> = if self.nodes.is_empty() { vec![] } else { vec![0] };
        while let Some(i) = open.pop() {
            let n = &self.nodes[i as usize];
            if !(n.min.cmple(high).all() && n.max.cmpge(low).all()) {
                continue;
            }
            match n.count {
                0 => open.extend([n.b, n.a]),
                count => out.extend(&self.prims[n.a as usize..(n.a + count) as usize]),
            }
        }
        out
    }
    /// Follows things that moved inside `region`, which holds where they were and where they are; `of` is the box of each.
    /// The tree gets no better by it: build it again now and then.
    pub fn refit(&mut self, region: (Vec3, Vec3), of: &impl Fn(u32) -> (Vec3, Vec3)) {
        if !self.nodes.is_empty() {
            self.refit_at(0, region, of);
        }
    }
    fn refit_at(&mut self, at: usize, (low, high): (Vec3, Vec3), of: &impl Fn(u32) -> (Vec3, Vec3)) {
        let n = self.nodes[at];
        if !(n.min.cmple(high).all() && n.max.cmpge(low).all()) {
            return;
        }
        let (min, max) = if n.count == 0 {
            let [a, b] = [n.a as usize, n.b as usize].map(|next| {
                self.refit_at(next, (low, high), of);
                self.nodes[next]
            });
            (a.min.min(b.min), a.max.max(b.max))
        } else {
            let boxes = self.prims[n.a as usize..(n.a + n.count) as usize].iter().map(|p| of(*p));
            boxes.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or((n.min, n.max))
        };
        (self.nodes[at].min, self.nodes[at].max) = (min, max);
    }
    /// How much a ray has to look through: the surface of all the boxes.
    pub fn cost(&self) -> f32 {
        let area = |n: &Node| {
            let s = n.max - n.min;
            s.x * s.y + s.y * s.z + s.z * s.x
        };
        self.nodes.iter().map(area).sum()
    }
    pub fn closest(&self, o: Vec3, d: Vec3, mut tmax: f32, mut test: impl FnMut(u32, f32) -> Option<f32>) -> Option<(u32, f32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut best = None;
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            if !slab(n.min, n.max, o, inv, tmax) {
                continue;
            }
            if n.count > 0 {
                for k in n.a..n.a + n.count {
                    let p = self.prims[k as usize];
                    if let Some(t) = test(p, tmax) {
                        if t < tmax {
                            tmax = t;
                            best = Some((p, t));
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = n.b;
                stack[sp + 1] = n.a;
                sp += 2;
            }
        }
        best
    }
}

impl Bvh {
    /// The thing nearest to a place, by the square of the distance that `far` gives.
    fn nearest(&self, at: Vec3, far: impl Fn(u32) -> f32) -> Option<(u32, f32)> {
        let to_box = |n: &Node| (at - at.clamp(n.min, n.max)).length_squared();
        let mut best: Option<(u32, f32)> = None;
        let mut open: Vec<(u32, f32)> = self.nodes.first().map(|n| (0, to_box(n))).into_iter().collect();
        while let Some((i, distance)) = open.pop() {
            if best.is_some_and(|b| b.1 <= distance) {
                continue;
            }
            let n = &self.nodes[i as usize];
            if n.count > 0 {
                for p in &self.prims[n.a as usize..(n.a + n.count) as usize] {
                    let distance = far(*p);
                    if best.is_none_or(|b| distance < b.1) {
                        best = Some((*p, distance));
                    }
                }
                continue;
            }
            let mut next = [n.a, n.b].map(|k| (k, to_box(&self.nodes[k as usize])));
            // The nearer one comes off last in, first out.
            next.sort_by(|a, b| b.1.total_cmp(&a.1));
            open.extend(next);
        }
        best
    }
}

/// A mesh's triangles, ready for rays.
pub struct MeshBvh {
    bvh: Bvh,
    tris: Vec<[Vec3; 3]>,
    face: Vec<u32>,
}
pub struct Hit {
    pub t: f32,
    pub face: u32,
    pub normal: Vec3,
}
impl MeshBvh {
    /// From triangles and, for each, the face it is part of.
    pub fn new(tris: Vec<[Vec3; 3]>, face: Vec<u32>) -> MeshBvh {
        let lo: Vec<Vec3> = tris.par_iter().map(|t| t[0].min(t[1]).min(t[2])).collect();
        let hi: Vec<Vec3> = tris.par_iter().map(|t| t[0].max(t[1]).max(t[2])).collect();
        MeshBvh { bvh: Bvh::build(&lo, &hi), tris, face }
    }
    /// The box around the triangles.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bvh.nodes.first().map_or((Vec3::ZERO, Vec3::ZERO), |n| (n.min, n.max))
    }
    pub fn triangles(&self) -> &[[Vec3; 3]] {
        &self.tris
    }
    /// The place of the surface that is nearest to another place, and its face.
    pub fn nearest(&self, to: Vec3) -> Option<(Vec3, u32)> {
        let on = |i: u32| nearest_on_triangle(to, &self.tris[i as usize]);
        let (i, _) = self.bvh.nearest(to, |i| on(i).distance_squared(to))?;
        Some((on(i), self.face[i as usize]))
    }
    pub fn raycast(&self, o: Vec3, d: Vec3, tmax: f32) -> Option<Hit> {
        let tris = &self.tris;
        self.bvh.closest(o, d, tmax, |p, tm| tri_hit(&tris[p as usize], o, d).filter(|t| *t < tm)).map(|(p, t)| {
            let tr = &tris[p as usize];
            Hit { t, face: self.face[p as usize], normal: (tr[1] - tr[0]).cross(tr[2] - tr[0]).normalize_or_zero() }
        })
    }
}
/// The place on a triangle that is nearest to another place.
pub fn nearest_on_triangle(p: Vec3, &[a, b, c]: &[Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3).max(1e-20));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6).max(1e-20));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-20));
    }
    let denom = 1.0 / (va + vb + vc).max(1e-20);
    a + ab * (vb * denom) + ac * (vc * denom)
}
/// How much each corner of a triangle counts at a place on it.
pub fn corner_shares([a, b, c]: &[Vec3; 3], at: Vec3) -> Vec3 {
    let whole = (*b - *a).cross(*c - *a);
    let part = |a: &Vec3, b: &Vec3| (*a - at).cross(*b - at).dot(whole) / whole.length_squared();
    Vec3::new(part(b, c), part(c, a), part(a, b))
}
/// How far along the ray it meets the triangle, in front of its start.
pub fn tri_hit(t: &[Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
    line_triangle((o, d), t, 0.0).filter(|t| *t > 1e-6)
}
/// The same, also behind its start, and as much beside the triangle as `slack`, a share of its size: rays that must not
/// slip through between two triangles.
pub fn line_triangle((o, d): Ray, t: &[Vec3; 3], slack: f32) -> Option<f32> {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(-slack..=1.0 + slack).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    (v >= -slack && u + v <= 1.0 + slack).then(|| e2.dot(q) * inv)
}

/// How far along the ray the plane through `p` lies, also behind its start.
pub fn plane_distance((o, d): Ray, p: Vec3, n: Vec3) -> Option<f32> {
    let den = d.dot(n);
    (den.abs() >= 1e-7).then(|| (p - o).dot(n) / den)
}
/// Where the ray meets the plane through `p`, also behind its start.
pub fn line_plane(ray: Ray, p: Vec3, n: Vec3) -> Option<Vec3> {
    plane_distance(ray, p, n).map(|t| ray.0 + ray.1 * t)
}
/// Where the ray meets the plane through `p`, in front of its start.
pub fn ray_plane(ray: Ray, p: Vec3, n: Vec3) -> Option<Vec3> {
    plane_distance(ray, p, n).filter(|t| *t >= 0.0).map(|t| ray.0 + ray.1 * t)
}
/// How near the ray passes the line from `a` to `b`, and how far along the ray that is.
pub fn ray_segment((o, d): Ray, a: Vec3, b: Vec3) -> (f32, f32) {
    let u = d;
    let v = b - a;
    let w = o - a;
    let (aa, bb, cc, dd, ee) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let den = aa * cc - bb * bb;
    let t = if den.abs() < 1e-9 { ee / cc.max(1e-9) } else { (aa * ee - bb * dd) / den }.clamp(0.0, 1.0);
    let s = ((bb * t - dd) / aa.max(1e-9)).max(0.0);
    ((o + u * s - (a + v * t)).length(), s)
}

/// What a click has to meet to take something.
#[derive(Clone, Copy)]
pub enum Shape {
    /// The triangles of `Bodies::surface`.
    Surface,
    /// The lines of `Bodies::wires`.
    Wires,
    /// From the origin up the Y axis, as wide as `width` says for a length and a place along it (0 to 1).
    Bone { length: f32, width: fn(f32, f32) -> f32 },
    /// A light, a camera, an empty: a ball around the origin.
    Marker,
}

/// The things of a scene, by number, as the picker sees them. Everything but `world` is in the thing's own space.
pub trait Bodies: Sync {
    type Id: Copy + Eq + Hash + Send + Sync;
    fn count(&self) -> usize;
    fn id(&self, i: usize) -> Self::Id;
    fn world(&self, i: usize) -> Mat4;
    fn shape(&self, i: usize) -> Shape;
    /// Changes whenever the surface or the bounds do: what the picker keeps goes by it.
    fn key(&self, i: usize) -> u64;
    /// The box around it, or None to take the one of its surface.
    fn bounds(&self, i: usize) -> Option<(Vec3, Vec3)>;
    fn surface(&self, i: usize) -> MeshBvh;
    fn wires(&self, _i: usize) -> Vec<(Vec3, Vec3)> {
        vec![]
    }
    /// When the surface shown has other faces than the mesh that is edited (modifiers): the key of that mesh.
    fn edited_key(&self, _i: usize) -> Option<u64> {
        None
    }
    /// The surface of the mesh that is edited, asked for only after a key.
    fn edited_surface(&self, i: usize) -> MeshBvh {
        self.surface(i)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PickHit<Id> {
    pub id: Id,
    pub face: Option<u32>,
    pub point: Vec3,
    pub normal: Vec3,
    pub t: f32,
}

/// How far beside a bone, wire, light or marker a click still takes it.
#[derive(Clone, Copy)]
struct Margin {
    fixed: f32,
    per_metre: f32,
}
impl Default for Margin {
    fn default() -> Self {
        Margin { fixed: 0.0, per_metre: 0.01 }
    }
}
impl Margin {
    const POINTS: f32 = 8.0;
    fn at(self, distance: f32) -> f32 {
        self.fixed + self.per_metre * distance
    }
}

/// The radius a marker takes a click in, in metres.
const MARKER: f32 = 0.3;

type Kept<Id> = HashMap<Id, (u64, Arc<MeshBvh>)>;

/// Finds what a ray meets, and keeps what it worked out for the next one.
pub struct Picker<Id> {
    margin: Margin,
    surfaces: Kept<Id>,
    edited: Kept<Id>,
    bounds: HashMap<Id, (u64, Vec3, Vec3)>,
}
impl<Id> Default for Picker<Id> {
    fn default() -> Self {
        Picker { margin: Margin::default(), surfaces: HashMap::new(), edited: HashMap::new(), bounds: HashMap::new() }
    }
}

fn kept<Id: Copy + Eq + Hash>(store: &mut Kept<Id>, id: Id, key: u64, build: impl FnOnce() -> MeshBvh) -> Arc<MeshBvh> {
    match store.get(&id) {
        Some((k, b)) if *k == key => b.clone(),
        _ => {
            let b = Arc::new(build());
            store.insert(id, (key, b.clone()));
            b
        }
    }
}
/// Half the width of the bone from `a` to `b` beside the point `p`.
fn bone_width(a: Vec3, b: Vec3, p: Vec3, width: fn(f32, f32) -> f32) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
    width(a.distance(b), along)
}

impl<Id: Copy + Eq + Hash + Send + Sync> Picker<Id> {
    pub fn invalidate(&mut self) {
        self.surfaces.clear();
        self.edited.clear();
        self.bounds.clear();
    }
    /// The clicks that follow come through this camera, in a view `height` points high.
    pub fn look_through(&mut self, cam: &Cam, height: f32) {
        let one = Margin::POINTS * cam.pixel_scale(cam.eye() + cam.forward(), height.max(1.0));
        self.margin = if cam.is_ortho() { Margin { fixed: one, per_metre: 0.0 } } else { Margin { fixed: 0.0, per_metre: one } };
    }
    fn surface<B: Bodies<Id = Id>>(&mut self, bodies: &B, i: usize) -> Arc<MeshBvh> {
        kept(&mut self.surfaces, bodies.id(i), bodies.key(i), || bodies.surface(i))
    }
    /// Boxes for the things that `takes` lets through.
    fn ensure_bounds<B: Bodies<Id = Id>>(&mut self, bodies: &B, takes: &(dyn Fn(usize) -> bool + Sync)) {
        let known = &self.bounds;
        let missing: Vec<(usize, u64, Option<(Vec3, Vec3)>)> = (0..bodies.count())
            .into_par_iter()
            .filter(|&i| takes(i))
            .map(|i| (i, bodies.key(i)))
            .filter(|(i, key)| known.get(&bodies.id(*i)).is_none_or(|b| b.0 != *key))
            .map(|(i, key)| (i, key, bodies.bounds(i)))
            .collect();
        for (i, key, bounds) in missing {
            let (lo, hi) = bounds.unwrap_or_else(|| self.surface(bodies, i).bounds());
            self.bounds.insert(bodies.id(i), (key, lo, hi));
        }
    }
    /// The nearest thing on the ray, of those that `takes` lets through.
    pub fn pick<B: Bodies<Id = Id>>(&mut self, bodies: &B, ray: Ray, takes: &(dyn Fn(usize) -> bool + Sync)) -> Option<PickHit<Id>> {
        self.ensure_bounds(bodies, takes);
        let (o, d) = ray;
        let bounds = &self.bounds;
        let mut candidates: Vec<(usize, f32)> = (0..bodies.count())
            .into_par_iter()
            .filter(|&i| takes(i))
            .filter_map(|i| {
                let (_, lo, hi) = bounds.get(&bodies.id(i))?;
                let inv = bodies.world(i).inverse();
                let pad = Vec3::splat(if matches!(bodies.shape(i), Shape::Wires) { 0.15 } else { 1e-3 });
                ray_aabb(*lo - pad, *hi + pad, inv.transform_point3(o), inv.transform_vector3(d), f32::INFINITY).map(|t| (i, t))
            })
            .collect();
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut best: Option<PickHit<Id>> = None;
        for (i, near) in candidates {
            if best.is_some_and(|b| near > b.t) {
                break;
            }
            let id = bodies.id(i);
            let world = bodies.world(i);
            let beside = |t: f32| PickHit { id, face: None, point: o + d * t, normal: Vec3::Y, t };
            let hit = match bodies.shape(i) {
                Shape::Surface => self.surface_hit(bodies, i, ray, best.map_or(f32::INFINITY, |b| b.t)),
                Shape::Wires => bodies
                    .wires(i)
                    .into_iter()
                    .filter_map(|(a, b)| {
                        let (dist, t) = ray_segment(ray, world.transform_point3(a), world.transform_point3(b));
                        (dist <= self.margin.at(t * d.length())).then(|| beside(t))
                    })
                    .min_by(|a, b| a.t.total_cmp(&b.t)),
                Shape::Bone { length, width } => {
                    let (a, b) = (world.transform_point3(Vec3::ZERO), world.transform_point3(Vec3::Y * length));
                    let (dist, t) = ray_segment(ray, a, b);
                    (dist < bone_width(a, b, o + d * t, width) + self.margin.at(t * d.length())).then(|| beside(t))
                }
                Shape::Marker => {
                    let from = o - world.transform_point3(Vec3::ZERO);
                    let along = from.dot(d);
                    let inside = along * along - (from.dot(from) - MARKER * MARKER);
                    (inside >= 0.0).then(|| -along - inside.sqrt()).filter(|t| *t > 0.0).map(beside)
                }
            };
            if let Some(h) = hit.filter(|h| best.is_none_or(|b| h.t < b.t)) {
                best = Some(h);
            }
        }
        best
    }
    fn surface_hit<B: Bodies<Id = Id>>(&mut self, bodies: &B, i: usize, (o, d): Ray, reach: f32) -> Option<PickHit<Id>> {
        let world = bodies.world(i);
        let inv = world.inverse();
        let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
        let hit = self.surface(bodies, i).raycast(lo, ld, reach)?;
        let face = match bodies.edited_key(i) {
            Some(key) => {
                kept(&mut self.edited, bodies.id(i), key, || bodies.edited_surface(i)).raycast(lo, ld, f32::INFINITY).map(|h| h.face)
            }
            None => Some(hit.face),
        };
        let normal = world.transform_vector3(hit.normal).normalize_or_zero();
        Some(PickHit { id: bodies.id(i), face, point: o + d * hit.t, normal, t: hit.t })
    }
    /// What the ray meets of one thing, whether or not something stands before it.
    pub fn pick_one<B: Bodies<Id = Id>>(&mut self, bodies: &B, i: usize, ray: Ray) -> Option<PickHit<Id>> {
        self.surface_hit(bodies, i, ray, f32::INFINITY)
    }
    /// What a click takes: like `pick`, but the bones and markers that `helper` lets through win from the mesh around them.
    pub fn pick_select<B: Bodies<Id = Id>>(
        &mut self,
        bodies: &B,
        ray: Ray,
        mesh: &(dyn Fn(usize) -> bool + Sync),
        helper: &dyn Fn(usize) -> bool,
    ) -> Option<PickHit<Id>> {
        let behind = self.pick(bodies, ray, mesh);
        let o = ray.0;
        let length = ray.1.length().max(1e-9);
        let d = ray.1.normalize_or_zero();
        let mut candidates: Vec<(f32, PickHit<Id>, Vec3)> = vec![];
        for i in (0..bodies.count()).filter(|&i| helper(i)) {
            let world = bodies.world(i);
            let a = world.transform_point3(Vec3::ZERO);
            let (dist, t, reach, at) = match bodies.shape(i) {
                Shape::Bone { length, width } => {
                    let b = world.transform_point3(Vec3::Y * length);
                    let (dist, t) = ray_segment((o, d), a, b);
                    let at = o + d * t;
                    (dist, t, bone_width(a, b, at, width) + self.margin.at(t), at)
                }
                Shape::Marker => {
                    let t = (a - o).dot(d).max(0.0);
                    ((o + d * t - a).length(), t, MARKER.max(self.margin.at(t)), a)
                }
                Shape::Surface | Shape::Wires => continue,
            };
            if dist <= reach {
                let hit = PickHit { id: bodies.id(i), face: None, point: o + d * t, normal: Vec3::Y, t: t / length };
                candidates.push((dist / reach + t * 1e-3, hit, at));
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let before = behind.and_then(|m| {
            let i = (0..bodies.count()).find(|&i| bodies.id(i) == m.id)?;
            let (_, lo, hi) = self.bounds.get(&m.id)?;
            Some((m.t * length, bodies.world(i).inverse(), *lo, *hi))
        });
        for (_, hit, at) in candidates {
            let Some((mesh_t, inv, lo, hi)) = before else { return Some(hit) };
            let own = inv.transform_point3(at);
            let pad = (hi - lo).max_element() * 0.02;
            let in_front = hit.t * length <= mesh_t + (0.02 * mesh_t).max(0.05);
            if in_front || (own.cmpge(lo - pad).all() && own.cmple(hi + pad).all()) {
                return Some(hit);
            }
        }
        behind
    }
    /// The middle of thing `i` between where the ray goes in at `hit` and where it comes out: where a bone belongs.
    pub fn inside<B: Bodies<Id = Id>>(&mut self, bodies: &B, i: usize, hit: &PickHit<Id>, d: Vec3) -> Vec3 {
        let through = d.normalize_or_zero();
        self.pick_one(bodies, i, (hit.point + through * 1e-3, through)).map_or(hit.point, |out| hit.point.lerp(out.point, 0.5))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/pick/tests.rs"]
mod tests;
