//! Detail levels: a simple mesh, and what sculpting adds to it each time it is subdivided. What is added stands on the level
//! under it, so a change of the simple form takes the fine detail along. It lies in layers, each as strong as wanted.
use super::{
    Mesh,
    bytes::{Reader, put_header, put_places},
    layers::{FACE_SET, HIDDEN, MASK, Role},
    modify::round::subdivision,
};
use glam::{Mat3, Mat4, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};

/// More faces than this are too many to sculpt smoothly.
pub const MOST_FACES: usize = 400_000;
pub const MOST_LEVELS: usize = 6;
/// A layer weaker than this cannot be sculpted: a small stroke would be a huge one in it.
const FAINTEST: f32 = 0.05;
/// How often the levels under a sculpted one are corrected until they give it when they are subdivided.
const TRIES: usize = 6;

pub type Refusal = &'static str;
/// What of a mesh is as it is at the level shown, not on the simple mesh.
const MARKS: &[Role] = &[Role::Mask, Role::FaceSet, Role::Hidden];
const ADDED: Refusal = "Points were added or removed at a finer level: undo that, or apply the levels";

#[derive(Clone, PartialEq, Debug)]
pub struct Layer {
    pub name: String,
    pub is_shown: bool,
    /// 0 to 1, and more to exaggerate.
    pub amount: f32,
    /// How far each point stands from where the level under it puts it, level by level. None where it has nothing.
    by: Vec<Option<Arc<Vec<Vec3>>>>,
}
impl Layer {
    fn new(name: String) -> Layer {
        Layer { name, is_shown: true, amount: 1.0, by: vec![] }
    }
    fn at(&self, level: usize) -> Option<&Arc<Vec<Vec3>>> {
        self.by.get(level)?.as_ref()
    }
    fn weight(&self) -> f32 {
        if self.is_shown { self.amount } else { 0.0 }
    }
    fn set(&mut self, level: usize, to: Vec<Vec3>) {
        if self.by.len() <= level {
            self.by.resize(level + 1, None);
        }
        self.by[level] = to.iter().any(|v| *v != Vec3::ZERO).then(|| Arc::new(to));
    }
}

/// The mesh that a level stands on, and the frame of each of its points.
type Ground = (Mesh, Vec<Mat3>);

/// The levels of one mesh. The mesh itself shows one of them, and has the last strokes: `take` brings those in.
#[derive(Clone, Debug)]
pub struct Levels {
    base: Mesh,
    /// The first is the form itself, always whole.
    layers: Vec<Layer>,
    active: usize,
    level: usize,
    top: usize,
    /// What the level that shows stands on. It is slow to make, so it is kept until something under that level changes.
    ground: OnceLock<Arc<Ground>>,
}

impl PartialEq for Levels {
    fn eq(&self, other: &Levels) -> bool {
        let numbers = |l: &Levels| (l.active, l.level, l.top);
        numbers(self) == numbers(other) && self.layers == other.layers && self.base.is_same(&other.base)
    }
}

#[derive(Serialize, Deserialize)]
struct Header {
    active: usize,
    level: usize,
    top: usize,
    base: usize,
    layers: Vec<LayerHeader>,
}
#[derive(Serialize, Deserialize)]
struct LayerHeader {
    name: String,
    is_shown: bool,
    amount: f32,
    /// How many points it moves at each level.
    points: Vec<usize>,
}

impl Levels {
    /// For saved files.
    pub fn to_bytes(&self) -> Vec<u8> {
        let base = self.base.to_bytes();
        let layer = |l: &Layer| {
            let points = l.by.iter().map(|by| by.as_ref().map_or(0, |by| by.len())).collect();
            LayerHeader { name: l.name.clone(), is_shown: l.is_shown, amount: l.amount, points }
        };
        let Levels { active, level, top, .. } = *self;
        let header = Header { active, level, top, base: base.len(), layers: self.layers.iter().map(layer).collect() };
        let mut out = vec![];
        put_header(&mut out, &header);
        out.extend(base);
        self.layers.iter().flat_map(|l| l.by.iter().flatten()).for_each(|by| put_places(&mut out, by));
        out
    }
    /// None when these are not the bytes of sound levels.
    pub fn from_bytes(bytes: &[u8]) -> Option<Levels> {
        let mut from = Reader(bytes);
        let header: Header = from.header()?;
        let base = Mesh::from_bytes(from.take(header.base)?)?;
        let mut layers = vec![];
        for LayerHeader { name, is_shown, amount, points } in header.layers {
            let mut level = |count: usize| {
                let places = from.real(count)?.into_iter().map(Vec3::from_array).collect();
                Some((count > 0).then(|| Arc::new(places)))
            };
            let by = points.into_iter().map(&mut level).collect::<Option<_>>()?;
            layers.push(Layer { name, is_shown, amount, by });
        }
        let Header { active, level, top, .. } = header;
        let is_sound = active < layers.len() && level <= top && top <= MOST_LEVELS && from.0.is_empty();
        let levels = Levels { base, layers, active, level, top, ground: OnceLock::new() };
        let fits = |l: &Layer| l.by.iter().enumerate().all(|(k, by)| by.as_ref().is_none_or(|by| k <= top && by.len() == levels.points(k)));
        (is_sound && levels.layers.iter().all(fits)).then_some(levels)
    }
    pub fn new(mesh: &Mesh) -> Levels {
        Levels { base: mesh.clone(), layers: vec![Layer::new("Form".into())], active: 0, level: 0, top: 0, ground: OnceLock::new() }
    }
    pub fn level(&self) -> usize {
        self.level
    }
    pub fn top(&self) -> usize {
        self.top
    }
    /// Whether there is anything here that the simple mesh has not.
    pub fn is_detailed(&self) -> bool {
        self.top > 0 || self.layers.len() > 1
    }
    /// Whether the simple mesh has the same faces as this one, so that the detail can stay on it.
    pub fn fits(&self, simple: &Mesh) -> bool {
        self.base.is_shaped_as(simple)
    }
    /// How many faces a level has: each corner of a face becomes one in the next.
    pub fn faces(&self, level: usize) -> usize {
        if level == 0 { self.base.face_count() } else { self.base.corner_count() << (2 * (level - 1)) }
    }
    /// How many points a level has: subdividing adds one for each edge and each face.
    fn points(&self, level: usize) -> usize {
        let (mut points, mut edges) = (self.base.points().len(), self.base.edges().len());
        for k in 0..level {
            points += edges + self.faces(k);
            // Every edge becomes two, and one goes from its middle into each face at it.
            edges = edges * 2 + self.corners(k);
        }
        points
    }
    fn corners(&self, level: usize) -> usize {
        self.base.corner_count() << (2 * level)
    }
    /// Takes the simple mesh as it was changed elsewhere, with the last strokes of `mesh`. Gives the mesh that shows the
    /// level now. One with other faces drops all detail.
    pub fn follow(&mut self, mesh: &Mesh, simple: &Mesh) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        // Hiding works on the simple mesh too, and then that is the newest.
        let hidden = |m: &Mesh| m.layer(HIDDEN, "").filter(|all| all.contains(&true)).map(<[bool]>::to_vec);
        let has_hidden = hidden(simple) != hidden(&self.base);
        // The change is one of the form, whatever is being sculpted.
        let (level, active) = (std::mem::take(&mut self.level), std::mem::take(&mut self.active));
        self.ground = OnceLock::new();
        self.take(simple)?;
        (self.level, self.active) = (level.min(self.top), active.min(self.layers.len() - 1));
        self.ground = OnceLock::new();
        // Its mask, face sets and hidden faces are the newest ones at its own level.
        let mut shown = self.show_again(if self.level == 0 { simple } else { mesh })?;
        if has_hidden {
            carry(simple, 0, &mut shown, self.level, &[Role::Hidden]);
        }
        Ok(shown)
    }
    /// The same detail on the same mesh, moved, turned or stretched. What `mesh` shows must have been taken in.
    pub fn placed(&self, m: Mat4) -> Levels {
        let mut new = Levels { base: self.base.placed(m), ground: OnceLock::new(), ..self.clone() };
        let turn = Mat3::from_mat4(m);
        for level in 0..=self.top {
            if self.layers.iter().all(|l| l.at(level).is_none()) {
                continue;
            }
            let (was, is) = (frames(&self.under(level)), frames(&new.under(level)));
            for (old, new) in self.layers.iter().zip(&mut new.layers) {
                let Some(by) = old.at(level) else { continue };
                let moved = by.par_iter().zip(&was).zip(&is).map(|((by, was), is)| is.transpose() * (turn * (*was * *by)));
                new.by[level] = Some(Arc::new(moved.collect()));
            }
        }
        new
    }
    /// The memory of the parts that these do not share with the others, for undo.
    pub fn bytes_beside(&self, other: Option<&Levels>) -> usize {
        let empty = Mesh::default();
        let theirs: Vec<_> = other.iter().flat_map(|o| &o.layers).flat_map(|l| l.by.iter().flatten()).map(Arc::as_ptr).collect();
        let own = self.layers.iter().flat_map(|l| l.by.iter().flatten()).filter(|by| !theirs.contains(&Arc::as_ptr(by)));
        let theirs = other.and_then(|o| o.ground.get());
        let ground = self.ground.get().filter(|own| theirs.is_none_or(|t| !Arc::ptr_eq(t, own)));
        self.base.bytes_beside(other.map_or(&empty, |o| &o.base))
            + own.map(|by| size_of_val(by.as_slice())).sum::<usize>()
            + ground.map_or(0, |g| g.0.bytes_beside(&empty) + size_of_val(g.1.as_slice()))
    }
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }
    pub fn active(&self) -> usize {
        self.active
    }
    /// Why the current layer cannot be sculpted.
    pub fn why_not(&self) -> Option<Refusal> {
        let layer = &self.layers[self.active];
        if !layer.is_shown {
            return Some("This sculpt layer is hidden: show it first");
        }
        (layer.amount < FAINTEST).then_some("This sculpt layer is too weak to sculpt: make it stronger first")
    }
    /// How far all the layers move the points of a level, or only those that `take` picks.
    fn sum(&self, level: usize, count: usize, take: impl Fn(usize) -> bool) -> Vec<Vec3> {
        let mut sum = vec![Vec3::ZERO; count];
        for (_, layer) in self.layers.iter().enumerate().filter(|(k, _)| take(*k)) {
            let weight = layer.weight();
            if let Some(by) = layer.at(level).filter(|by| by.len() == count && weight != 0.0) {
                sum.par_iter_mut().zip(by.par_iter()).for_each(|(sum, by)| *sum += *by * weight);
            }
        }
        sum
    }
    /// What a level stands on: the simple mesh, or the level under it subdivided.
    fn under(&self, level: usize) -> Mesh {
        if level == 0 { self.base.clone() } else { subdivision(&self.build(level - 1)) }
    }
    fn ground(&self) -> Arc<Ground> {
        self.ground.get_or_init(|| Arc::new(framed(self.under(self.level)))).clone()
    }
    /// Whether the level that shows stands on something of this layer.
    fn is_under(&self, layer: usize) -> bool {
        self.layers.get(layer).is_some_and(|l| l.by.iter().take(self.level).any(Option::is_some))
    }
    /// The simple mesh as it looks at a level without what was sculpted over it.
    pub fn smooth(&self, level: usize) -> Mesh {
        (0..level).fold(self.build(0), |mesh, _| subdivision(&mesh))
    }
    pub fn build(&self, level: usize) -> Mesh {
        let level = level.min(self.top);
        let ground = if level == self.level { self.ground() } else { Arc::new(framed(self.under(level))) };
        let (mut mesh, frames) = (ground.0.clone(), &ground.1);
        let by = self.sum(level, mesh.points().len(), |_| true);
        if by.iter().any(|v| *v != Vec3::ZERO) {
            mesh.points_mut().par_iter_mut().zip(frames).zip(by).for_each(|((p, f), by)| *p += *f * by);
        }
        mesh
    }
    /// Brings in the mesh as it is now. Points that were added or removed at the simple level drop the finer ones: true
    /// then.
    pub fn take(&mut self, mesh: &Mesh) -> Result<bool, Refusal> {
        if self.level == 0 && !self.base.is_shaped_as(mesh) {
            let had = self.is_detailed();
            *self = Levels::new(mesh);
            return Ok(had);
        }
        let ground = self.ground();
        if !ground.0.is_shaped_as(mesh) {
            return Err(ADDED);
        }
        if self.level == 0 {
            // Its UVs, colours and the like, on the points as they were.
            self.base = mesh.clone();
            self.base.points_mut().copy_from_slice(ground.0.points());
            self.ground = OnceLock::new();
        }
        let (is, others) = (differences(&ground, mesh), self.sum(self.level, mesh.points().len(), |k| k != self.active));
        let layer = &mut self.layers[self.active];
        let weight = layer.weight();
        if weight < FAINTEST {
            return Ok(false);
        }
        let own: Vec<Vec3> = is.par_iter().zip(others).map(|(is, others)| (*is - others) / weight).collect();
        // What only comes from rounding is no change, or every look at a level would count as work.
        let was = layer.at(self.level);
        let is_near = |(k, v): (usize, &Vec3)| v.distance(was.map_or(Vec3::ZERO, |was| was[k])) <= close(v);
        if !own.par_iter().enumerate().all(is_near) {
            layer.set(self.level, own);
        }
        Ok(false)
    }
    /// Why there can be no finer level than there is.
    pub fn why_no_level(&self) -> Option<Refusal> {
        if self.top >= MOST_LEVELS {
            return Some("Six levels is the most");
        }
        let is_too_fine = self.faces(self.top + 1) > MOST_FACES;
        is_too_fine.then_some("The next level would have over 400,000 faces: too many to sculpt smoothly")
    }
    /// Why no level can be dropped.
    pub fn why_no_drop(&self) -> Option<Refusal> {
        (self.level == self.top).then_some("There is no finer level than this one")
    }
    /// Why the simple mesh cannot take the form of the level that shows.
    pub fn why_no_reshape(&self) -> Option<Refusal> {
        if self.level == 0 {
            return Some("Show a finer level first: the simple mesh takes its form");
        }
        (self.layers.len() > 1).then_some("Join the sculpt layers first: they stand on the form that would change")
    }
    /// One finer level than there is. Gives the mesh that shows it.
    pub fn add_level(&mut self, mesh: &Mesh) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        if let Some(why) = self.why_no_level() {
            return Err(why);
        }
        self.top += 1;
        self.show(mesh, self.top)
    }
    /// Shows another level.
    pub fn show(&mut self, mesh: &Mesh, level: usize) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        let was = self.level;
        self.level = level.min(self.top);
        if self.level != was {
            self.ground = OnceLock::new();
        }
        let mut new = self.build(self.level);
        carry(mesh, was, &mut new, self.level, MARKS);
        Ok(new)
    }
    /// Drops the levels that are finer than the one that shows.
    pub fn drop_finer(&mut self, mesh: &Mesh) -> Result<(), Refusal> {
        self.take(mesh)?;
        self.top = self.level;
        self.layers.iter_mut().for_each(|l| l.by.truncate(self.top + 1));
        Ok(())
    }
    /// Gives the simpler levels the form that was sculpted on this one, as near as they can. Gives the mesh that shows it,
    /// which is the same.
    pub fn reshape_simpler(&mut self, mesh: &Mesh) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        if let Some(why) = self.why_no_reshape() {
            return Err(why);
        }
        let wanted: Vec<Mesh> = (0..=self.level).map(|k| self.build(k)).collect();
        let mut above = wanted[self.level].clone();
        let mut shapes = vec![above.clone()];
        for k in (0..self.level).rev() {
            let mut below = wanted[k].clone();
            for _ in 0..TRIES {
                let smooth = subdivision(&below);
                below.points_mut().iter_mut().enumerate().for_each(|(i, p)| *p += above.points()[i] - smooth.points()[i]);
            }
            shapes.push(below.clone());
            above = below;
        }
        shapes.reverse();
        self.base.points_mut().copy_from_slice(shapes[0].points());
        self.layers[0].by.iter_mut().take(1).for_each(|by| *by = None);
        for k in 1..=self.level {
            self.layers[0].set(k, differences(&framed(subdivision(&shapes[k - 1])), &shapes[k]));
        }
        self.ground = OnceLock::new();
        Ok(mesh.clone())
    }

    /// A new layer over the others, to sculpt on.
    pub fn add_layer(&mut self, mesh: &Mesh, name: String) -> Result<(), Refusal> {
        self.take(mesh)?;
        self.layers.push(Layer::new(name));
        self.active = self.layers.len() - 1;
        Ok(())
    }
    pub fn pick_layer(&mut self, mesh: &Mesh, k: usize) -> Result<(), Refusal> {
        self.take(mesh)?;
        self.active = k.min(self.layers.len() - 1);
        Ok(())
    }
    /// Changes the settings of a layer. Gives the mesh that shows it. The form itself has none.
    pub fn change_layer(&mut self, mesh: &Mesh, k: usize, change: impl FnOnce(&mut Layer)) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        if self.is_under(k) {
            self.ground = OnceLock::new();
        }
        if let Some(layer) = self.layers.get_mut(k) {
            change(layer);
            if k == 0 {
                (layer.is_shown, layer.amount) = (true, 1.0);
            }
        }
        self.show_again(mesh)
    }
    pub fn delete_layer(&mut self, mesh: &Mesh, k: usize) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        if k == 0 || k >= self.layers.len() {
            return Err("The form itself stays: hide or delete a layer over it");
        }
        self.ground = OnceLock::new();
        self.layers.remove(k);
        self.active = self.active.min(self.layers.len() - 1);
        self.show_again(mesh)
    }
    /// Makes one of a layer and the one under it, as they show.
    pub fn join_down(&mut self, mesh: &Mesh, k: usize) -> Result<Mesh, Refusal> {
        self.take(mesh)?;
        if k == 0 || k >= self.layers.len() {
            return Err("There is no layer under the form itself");
        }
        if self.layers[k - 1].weight() < FAINTEST {
            return Err("The layer under it does not show: show it first");
        }
        self.ground = OnceLock::new();
        let (own, under) = (self.layers.remove(k), &mut self.layers[k - 1]);
        for level in 0..=self.top {
            let Some(by) = own.at(level) else { continue };
            let weight = own.weight() / under.weight();
            let to = match under.at(level) {
                Some(under) => under.iter().zip(by.iter()).map(|(a, b)| *a + *b * weight).collect(),
                None => by.iter().map(|v| *v * weight).collect(),
            };
            under.set(level, to);
        }
        if self.active >= k {
            self.active -= 1;
        }
        self.show_again(mesh)
    }
    fn show_again(&self, mesh: &Mesh) -> Result<Mesh, Refusal> {
        let mut new = self.build(self.level);
        carry(mesh, self.level, &mut new, self.level, MARKS);
        Ok(new)
    }
}

/// How much of a distance is only rounding.
fn close(v: &Vec3) -> f32 {
    1e-6 + v.length() * 1e-5
}
/// Which way each point looks and where its first neighbour is, so that what stands on it turns with it.
fn frames(mesh: &Mesh) -> Vec<Mat3> {
    let normals = mesh.point_normals();
    let frame = |p: u32| {
        let normal = normals[p as usize];
        let way = mesh.neighbours(p).min().map_or(Vec3::X, |q| mesh.point(q) - mesh.point(p));
        let side = (way - normal * way.dot(normal)).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector());
        Mat3::from_cols(side, normal.cross(side), normal)
    };
    (0..mesh.points().len() as u32).into_par_iter().map(frame).collect()
}
fn framed(mesh: Mesh) -> Ground {
    let frames = frames(&mesh);
    (mesh, frames)
}
/// How far the points of `over` stand from those of a ground, seen from there.
fn differences((under, frames): &Ground, over: &Mesh) -> Vec<Vec3> {
    let points = under.points().par_iter().zip(over.points().par_iter());
    frames.par_iter().zip(points).map(|(f, (a, b))| f.transpose() * (*b - *a)).collect()
}
/// Brings the mask, the face sets and the hidden faces of `from`, which shows one level, over to `to`, which shows another.
/// The points of a level are the first ones of every finer level, and the faces that one is cut into stand together.
fn carry(from: &Mesh, was: usize, to: &mut Mesh, is: usize, what: &[Role]) {
    // What the simple mesh had of them may be older.
    for role in what {
        to.remove_layer(*role, "");
    }
    let has = |role| what.contains(&role);
    let (mask, sets, hidden) = (has(Role::Mask), has(Role::FaceSet), has(Role::Hidden));
    let is_there = mask && from.layer(MASK, "").is_some() || sets && from.layer(FACE_SET, "").is_some();
    if !is_there && !(hidden && from.layer(HIDDEN, "").is_some()) {
        return;
    }
    let finer = (was..is).fold(Cow::Borrowed(from), |m, _| Cow::Owned(subdivision(&m)));
    if let Some(mask) = finer.layer(MASK, "").filter(|_| mask) {
        let count = to.points().len();
        to.layer_mut(MASK, "").copy_from_slice(&mask[..count]);
    }
    let deep = was.saturating_sub(is);
    // The first cut makes a face of every corner, the later ones four of every face.
    let first = |f: u32| if is == 0 && deep > 0 { to.corners(f).start << (2 * (deep - 1)) } else { (f as usize) << (2 * deep) };
    let of: Vec<usize> = (0..to.face_count() as u32).map(first).collect();
    if let Some(sets) = finer.layer(FACE_SET, "").filter(|_| sets) {
        to.layer_mut(FACE_SET, "").iter_mut().zip(&of).for_each(|(to, f)| *to = sets[*f]);
    }
    if let Some(hidden) = finer.layer(HIDDEN, "").filter(|_| hidden) {
        to.layer_mut(HIDDEN, "").iter_mut().zip(&of).for_each(|(to, f)| *to = hidden[*f]);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/levels/tests.rs"]
mod tests;
