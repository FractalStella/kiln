//! The tools of Edit mode. Each works on the chosen points, edges or faces of the mesh that is edited.
use super::{Refusal, Setting};
use crate::{
    gfx::gfx3d::mesh::{
        Mesh,
        choice::{Choice, Element},
        draft::Made,
        edit::{
            Delete, MOST_CUTS,
            bevel::{Bevel, MOST_SEGMENTS, What},
            lift::Together,
            weld::MergeAt,
        },
        layers::{BEVEL, CREASE, Kind, MATERIAL, SEAM, SHARP, SMOOTH},
    },
    modules::model::doc::work::State,
};
use glam::{Mat4, Vec3};
use std::collections::BTreeSet;

pub const NO_MESH: Refusal = "Select a mesh object first";
pub const NOTHING_CHOSEN: Refusal = "Nothing is selected";
pub const NO_FACES: Refusal = "Select faces first";
const NO_EDGES: Refusal = "Select edges first";

/// Where Merge puts the points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MergeTo {
    Middle,
    /// Each piece that hangs together in its own middle.
    Pieces,
    /// The one selected last.
    Active,
    /// A place in the scene.
    Cursor(Vec3),
}
/// What an edge can be marked as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Seam,
    Sharp,
}
/// How strongly an edge is held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Crease,
    BevelWeight,
}

#[derive(Clone, PartialEq, Debug)]
pub enum MeshTool {
    /// Faces, or edges or points when no whole face is chosen, moved by `by` in the scene.
    Extrude {
        by: Vec3,
        each: bool,
    },
    Inset {
        width: f32,
        depth: f32,
        each: bool,
    },
    Bevel {
        what: What,
        how: Bevel,
    },
    LoopCut {
        edge: u32,
        cuts: u32,
        slide: f32,
    },
    /// Edges between the ones beside them, from -1 to 1.
    Slide {
        share: f32,
    },
    Subdivide {
        cuts: u32,
    },
    Connect,
    Bridge {
        cuts: u32,
    },
    Fill,
    Merge(MergeTo),
    MergeNear {
        distance: f32,
    },
    Split,
    Dissolve,
    Delete(Delete),
    Triangulate,
    Quads {
        flat: f32,
    },
    Poke,
    Flip,
    FaceOut,
    Duplicate {
        by: Vec3,
    },
    Smooth {
        share: f32,
        times: u32,
    },
    Shade {
        smooth: bool,
    },
    Mark {
        what: Mark,
        on: bool,
    },
    Hold {
        what: Hold,
        value: f32,
    },
    /// By its place in the list of the mesh.
    Material {
        slot: i32,
    },
    Hide {
        others: bool,
    },
    Reveal,
    /// The chosen part becomes an object of its own.
    Separate,
}

impl MeshTool {
    pub fn label(&self) -> &'static str {
        match self {
            MeshTool::Extrude { .. } => "Extrude",
            MeshTool::Inset { .. } => "Inset",
            MeshTool::Bevel { what: What::Edges, .. } => "Bevel",
            MeshTool::Bevel { .. } => "Bevel vertices",
            MeshTool::LoopCut { .. } => "Loop cut",
            MeshTool::Slide { .. } => "Slide",
            MeshTool::Subdivide { .. } => "Subdivide",
            MeshTool::Connect => "Connect",
            MeshTool::Bridge { .. } => "Bridge",
            MeshTool::Fill => "Fill",
            MeshTool::Merge(_) => "Merge",
            MeshTool::MergeNear { .. } => "Merge by distance",
            MeshTool::Split => "Split",
            MeshTool::Dissolve => "Dissolve",
            MeshTool::Delete(_) => "Delete",
            MeshTool::Triangulate => "Triangulate",
            MeshTool::Quads { .. } => "Triangles to quads",
            MeshTool::Poke => "Poke",
            MeshTool::Flip => "Flip",
            MeshTool::FaceOut => "Face outside",
            MeshTool::Duplicate { .. } => "Duplicate",
            MeshTool::Smooth { .. } => "Smooth",
            MeshTool::Shade { smooth: true } => "Shade smooth",
            MeshTool::Shade { .. } => "Shade flat",
            MeshTool::Material { .. } => "Assign a material",
            MeshTool::Mark { what: Mark::Seam, on: true } => "Mark seam",
            MeshTool::Mark { what: Mark::Seam, .. } => "Clear seam",
            MeshTool::Mark { on: true, .. } => "Mark sharp",
            MeshTool::Mark { .. } => "Clear sharp",
            MeshTool::Hold { what: Hold::Crease, .. } => "Crease",
            MeshTool::Hold { .. } => "Bevel weight",
            MeshTool::Hide { others: false } => "Hide",
            MeshTool::Hide { .. } => "Hide others",
            MeshTool::Reveal => "Show hidden",
            MeshTool::Separate => "Separate",
        }
    }
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        const LONG: f32 = f32::MAX;
        match self {
            MeshTool::Extrude { by, each } => vec![Setting::Move("Move", by), Setting::Switch("One by one", each)],
            MeshTool::Inset { width, depth, each } => vec![
                Setting::Length("Width", width, 0.0..=LONG),
                Setting::Length("Depth", depth, -LONG..=LONG),
                Setting::Switch("One by one", each),
            ],
            MeshTool::Bevel { how, .. } => vec![
                Setting::Length("Width", &mut how.width, 0.0..=LONG),
                Setting::Count("Segments", &mut how.segments, 1..=MOST_SEGMENTS),
                Setting::Number("Profile", &mut how.shape, 0.0..=1.0),
                Setting::Switch("Clamp overlap", &mut how.clamp),
            ],
            MeshTool::LoopCut { cuts, slide, .. } => {
                vec![Setting::Count("Cuts", cuts, 1..=MOST_CUTS), Setting::Number("Slide", slide, -1.0..=1.0)]
            }
            MeshTool::Slide { share } => vec![Setting::Number("Slide", share, -1.0..=1.0)],
            MeshTool::Subdivide { cuts } => vec![Setting::Count("Cuts", cuts, 1..=MOST_CUTS)],
            MeshTool::Bridge { cuts } => vec![Setting::Count("Cuts", cuts, 0..=MOST_CUTS)],
            MeshTool::MergeNear { distance } => vec![Setting::Length("Distance", distance, 0.0..=LONG)],
            MeshTool::Quads { flat } => vec![Setting::Angle("Most bend", flat)],
            MeshTool::Duplicate { by } => vec![Setting::Move("Move", by)],
            MeshTool::Smooth { share, times } => {
                vec![Setting::Number("Strength", share, 0.0..=1.0), Setting::Count("Times", times, 1..=MOST_CUTS)]
            }
            MeshTool::Hold { value, .. } => vec![Setting::Number("Value", value, 0.0..=1.0)],
            _ => vec![],
        }
    }

    pub fn run(&self, state: &mut State) -> Result<(), Refusal> {
        if *self == MeshTool::Separate {
            return separate(state);
        }
        let (object, id) = state.edited().ok_or(NO_MESH)?;
        let world = state.doc.world(object);
        let chosen = state.choice(id).cloned().unwrap_or_default();
        let mesh = &mut state.doc.body_mut(id).ok_or(NO_MESH)?.mesh;
        let needs_choice = !matches!(self, MeshTool::LoopCut { .. } | MeshTool::Reveal);
        if needs_choice && chosen.is_empty() {
            return Err(NOTHING_CHOSEN);
        }
        let choice = match self.remade(mesh, &chosen, world)? {
            Some(made) => {
                *mesh = made.done.mesh;
                made.choice
            }
            None => self.changed(mesh, chosen)?,
        };
        state.set_choice(id, choice);
        Ok(())
    }

    /// The new mesh, from a tool that makes or takes away pieces. None for the tools of `changed`.
    fn remade(&self, m: &Mesh, chosen: &Choice, world: Mat4) -> Result<Option<Made>, Refusal> {
        let (points, edges, faces) = (|| chosen.points(m), || chosen.edges(m), || chosen.faces(m));
        let some = |set: BTreeSet<u32>, else_: Refusal| if set.is_empty() { Err(else_) } else { Ok(set) };
        let same = |done| Made { choice: chosen.follow(m, &done), done };
        let together = |each: bool| if each { Together::Each } else { Together::Region };
        let made = match *self {
            MeshTool::Extrude { by, each } => {
                let by = world.inverse().transform_vector3(by);
                let faces = faces();
                if each && !faces.is_empty() {
                    let up: Vec3 = faces.iter().map(|f| m.face_normal(*f)).sum();
                    let depth = if by.dot(up) < 0.0 { -by.length() } else { by.length() };
                    m.inset_faces(&faces, Together::Each, 0.0, depth)
                } else {
                    let made = match edges() {
                        _ if !faces.is_empty() => m.extrude_faces(&faces, Together::Region),
                        edges if !edges.is_empty() => m.extrude_edges(&edges),
                        _ => m.extrude_points(&points()),
                    };
                    moved(made, by)
                }
            }
            MeshTool::Inset { width, depth, each } => m.inset_faces(&some(faces(), NO_FACES)?, together(each), width, depth),
            MeshTool::Bevel { what, how } => {
                let set = if what == What::Edges { some(edges(), NO_EDGES)? } else { points() };
                m.bevel(what, &set, how, |_| 1.0).ok_or("Nothing here can be bevelled")?
            }
            MeshTool::LoopCut { edge, .. } if edge as usize >= m.edges().len() => return Err(NO_EDGES),
            MeshTool::LoopCut { edge, cuts, slide } => m.loop_cut(edge, cuts, slide),
            MeshTool::Subdivide { cuts } => m.subdivide(&some(edges(), NO_EDGES)?, cuts),
            MeshTool::Connect => m.connect(&points()).ok_or("Select two vertices of one face")?,
            MeshTool::Bridge { cuts } => {
                m.bridge(&edges(), &faces(), cuts).ok_or("Select two separate edge loops, or two faces that do not touch")?
            }
            MeshTool::Fill => m.fill(&points(), &edges()).ok_or("Select at least two vertices that are not joined yet")?,
            MeshTool::Merge(to) => {
                let points = points();
                let at = match to {
                    MergeTo::Middle => MergeAt::Middle,
                    MergeTo::Pieces => MergeAt::Pieces,
                    MergeTo::Active => MergeAt::Point(last_point(m, chosen).ok_or("Click the vertex to merge at last")?),
                    MergeTo::Cursor(at) => MergeAt::Place(world.inverse().transform_point3(at)),
                };
                m.merge(&points, at).ok_or("Select at least two vertices")?
            }
            MeshTool::MergeNear { distance } => match m.merge_near(&points(), distance) {
                Some(made) => made,
                None => return Ok(None),
            },
            MeshTool::Split => m.split_faces(&some(faces(), NO_FACES)?),
            MeshTool::Dissolve => match chosen.kind() {
                Element::Point => m.dissolve_points(chosen.pieces()),
                Element::Edge => m.dissolve_edges(chosen.pieces()),
                Element::Face => m.dissolve_faces(chosen.pieces()),
            },
            MeshTool::Delete(what) => {
                let set = match what {
                    Delete::Points => points(),
                    Delete::Edges => some(edges(), NO_EDGES)?,
                    Delete::Faces | Delete::OnlyFaces => some(faces(), NO_FACES)?,
                };
                same(m.delete(what, &set.into_iter().collect::<Vec<_>>()))
            }
            MeshTool::Triangulate => m.triangulate(&some(faces(), NO_FACES)?),
            MeshTool::Quads { flat } => m.triangles_to_quads(&some(faces(), NO_FACES)?, flat),
            MeshTool::Poke => m.poke(&some(faces(), NO_FACES)?),
            MeshTool::Flip => same(m.flip(&some(faces(), NO_FACES)?)),
            MeshTool::FaceOut => same(m.face_out(&some(faces(), NO_FACES)?)),
            MeshTool::Duplicate { by } => moved(m.duplicate(chosen), world.inverse().transform_vector3(by)),
            _ => return Ok(None),
        };
        Ok(Some(made))
    }
    /// The tools that leave every piece where it is in the mesh.
    fn changed(&self, m: &mut Mesh, chosen: Choice) -> Result<Choice, Refusal> {
        let edges = |m: &Mesh| Some(chosen.edges(m)).filter(|e| !e.is_empty()).ok_or(NO_EDGES);
        match *self {
            MeshTool::Slide { share } => {
                let slides = m.slides(&edges(m)?);
                let points = m.points_mut();
                for slide in slides {
                    let to = if share < 0.0 { slide.left } else { slide.right };
                    let at = &mut points[slide.point as usize];
                    *at = at.lerp(to, share.abs().min(1.0));
                }
            }
            MeshTool::Smooth { share, times } => {
                let points = m.smooth(&chosen.points(m), share, times);
                m.points_mut().copy_from_slice(&points);
            }
            MeshTool::Shade { smooth } => set(m, SMOOTH, &chosen.faces(m), smooth),
            MeshTool::Material { slot } => {
                let faces = chosen.faces(m);
                if faces.is_empty() {
                    return Err(NO_FACES);
                }
                set(m, MATERIAL, &faces, slot);
            }
            MeshTool::Mark { what, on } => {
                let edges = edges(m)?;
                set(m, if what == Mark::Seam { SEAM } else { SHARP }, &edges, on);
            }
            MeshTool::Hold { what, value } => {
                let edges = edges(m)?;
                set(m, if what == Hold::Crease { CREASE } else { BEVEL }, &edges, value.clamp(0.0, 1.0));
            }
            MeshTool::Hide { others } => m.hide(&chosen, others),
            MeshTool::Reveal => return Ok(Choice::new(chosen.kind(), m.reveal(chosen.kind()))),
            _ => {}
        }
        Ok(chosen)
    }
}

fn moved(mut made: Made, by: Vec3) -> Made {
    let points = made.choice.points(&made.done.mesh);
    let all = made.done.mesh.points_mut();
    points.into_iter().for_each(|p| all[p as usize] += by);
    made
}
fn set<T: crate::gfx::gfx3d::mesh::layers::Value>(m: &mut Mesh, layer: Kind<T>, pieces: &BTreeSet<u32>, value: T) {
    let values = m.layer_mut(layer, "");
    pieces.iter().for_each(|p| values[*p as usize] = value);
}
/// The point selected last, when points are chosen.
fn last_point(m: &Mesh, chosen: &Choice) -> Option<u32> {
    let active = chosen.active().filter(|_| chosen.kind() == Element::Point)?;
    chosen.points(m).contains(&active).then_some(active)
}

fn separate(state: &mut State) -> Result<(), Refusal> {
    let (object, id) = state.edited().ok_or(NO_MESH)?;
    let chosen = state.choice(id).cloned().filter(|c| !c.is_empty()).ok_or(NOTHING_CHOSEN)?;
    let from = state.doc.object(object).ok_or(NO_MESH)?.clone();
    let body = state.doc.body(id).ok_or(NO_MESH)?.clone();
    let part = body.mesh.only(&chosen).mesh;
    let size = |m: &Mesh| (m.points().len(), m.edges().len(), m.face_count());
    if size(&part) == size(&body.mesh) {
        return Err("Leave something behind: everything is selected");
    }
    // A side or a corner of a face that stays is only copied.
    let mut rest = body.mesh.clone();
    for (kind, what) in [(Element::Face, Delete::Faces), (Element::Edge, Delete::Edges), (Element::Point, Delete::Points)] {
        let mut here = state.choice(id).cloned().unwrap_or_default();
        here.become_kind(kind, &rest);
        let alone = |piece: &u32| match kind {
            Element::Face => true,
            Element::Edge => rest.edge_faces(*piece).next().is_none(),
            Element::Point => rest.neighbours(*piece).next().is_none(),
        };
        let gone: Vec<u32> = here.pieces().iter().copied().filter(alone).collect();
        let done = rest.delete(what, &gone);
        state.set_choice(id, here.follow(&rest, &done));
        rest = done.mesh;
    }
    state.doc.body_mut(id).ok_or(NO_MESH)?.mesh = rest;
    state.set_choice(id, Choice::new(chosen.kind(), []));
    let new = state.doc.add_mesh(&from.name, part, body.slots, from.parent, from.place);
    if let Some(o) = state.doc.object_mut(new) {
        o.steps = from.steps;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/act/mesh/tests.rs"]
mod tests;
