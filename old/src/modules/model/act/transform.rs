//! Moving, turning and scaling what is selected, and the point and the axes that it goes by.
use super::{Refusal, Setting};
use crate::{
    gfx::gfx3d::{
        camera::Cam,
        grab::{Axes, Change, WORLD},
        mesh::{
            Mesh,
            choice::{Choice, Element},
        },
        transform::{Orient, PropShape, basis_from_up, reach_along, reach_through},
    },
    modules::model::doc::{
        Doc, Id, Kind,
        work::{Mode, State},
    },
};
use glam::{Mat3, Mat4, Vec3};
use std::collections::{BTreeSet, HashSet};

/// What things turn and grow about, as chosen in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Pivot {
    #[default]
    Middle,
    Active,
    Cursor,
    /// Every object about its own origin, and every piece of a mesh about its own middle.
    Each,
    Bounds,
}
impl Pivot {
    pub const ALL: [(Pivot, &'static str); 5] = [
        (Pivot::Middle, "Median"),
        (Pivot::Active, "Active"),
        (Pivot::Cursor, "3D cursor"),
        (Pivot::Each, "Individual origins"),
        (Pivot::Bounds, "Bounding box"),
    ];
}

/// Soft falloff: points near the chosen ones go along, less the further away they are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Falloff {
    pub shape: PropShape,
    /// In metres.
    pub radius: f32,
    /// Measured along the edges, so that a finger does not take the one next to it along.
    pub connected: bool,
}
impl Default for Falloff {
    fn default() -> Self {
        Falloff { shape: PropShape::Smooth, radius: 1.0, connected: false }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Transform {
    pub change: Change,
    /// The place it goes about, or None for each thing about its own.
    pub about: Option<Vec3>,
    pub falloff: Option<Falloff>,
}

impl Transform {
    pub fn new(change: Change) -> Transform {
        Transform { change, about: Some(Vec3::ZERO), falloff: None }
    }
    pub fn label(&self) -> &'static str {
        match self.change {
            Change::Move(_) => "Move",
            Change::Turn { .. } => "Rotate",
            Change::Scale { .. } => "Scale",
        }
    }
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let mut all = vec![match &mut self.change {
            Change::Move(by) => Setting::Move("Move", by),
            Change::Turn { angle, .. } => Setting::Angle("Angle", angle),
            Change::Scale { by, .. } => Setting::Scale("Scale", by),
        }];
        if let Some(falloff) = &mut self.falloff {
            all.push(Setting::Length("Falloff size", &mut falloff.radius, 0.001..=f32::MAX));
            all.push(Setting::Switch("Connected only", &mut falloff.connected));
        }
        all
    }
    pub fn run(&self, state: &mut State) -> Result<(), Refusal> {
        match state.selection.mode() {
            Mode::Object => self.objects(state),
            Mode::Edit => self.points(state),
        }
    }
    fn objects(&self, state: &mut State) -> Result<(), Refusal> {
        let moved = heads(&state.doc, state.selection.objects());
        if moved.is_empty() {
            return Err("Select an object first");
        }
        for id in moved {
            let world = state.doc.world(id);
            let about = self.about.unwrap_or(world.w_axis.truncate());
            state.doc.set_world(id, self.change.matrix(about) * world);
        }
        Ok(())
    }
    fn points(&self, state: &mut State) -> Result<(), Refusal> {
        let (object, mesh) = state.edited().ok_or(super::mesh::NO_MESH)?;
        let world = state.doc.world(object);
        let chosen = state.choice(mesh).cloned().unwrap_or_default();
        let body = state.doc.body_mut(mesh).ok_or(super::mesh::NO_MESH)?;
        if chosen.is_empty() {
            return Err(super::mesh::NOTHING_CHOSEN);
        }
        move_points(&mut body.mesh, &chosen, world, self);
        Ok(())
    }
}

/// Those of the objects that go by themselves: not with an object above them that goes too. A folder has no place, so
/// what is in it goes instead.
pub fn heads(doc: &Doc, ids: &BTreeSet<Id>) -> Vec<Id> {
    let mut all = ids.clone();
    let mut folders: Vec<Id> = ids.iter().copied().collect();
    while let Some(id) = folders.pop().filter(|id| doc.object(*id).is_some()) {
        if doc.object(id).is_some_and(|o| o.kind == Kind::Folder) {
            let inside: Vec<Id> = doc.children(Some(id)).map(|o| o.id).collect();
            all.extend(&inside);
            folders.extend(inside);
        }
    }
    let goes = |id: Id| all.contains(&id) && doc.object(id).is_some_and(|o| o.kind != Kind::Folder);
    doc.objects().iter().map(|o| o.id).filter(|id| goes(*id) && !doc.above(*id).any(|o| goes(o.id))).collect()
}

fn move_points(mesh: &mut Mesh, chosen: &Choice, world: Mat4, how: &Transform) {
    let points = chosen.points(mesh);
    let at: Vec<Vec3> = mesh.points().iter().map(|p| world.transform_point3(*p)).collect();
    let back = world.inverse();
    let pieces: Vec<Vec<u32>> = match how.about {
        Some(_) => vec![points.iter().copied().collect()],
        None => islands(mesh, chosen, &points),
    };
    let mut to: Vec<(u32, Vec3)> = vec![];
    let mut middles: Vec<Vec3> = vec![];
    for piece in &pieces {
        let about = how.about.unwrap_or_else(|| middle(piece.iter().map(|p| at[*p as usize])).unwrap_or_default());
        let change = how.change.matrix(about);
        to.extend(piece.iter().map(|p| (*p, change.transform_point3(at[*p as usize]))));
        middles.push(about);
    }
    if let Some(falloff) = how.falloff {
        let set: HashSet<u32> = points.iter().copied().collect();
        let place = |p: u32| at[p as usize];
        let near = match falloff.connected {
            true => reach_along(at.len(), place, |p| mesh.neighbours(p).collect::<Vec<_>>().into_iter(), &set, falloff.radius),
            false => reach_through(at.len(), place, &set, falloff.radius),
        };
        for (p, distance) in near.into_iter().filter(|(p, _)| !mesh.is_hidden(Element::Point, *p)) {
            let nearest = middles.iter().min_by(|a, b| a.distance(place(p)).total_cmp(&b.distance(place(p))));
            let share = falloff.shape.weight(distance, falloff.radius, p);
            to.push((p, how.change.part(share).matrix(nearest.copied().unwrap_or_default()).transform_point3(place(p))));
        }
    }
    let points = mesh.points_mut();
    for (p, place) in to {
        let place = back.transform_point3(place);
        // An object that is squashed flat has no way back.
        if place.is_finite() {
            points[p as usize] = place;
        }
    }
}
/// The chosen points, those together that hang together by what is chosen.
fn islands(mesh: &Mesh, chosen: &Choice, points: &BTreeSet<u32>) -> Vec<Vec<u32>> {
    let edges = chosen.edges(mesh);
    let mut left = points.clone();
    let mut all = vec![];
    while let Some(first) = left.pop_first() {
        let mut island = vec![first];
        let mut next = 0;
        while let Some(&p) = island.get(next) {
            let along = mesh.topology().point_edges.row(p).iter().filter(|e| edges.contains(e));
            island.extend(along.map(|e| mesh.other_end(*e, p)).filter(|q| left.remove(q)));
            next += 1;
        }
        all.push(island);
    }
    all
}
fn middle(places: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, count) = places.fold((Vec3::ZERO, 0u32), |(sum, count), p| (sum + p, count + 1));
    (count > 0).then(|| sum / count as f32)
}

/// The places in the scene that a pivot is worked out from: the origins of what is selected, or the chosen points.
fn places(state: &State) -> Vec<Vec3> {
    if state.selection.mode() == Mode::Object {
        return heads(&state.doc, state.selection.objects()).into_iter().map(|id| state.doc.world(id).w_axis.truncate()).collect();
    }
    let Some((object, mesh, choice)) = edited(state) else { return vec![] };
    let world = state.doc.world(object);
    choice.points(mesh).into_iter().map(|p| world.transform_point3(mesh.point(p))).collect()
}
fn edited(state: &State) -> Option<(Id, &Mesh, &Choice)> {
    let (object, mesh) = state.edited()?;
    Some((object, &state.doc.body(mesh)?.mesh, state.choice(mesh)?))
}

/// The middle of what is selected, as the pivot has it. None when nothing is.
pub fn centre(state: &State, pivot: Pivot, cursor: Vec3) -> Option<Vec3> {
    let places = places(state);
    let all = middle(places.iter().copied())?;
    Some(match pivot {
        Pivot::Middle | Pivot::Each => all,
        Pivot::Cursor => cursor,
        Pivot::Bounds => {
            let low = places.iter().copied().reduce(Vec3::min).unwrap_or(all);
            (low + places.iter().copied().reduce(Vec3::max).unwrap_or(all)) / 2.0
        }
        Pivot::Active => active_place(state).unwrap_or(all),
    })
}
/// Where the object, point, edge or face stands that was selected last.
fn active_place(state: &State) -> Option<Vec3> {
    if state.selection.mode() == Mode::Object {
        let active = state.selection.active().filter(|id| state.doc.object(*id).is_some_and(|o| o.kind != Kind::Folder))?;
        return Some(state.doc.world(active).w_axis.truncate());
    }
    let (object, mesh, choice) = edited(state)?;
    let one = Choice::new(choice.kind(), [choice.active()?]);
    Some(state.doc.world(object).transform_point3(middle(one.points(mesh).into_iter().map(|p| mesh.point(p)))?))
}

/// The axes that things are moved along.
pub fn axes(state: &State, orient: Orient, cam: &Cam) -> Axes {
    let own = || {
        let world = state.selection.active().map(|id| state.doc.world(id)).unwrap_or_default();
        upright([world.x_axis, world.y_axis, world.z_axis].map(|a| a.truncate()))
    };
    match orient {
        Orient::Global | Orient::Cursor => WORLD,
        Orient::Local => own(),
        Orient::View => [cam.right(), cam.up(), -cam.forward()],
        Orient::Normal if state.selection.mode() == Mode::Edit => out(state).unwrap_or_else(own),
        Orient::Normal => own(),
    }
}
/// Axes at right angles as near to these as they go; a mirrored or squashed object still has a left and a right.
fn upright([x, y, _]: [Vec3; 3]) -> Axes {
    let Some(x) = x.try_normalize() else { return WORLD };
    let Some(y) = (y - x * y.dot(x)).try_normalize() else { return WORLD };
    [x, y, x.cross(y)]
}
/// Axes with Y straight out of the chosen faces, or of the surface at the chosen points. None when it has no side.
pub fn out(state: &State) -> Option<Axes> {
    let (object, mesh, choice) = edited(state)?;
    let faces = choice.faces(mesh);
    let to_world = Mat3::from_mat4(state.doc.world(object));
    let normal: Vec3 = if faces.is_empty() {
        let points = choice.points(mesh);
        let around: BTreeSet<u32> = points.iter().flat_map(|p| mesh.point_faces(*p)).collect();
        around.into_iter().map(|f| mesh.face_normal(f)).sum()
    } else {
        faces.iter().map(|f| mesh.face_normal(*f)).sum()
    };
    let normal = (to_world.inverse().transpose() * normal).try_normalize()?;
    // Along an edge where there is one, so that a face moves the way its sides run.
    let edge = choice.edges(mesh).first().map(|e| mesh.edges()[*e as usize]);
    let hint = edge.map_or(Vec3::X, |(a, b)| to_world * (mesh.point(b) - mesh.point(a)));
    Some(basis_from_up(normal, hint))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/act/transform/tests.rs"]
mod tests;
