//! The tools of Object mode, and adding things.
use super::{Refusal, Setting, transform::heads};
use crate::{
    gfx::gfx3d::mesh::{
        Mesh,
        choice::{Choice, count},
        layers::SMOOTH,
        shapes::Shape,
    },
    modules::model::doc::{
        Id, Kind, Object, Place,
        detail::DETAILED,
        steps::Stage,
        work::{Mode, State},
    },
};
use glam::{Mat4, Vec3};
use std::collections::BTreeSet;

const NOTHING_SELECTED: Refusal = "Select an object first";
/// Finer rings and sides are never seen in a game.
const MOST_SIDES: u32 = 512;

/// Where an object's origin goes. The mesh stays where it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OriginTo {
    /// The middle of its box.
    Middle,
    /// The middle of the underside of its box: what stands on the ground stands on its origin.
    Bottom,
    Cursor(Vec3),
    World,
}
/// Which side of their boxes objects are lined up by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Low,
    Middle,
    High,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ObjectTool {
    /// In Edit mode the shape becomes part of the mesh.
    Add {
        shape: Shape,
        at: Vec3,
    },
    AddEmpty {
        at: Vec3,
    },
    AddFolder,
    Duplicate {
        linked: bool,
        by: Vec3,
    },
    Unlink,
    Delete,
    /// The others become part of the active one.
    Join,
    Origin(OriginTo),
    /// Down onto the ground.
    Drop,
    /// With the active one, which stays.
    Align {
        axis: usize,
        side: Side,
    },
    /// Under the active one.
    Parent,
    Unparent,
    /// The mesh takes over how the object is moved, turned and scaled.
    Apply {
        at: bool,
        turn: bool,
        scale: bool,
    },
    /// Back to no move, turn or scale of its own.
    Clear {
        at: bool,
        turn: bool,
        scale: bool,
    },
    Shade {
        smooth: bool,
    },
}

impl ObjectTool {
    pub fn label(&self) -> &'static str {
        match self {
            ObjectTool::Add { shape, .. } => shape.label(),
            ObjectTool::AddEmpty { .. } => "Empty",
            ObjectTool::AddFolder => "New folder",
            ObjectTool::Duplicate { linked: false, .. } => "Duplicate",
            ObjectTool::Duplicate { .. } => "Link copy",
            ObjectTool::Unlink => "Make its own mesh",
            ObjectTool::Delete => "Delete",
            ObjectTool::Join => "Join",
            ObjectTool::Origin(_) => "Origin",
            ObjectTool::Drop => "Drop",
            ObjectTool::Align { .. } => "Align",
            ObjectTool::Parent => "Parent",
            ObjectTool::Unparent => "Unparent",
            ObjectTool::Apply { .. } => "Apply",
            ObjectTool::Clear { .. } => "Clear",
            ObjectTool::Shade { smooth: true } => "Shade smooth",
            ObjectTool::Shade { .. } => "Shade flat",
        }
    }
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        match self {
            ObjectTool::Add { shape, at } => {
                let mut all = shape_settings(shape);
                all.push(Setting::Move("Position", at));
                all
            }
            ObjectTool::AddEmpty { at } => vec![Setting::Move("Position", at)],
            ObjectTool::Duplicate { linked, by } => vec![Setting::Move("Move", by), Setting::Switch("Linked", linked)],
            ObjectTool::Apply { at, turn, scale } | ObjectTool::Clear { at, turn, scale } => {
                vec![Setting::Switch("Position", at), Setting::Switch("Rotation", turn), Setting::Switch("Scale", scale)]
            }
            _ => vec![],
        }
    }

    pub fn run(&self, state: &mut State) -> Result<(), Refusal> {
        match *self {
            ObjectTool::Add { shape, at } if state.selection.mode() == Mode::Edit => return add_to_mesh(state, shape, at),
            ObjectTool::Add { shape, at } => {
                let parent = folder_here(state);
                let id = state.doc.add_mesh(shape.label(), shape.mesh(), vec![], parent, Place::default());
                state.doc.set_world(id, Mat4::from_translation(at));
                state.selection.set([id]);
                return Ok(());
            }
            ObjectTool::AddEmpty { at } => {
                let parent = folder_here(state);
                let id = state.doc.add("Empty", Kind::Empty, parent, Place::default());
                state.doc.set_world(id, Mat4::from_translation(at));
                state.selection.set([id]);
                return Ok(());
            }
            ObjectTool::AddFolder => {
                let inside: Vec<Id> = state.selection.objects().iter().copied().collect();
                let parent = folder_here(state);
                let id = state.doc.add("Folder", Kind::Folder, parent, Place::default());
                // A folder made while things are selected is for them.
                state.doc.put_under(&inside, Some(id), None);
                return Ok(());
            }
            _ => {}
        }
        let ids: Vec<Id> = state.selection.objects().iter().copied().collect();
        if ids.is_empty() {
            return Err(NOTHING_SELECTED);
        }
        match *self {
            ObjectTool::Duplicate { linked, by } => {
                let active = state.selection.active();
                let made = state.doc.duplicate(&ids, linked);
                state.selection.set(made.iter().map(|m| m.1));
                if let Some((_, copy)) = made.iter().find(|m| Some(m.0) == active) {
                    state.selection.click(*copy, false);
                    state.selection.set(made.iter().map(|m| m.1));
                }
                for id in heads(&state.doc, state.selection.objects()) {
                    let world = state.doc.world(id);
                    state.doc.set_world(id, Mat4::from_translation(by) * world);
                }
            }
            ObjectTool::Unlink => ids.iter().for_each(|id| state.doc.unlink(*id)),
            ObjectTool::Delete => state.doc.remove(&ids),
            ObjectTool::Join => return join(state, &ids),
            ObjectTool::Origin(to) => return origin(state, &ids, to),
            ObjectTool::Drop => {
                for id in heads(&state.doc, state.selection.objects()) {
                    if let Some((low, _)) = bounds(state, id) {
                        shift(state, id, Vec3::NEG_Y * low.y);
                    }
                }
            }
            ObjectTool::Align { axis, side } => return align(state, axis, side),
            ObjectTool::Parent => {
                let active = state.selection.active().ok_or(NOTHING_SELECTED)?;
                let others: Vec<Id> = ids.into_iter().filter(|id| *id != active).collect();
                if others.is_empty() {
                    return Err("Select the children first and the parent last");
                }
                if !state.doc.put_under(&others, Some(active), None) {
                    return Err("The parent is under one of them");
                }
            }
            ObjectTool::Unparent => {
                for id in ids {
                    // A folder is no parent: what was in one stays in it.
                    if state.doc.above(id).next().is_some_and(|o| o.kind != Kind::Folder) {
                        let folder = state.doc.above(id).find(|o| o.kind == Kind::Folder).map(|o| o.id);
                        state.doc.put_under(&[id], folder, None);
                    }
                }
            }
            ObjectTool::Apply { at, turn, scale } => return apply(state, &ids, [at, turn, scale]),
            ObjectTool::Clear { at, turn, scale } => {
                for id in ids {
                    let Some(place) = state.doc.object_mut(id).map(|o| &mut o.place) else { continue };
                    let new = Place::default();
                    place.at = if at { new.at } else { place.at };
                    place.turn = if turn { new.turn } else { place.turn };
                    place.scale = if scale { new.scale } else { place.scale };
                }
            }
            ObjectTool::Shade { smooth } => {
                let meshes: BTreeSet<Id> = ids.iter().filter_map(|id| state.doc.mesh_of(*id)).collect();
                if meshes.is_empty() {
                    return Err(super::mesh::NO_MESH);
                }
                for body in meshes {
                    if let Some(body) = state.doc.body_mut(body) {
                        body.mesh.layer_mut(SMOOTH, "").fill(smooth);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn shape_settings(shape: &mut Shape) -> Vec<Setting<'_>> {
    const SIZE: std::ops::RangeInclusive<f32> = 0.0..=f32::MAX;
    const SIDES: std::ops::RangeInclusive<u32> = 3..=MOST_SIDES;
    match shape {
        Shape::Plane { size } | Shape::Cube { size } => vec![Setting::Length("Size", size, SIZE)],
        Shape::Circle { radius, sides, filled } => {
            vec![Setting::Length("Radius", radius, SIZE), Setting::Count("Vertices", sides, SIDES), Setting::Switch("Filled", filled)]
        }
        Shape::Cylinder { radius, height, sides, filled } => vec![
            Setting::Length("Radius", radius, SIZE),
            Setting::Length("Height", height, SIZE),
            Setting::Count("Vertices", sides, SIDES),
            Setting::Switch("Closed ends", filled),
        ],
        Shape::Cone { radius, top, height, sides, filled } => vec![
            Setting::Length("Radius", radius, SIZE),
            Setting::Length("Top radius", top, SIZE),
            Setting::Length("Height", height, SIZE),
            Setting::Count("Vertices", sides, SIDES),
            Setting::Switch("Closed ends", filled),
        ],
        Shape::Ball { radius, sides, rings } => vec![
            Setting::Length("Radius", radius, SIZE),
            Setting::Count("Segments", sides, SIDES),
            Setting::Count("Rings", rings, 2..=MOST_SIDES),
        ],
        Shape::Icosphere { radius, divisions } => {
            vec![Setting::Length("Radius", radius, SIZE), Setting::Count("Subdivisions", divisions, 1..=7)]
        }
        Shape::Torus { radius, tube, sides, tube_sides } => vec![
            Setting::Length("Radius", radius, SIZE),
            Setting::Length("Thickness", tube, SIZE),
            Setting::Count("Segments", sides, SIDES),
            Setting::Count("Sides", tube_sides, SIDES),
        ],
        Shape::Grid { size, across, deep } => vec![
            Setting::Length("Size", size, SIZE),
            Setting::Count("Along X", across, 1..=MOST_SIDES),
            Setting::Count("Along Z", deep, 1..=MOST_SIDES),
        ],
        Shape::Edge { length } => vec![Setting::Length("Length", length, SIZE)],
        Shape::Point => vec![],
    }
}

/// The folder that new things go in: the one the active object is in.
fn folder_here(state: &State) -> Option<Id> {
    let active = state.selection.active()?;
    let is_folder = |o: &&Object| o.kind == Kind::Folder;
    let own = state.doc.object(active).filter(is_folder);
    own.or_else(|| state.doc.above(active).find(is_folder)).map(|o| o.id)
}

fn add_to_mesh(state: &mut State, shape: Shape, at: Vec3) -> Result<(), Refusal> {
    let (object, id) = state.edited().ok_or(super::mesh::NO_MESH)?;
    let into = state.doc.world(object).inverse() * Mat4::from_translation(at);
    let body = state.doc.body_mut(id).ok_or(super::mesh::NO_MESH)?;
    let new = shape.mesh();
    let kind = state.selection.element();
    let before = count(kind, &body.mesh);
    body.mesh = Mesh::joined(&[(&body.mesh, Mat4::IDENTITY), (&new, into)], |_, slot| slot);
    let after = count(kind, &body.mesh);
    state.set_choice(id, Choice::new(kind, before..after));
    Ok(())
}

/// The box around an object as it is seen in the scene, or its own place when it has no mesh.
pub fn bounds(state: &State, id: Id) -> Option<(Vec3, Vec3)> {
    let world = state.doc.world(id);
    let at = world.w_axis.truncate();
    if state.doc.object(id)?.kind == Kind::Folder {
        return None;
    }
    let body = state.doc.finished(id, Stage::Screen).map(|done| done.body);
    let sheet = state.doc.picture_of(id).and_then(|p| state.doc.picture(p)).map(|p| &p.body);
    let points = body.as_ref().or(sheet).map_or(&[][..], |b| b.mesh.points());
    let places = points.iter().map(|p| world.transform_point3(*p)).map(|p| (p, p));
    Some(places.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or((at, at)))
}
fn shift(state: &mut State, id: Id, by: Vec3) {
    let world = state.doc.world(id);
    state.doc.set_world(id, Mat4::from_translation(by) * world);
}

fn join(state: &mut State, ids: &[Id]) -> Result<(), Refusal> {
    const TWO: Refusal = "Select at least two mesh objects";
    let active = state.selection.active().filter(|a| ids.contains(a) && state.doc.mesh_of(*a).is_some()).ok_or(TWO)?;
    let others: Vec<Id> = ids.iter().copied().filter(|id| *id != active && state.doc.mesh_of(*id).is_some()).collect();
    if others.is_empty() {
        return Err(TWO);
    }
    let back = state.doc.world(active).inverse();
    let is_detailed = |id: &Id| state.doc.mesh_of(*id).and_then(|m| state.doc.body(m)).is_some_and(|b| b.is_detailed());
    if is_detailed(&active) || others.iter().any(is_detailed) {
        return Err(DETAILED);
    }
    let body_of = |id: Id| state.doc.mesh_of(id).and_then(|m| state.doc.body(m));
    let parts: Vec<_> =
        std::iter::once(active).chain(others.iter().copied()).filter_map(|id| Some((body_of(id)?, back * state.doc.world(id)))).collect();
    let mut slots: Vec<Id> = parts[0].0.slots.clone();
    let new: Vec<Vec<i32>> = parts.iter().map(|(b, _)| b.slots_in(&mut slots)).collect();
    let slot_of = |part: usize, slot: i32| new[part][slot.max(0) as usize];
    let mesh = Mesh::joined(&parts.iter().map(|(b, place)| (&b.mesh, *place)).collect::<Vec<_>>(), slot_of);
    // Linked copies of the active one keep their old shape.
    state.doc.unlink(active);
    let id = state.doc.mesh_of(active).ok_or(TWO)?;
    let body = state.doc.body_mut(id).ok_or(TWO)?;
    (body.mesh, body.slots) = (mesh, slots);
    state.doc.remove(&others);
    state.selection.set([active]);
    Ok(())
}

/// Changes the place of an object and moves its mesh the other way, so that nothing is seen to move.
fn stand_at(state: &mut State, id: Id, world: Mat4) {
    let old = state.doc.world(id);
    let children: Vec<(Id, Mat4)> = state.doc.children(Some(id)).map(|o| (o.id, state.doc.world(o.id))).collect();
    state.doc.set_world(id, world);
    // What it is really like now: a place can't hold a skew.
    let back = state.doc.world(id).inverse() * old;
    if let Some(body) = state.doc.mesh_of(id).and_then(|m| state.doc.body_mut(m)).filter(|_| back.is_finite()) {
        body.place(back);
    }
    for (child, world) in children {
        state.doc.set_world(child, world);
    }
}
/// Refuses what would move the other objects that show the same mesh.
fn alone(state: &State, ids: &[Id]) -> Result<Vec<Id>, Refusal> {
    let ids: Vec<Id> = ids.iter().copied().filter(|id| state.doc.object(*id).is_some_and(|o| o.kind != Kind::Folder)).collect();
    if ids.is_empty() {
        return Err(NOTHING_SELECTED);
    }
    let linked = |id: &Id| state.doc.mesh_of(*id).is_some_and(|m| state.doc.users(m).count() > 1);
    if ids.iter().any(linked) {
        return Err("Its mesh is shared with linked copies: give it its own mesh first");
    }
    Ok(ids)
}
fn origin(state: &mut State, ids: &[Id], to: OriginTo) -> Result<(), Refusal> {
    for id in alone(state, ids)? {
        let world = state.doc.world(id);
        let points = state.doc.mesh_of(id).and_then(|m| state.doc.body(m)).and_then(|b| b.mesh.bounds());
        let at = match (to, points) {
            (OriginTo::Cursor(at), _) => at,
            (OriginTo::World, _) => Vec3::ZERO,
            (_, None) => continue,
            (OriginTo::Middle, Some((low, high))) => world.transform_point3((low + high) / 2.0),
            (OriginTo::Bottom, Some((low, high))) => world.transform_point3(((low + high) / 2.0).with_y(low.y)),
        };
        let mut new = world;
        new.w_axis = at.extend(1.0);
        stand_at(state, id, new);
    }
    Ok(())
}
fn apply(state: &mut State, ids: &[Id], [at, turn, scale]: [bool; 3]) -> Result<(), Refusal> {
    for id in alone(state, ids)? {
        let Some(old) = state.doc.object(id).map(|o| o.place) else { continue };
        let plain = Place::default();
        let own = Place {
            at: if at { plain.at } else { old.at },
            turn: if turn { plain.turn } else { old.turn },
            scale: if scale { plain.scale } else { old.scale },
        };
        let parent = state.doc.world(id) * old.matrix().inverse();
        if !parent.is_finite() {
            return Err("It is squashed flat: that can't be applied");
        }
        stand_at(state, id, parent * own.matrix());
    }
    Ok(())
}
fn align(state: &mut State, axis: usize, side: Side) -> Result<(), Refusal> {
    let active = state.selection.active().ok_or(NOTHING_SELECTED)?;
    let place = |(low, high): (Vec3, Vec3)| match side {
        Side::Low => low[axis],
        Side::Middle => (low[axis] + high[axis]) / 2.0,
        Side::High => high[axis],
    };
    let to = place(bounds(state, active).ok_or(NOTHING_SELECTED)?);
    let others: Vec<Id> = heads(&state.doc, state.selection.objects()).into_iter().filter(|id| *id != active).collect();
    if others.is_empty() {
        return Err("Select what to align first, and what to align it with last");
    }
    for id in others {
        let Some(here) = bounds(state, id) else { continue };
        let mut by = Vec3::ZERO;
        by[axis] = to - place(here);
        shift(state, id, by);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/act/objects/tests.rs"]
mod tests;
