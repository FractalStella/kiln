//! Decimate: fewer triangles with nearly the same shape, for models far away. Points slide into a neighbour, always the
//! one that moves the surface least, so what is left is where it was and keeps its UVs, weights and materials.
use crate::gfx::gfx3d::mesh::{
    Edge, Mesh,
    draft::{Corner, Draft, Origin},
    edge,
    layers::{BEVEL, CREASE, MATERIAL, Role, SEAM, SHARP, UV},
};
use glam::{DVec3, Vec3};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

/// How much more a border or a seam counts than the surface beside it.
const BORDER: f64 = 100.0;
/// What a short way is worth where the surface is flat and every way is free: it keeps the triangles even.
const SHORT: f64 = 1e-6;
/// A triangle may not turn further than this, as the cosine, nor become thinner than this share of its longest side.
const TURNED: f32 = 0.2;
const THIN: f32 = 1e-3;

/// How far a place is from some planes, squared and summed.
#[derive(Clone, Copy, Default)]
struct Planes([f64; 10]);
impl Planes {
    fn add_plane(&mut self, n: DVec3, through: DVec3, weight: f64) {
        let d = -n.dot(through);
        let of = [n.x * n.x, n.x * n.y, n.x * n.z, n.x * d, n.y * n.y, n.y * n.z, n.y * d, n.z * n.z, n.z * d, d * d];
        self.0.iter_mut().zip(of).for_each(|(sum, x)| *sum += x * weight);
    }
    fn add(&mut self, other: Planes) {
        self.0.iter_mut().zip(other.0).for_each(|(sum, x)| *sum += x);
    }
    fn at(&self, p: DVec3) -> f64 {
        let [xx, xy, xz, xd, yy, yz, yd, zz, zd, dd] = self.0;
        let square = xx * p.x * p.x + yy * p.y * p.y + zz * p.z * p.z + dd;
        (square + 2.0 * (xy * p.x * p.y + xz * p.x * p.z + yz * p.y * p.z + xd * p.x + yd * p.y + zd * p.z)).max(0.0)
    }
}
/// A step that can be taken: the first point goes into the second. Out of date when one of them has changed since.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Slide {
    /// The bits of the cost, which sort like the cost because it is never below zero.
    cost: u64,
    from: u32,
    to: u32,
    ages: [u32; 2],
}

struct Fewer<'a> {
    mesh: &'a Mesh,
    uvs: Vec<&'a [[f32; 2]]>,
    materials: Option<&'a [i32]>,
    /// The corners of the mesh that each triangle has now; None when it is gone.
    triangles: Vec<Option<[(u32, u32); 3]>>,
    around: Vec<Vec<u32>>,
    planes: Vec<Planes>,
    ages: Vec<u32>,
    /// Where edges with a seam, a crease and such are now.
    marked: HashMap<Edge, u32>,
    next: BinaryHeap<Reverse<Slide>>,
}

/// `keep`: the share of the triangles that stays, 0 to 1.
pub fn decimate(mesh: &Mesh, keep: f32) -> Mesh {
    let count = mesh.corner_count() - 2 * mesh.face_count();
    let target = (count as f32 * keep.clamp(0.0, 1.0)).ceil() as usize;
    if target >= count {
        return mesh.clone();
    }
    let mesh = mesh.triangulate(&(0..mesh.face_count() as u32).collect()).done.mesh;
    let mut fewer = Fewer::new(&mesh);
    let mut left = mesh.face_count();
    while left > target {
        let Some(Reverse(slide)) = fewer.next.pop() else { break };
        let is_new = slide.ages == [fewer.ages[slide.from as usize], fewer.ages[slide.to as usize]];
        if let Some(gone) = is_new.then(|| fewer.slide(slide.from, slide.to)).flatten() {
            left -= gone;
        }
    }
    fewer.finish()
}

impl<'a> Fewer<'a> {
    fn new(mesh: &'a Mesh) -> Fewer<'a> {
        let points = mesh.points().len();
        let marks = [mesh.layer(SEAM, ""), mesh.layer(SHARP, "")];
        let weights = [mesh.layer(CREASE, ""), mesh.layer(BEVEL, "")];
        let is_marked = |e: usize| marks.iter().flatten().any(|m| m[e]) || weights.iter().flatten().any(|w| w[e] > 0.0);
        let mut fewer = Fewer {
            mesh,
            uvs: mesh.layers().iter().filter(|l| l.role == Role::Uv).filter_map(|l| mesh.layer(UV, &l.name)).collect(),
            materials: mesh.layer(MATERIAL, ""),
            triangles: vec![],
            around: vec![vec![]; points],
            planes: vec![Planes::default(); points],
            ages: vec![0; points],
            marked: (0u32..).zip(mesh.edges()).filter(|(e, _)| is_marked(*e as usize)).map(|(i, e)| (*e, i)).collect(),
            next: BinaryHeap::new(),
        };
        for f in 0..mesh.face_count() as u32 {
            let c = mesh.corners(f).start as u32;
            let corners = [c, c + 1, c + 2].map(|c| (mesh.corner_point(c), c));
            let normal = mesh.face_area(f).as_dvec3();
            for (p, _) in corners {
                fewer.around[p as usize].push(f);
                fewer.planes[p as usize].add_plane(normal.normalize_or_zero(), mesh.point(p).as_dvec3(), normal.length());
            }
            fewer.triangles.push(Some(corners));
        }
        for (e, (a, b)) in (0u32..).zip(mesh.edges()) {
            let faces: Vec<u32> = mesh.edge_faces(e).collect();
            if let [f, g] = faces[..]
                && fewer.fits(f, g, *a)
                && fewer.fits(f, g, *b)
                && !fewer.marked.contains_key(&edge(*a, *b))
            {
                continue;
            }
            // A plane that stands on the surface along the edge holds it in place.
            let (from, to) = (mesh.point(*a).as_dvec3(), mesh.point(*b).as_dvec3());
            for f in faces {
                let up = (to - from).cross(mesh.face_normal(f).as_dvec3()).normalize_or_zero();
                for p in [a, b] {
                    fewer.planes[*p as usize].add_plane(up, from, BORDER * from.distance_squared(to));
                }
            }
        }
        for (a, b) in mesh.edges() {
            fewer.ask(*a, *b);
        }
        fewer
    }
    fn corner(&self, triangle: u32, point: u32) -> Option<u32> {
        self.triangles[triangle as usize]?.iter().find(|c| c.0 == point).map(|c| c.1)
    }
    /// Whether two triangles have the same material, and the same place in the picture at a point that they share.
    fn fits(&self, f: u32, g: u32, point: u32) -> bool {
        let (Some(a), Some(b)) = (self.corner(f, point), self.corner(g, point)) else { return false };
        self.materials.is_none_or(|m| m[f as usize] == m[g as usize]) && self.uvs.iter().all(|uv| uv[a as usize] == uv[b as usize])
    }
    /// Puts the cheaper way along an edge in line.
    fn ask(&mut self, a: u32, b: u32) {
        let mut both = self.planes[a as usize];
        both.add(self.planes[b as usize]);
        let [pa, pb] = [a, b].map(|p| self.mesh.point(p).as_dvec3());
        let short = SHORT * pa.distance_squared(pb).powi(2);
        // Either way: when one is refused the other can still be possible.
        for (from, to, at) in [(a, b, pb), (b, a, pa)] {
            let ages = [self.ages[from as usize], self.ages[to as usize]];
            self.next.push(Reverse(Slide { cost: (both.at(at) + short).to_bits(), from, to, ages }));
        }
    }
    /// In rising order.
    fn neighbours(&self, p: u32) -> Vec<u32> {
        let corners = self.around[p as usize].iter().filter_map(|t| self.triangles[*t as usize]).flatten();
        let mut all: Vec<u32> = corners.map(|c| c.0).filter(|q| *q != p).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    /// Whether a triangle has a side here that no other shares.
    fn is_at_border(&self, p: u32) -> bool {
        let triangles = || self.around[p as usize].iter().filter_map(|t| self.triangles[*t as usize]).flatten();
        self.neighbours(p).into_iter().any(|q| triangles().filter(|c| c.0 == q).count() == 1)
    }
    /// Moves a point into another. Returns how many triangles went, or None when that would tear or fold the surface.
    fn slide(&mut self, from: u32, to: u32) -> Option<usize> {
        let all = std::mem::take(&mut self.around[from as usize]);
        let (gone, stay): (Vec<u32>, Vec<u32>) = all.iter().copied().partition(|t| self.corner(*t, to).is_some());
        self.around[from as usize] = all;
        let (here, there) = (self.neighbours(from), self.neighbours(to));
        let shared = here.iter().filter(|p| there.binary_search(p).is_ok()).count();
        if gone.is_empty() || shared != gone.len() {
            return None;
        }
        // Two sides of a strip that meet away from its end would leave it hanging together at one point.
        if gone.len() > 1 && self.is_at_border(from) && self.is_at_border(to) {
            return None;
        }
        let mut new = vec![];
        for t in stay {
            // Its new corner is that of a triangle that goes, on the same side of a seam.
            let like = gone.iter().find(|g| self.fits(t, **g, from))?;
            let corner = self.corner(*like, to)?;
            let old = self.triangles[t as usize]?;
            let now = old.map(|c| if c.0 == from { (to, corner) } else { c });
            if !self.is_sound(old, now) {
                return None;
            }
            new.push((t, now));
        }
        for x in here {
            if let Some(mark) = self.marked.remove(&edge(from, x)).filter(|_| x != to) {
                self.marked.entry(edge(to, x)).or_insert(mark);
            }
        }
        for t in &gone {
            for (p, _) in self.triangles[*t as usize].take().into_iter().flatten() {
                self.around[p as usize].retain(|other| other != t);
            }
        }
        for (t, now) in new {
            self.triangles[t as usize] = Some(now);
            self.around[to as usize].push(t);
        }
        self.around[from as usize].clear();
        let planes = self.planes[from as usize];
        self.planes[to as usize].add(planes);
        self.ages[from as usize] += 1;
        self.ages[to as usize] += 1;
        for x in self.neighbours(to) {
            self.ask(to, x);
        }
        Some(gone.len())
    }
    fn is_sound(&self, old: [(u32, u32); 3], now: [(u32, u32); 3]) -> bool {
        let normal = |t: [(u32, u32); 3]| {
            let [a, b, c] = t.map(|c| self.mesh.point(c.0));
            ((b - a).cross(c - a), [a - b, b - c, c - a].into_iter().map(Vec3::length_squared).fold(0.0, f32::max))
        };
        let ((was, _), (is, longest)) = (normal(old), normal(now));
        is.length() > longest * THIN && was.normalize_or_zero().dot(is.normalize_or_zero()) > TURNED
    }
    fn finish(self) -> Mesh {
        let mut draft = Draft::new(self.mesh);
        for (f, triangle) in (0u32..).zip(&self.triangles) {
            match triangle {
                None => draft.remove_face(f),
                Some(corners) => draft.set_face(f, corners.map(|(point, c)| Corner { point, from: Origin::Same(c) }).to_vec()),
            }
        }
        for ((a, b), old) in &self.marked {
            draft.edge_like(*a, *b, *old);
        }
        draft.finish().mesh
    }
}
