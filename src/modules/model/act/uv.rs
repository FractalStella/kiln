//! The tools of the UV view. Each works on the map that is worked on, and on the faces or corners chosen of it.
use super::{
    Refusal, Setting,
    mesh::{NO_FACES, NO_MESH, NOTHING_CHOSEN},
};
use crate::{
    gfx::gfx3d::mesh::{
        Mesh,
        edit::MOST_CUTS,
        layers::PINNED,
        uv::{
            arrange::{self, LineUp},
            bounds,
            pack::Pack,
            project::Around,
            unwrap::Way,
        },
    },
    modules::model::doc::work::State,
};
use glam::{Mat4, Vec2};
use std::collections::BTreeSet;

/// The most that islands can stand apart, as a share of the sheet.
pub const MOST_MARGIN: f32 = 0.2;

/// Moves, turns and scales about a place on the sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shift {
    pub about: Vec2,
    pub by: Vec2,
    pub turn: f32,
    pub scale: Vec2,
}
impl Shift {
    pub fn new(about: Vec2) -> Shift {
        Shift { about, by: Vec2::ZERO, turn: 0.0, scale: Vec2::ONE }
    }
    pub fn place(&self, p: Vec2) -> Vec2 {
        self.about + Vec2::from_angle(self.turn).rotate((p - self.about) * self.scale) + self.by
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum UvTool {
    /// `even`: keeps the sizes of faces rather than their angles.
    Unwrap {
        even: bool,
        how: Pack,
    },
    /// Cuts by itself, where faces lean further than `lean` from each other.
    Auto {
        lean: f32,
        even: bool,
        how: Pack,
    },
    Project(Around),
    /// `seen` takes a point of the scene to where it is in the view.
    ProjectView {
        seen: Mat4,
    },
    /// In even rows from the face chosen last.
    Quads,
    Relax {
        times: u32,
    },
    Pack {
        how: Pack,
        same_size: bool,
    },
    Straighten,
    Align {
        axis: usize,
        to: LineUp,
    },
    Stitch,
    Weld,
    Pin {
        on: bool,
    },
    Flip {
        axis: usize,
    },
    SameScale,
    Stack,
    /// `torn`: leaves behind what it was joined to.
    Move {
        shift: Shift,
        torn: bool,
    },
}

impl UvTool {
    pub fn label(&self) -> &'static str {
        match self {
            UvTool::Unwrap { .. } => "Unwrap",
            UvTool::Auto { .. } => "Auto unwrap",
            UvTool::Project(Around::Box) => "Project from a box",
            UvTool::Project(Around::Cylinder) => "Project from a cylinder",
            UvTool::Project(Around::Sphere) => "Project from a sphere",
            UvTool::ProjectView { .. } => "Project from the view",
            UvTool::Quads => "Quads",
            UvTool::Relax { .. } => "Relax",
            UvTool::Pack { .. } => "Pack",
            UvTool::Straighten => "Straighten",
            UvTool::Align { .. } => "Align",
            UvTool::Stitch => "Stitch",
            UvTool::Weld => "Weld",
            UvTool::Pin { on: true } => "Pin",
            UvTool::Pin { .. } => "Unpin",
            UvTool::Flip { .. } => "Flip",
            UvTool::SameScale => "Same scale",
            UvTool::Stack => "Stack",
            UvTool::Move { torn: true, .. } => "Rip",
            UvTool::Move { shift, .. } if shift.turn != 0.0 => "Rotate",
            UvTool::Move { shift, .. } if shift.scale != Vec2::ONE => "Scale",
            UvTool::Move { .. } => "Move",
        }
    }
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let margin = |how| Setting::Percent("Margin", how, 0.0..=MOST_MARGIN);
        match self {
            UvTool::Unwrap { even, how } => {
                vec![Setting::Switch("Even sizes", even), margin(&mut how.margin), Setting::Switch("Turn islands", &mut how.turn)]
            }
            UvTool::Auto { lean, even, how } => vec![
                Setting::Angle("Cut from", lean),
                Setting::Switch("Even sizes", even),
                margin(&mut how.margin),
                Setting::Switch("Turn islands", &mut how.turn),
            ],
            UvTool::Pack { how, same_size } => {
                vec![margin(&mut how.margin), Setting::Switch("Turn islands", &mut how.turn), Setting::Switch("Same detail", same_size)]
            }
            UvTool::Relax { times } => vec![Setting::Count("Times", times, 1..=MOST_CUTS)],
            UvTool::Move { shift, .. } => {
                let Shift { by, turn, scale, .. } = shift;
                vec![
                    Setting::Percent("Right", &mut by.x, f32::MIN..=f32::MAX),
                    Setting::Percent("Up", &mut by.y, f32::MIN..=f32::MAX),
                    Setting::Angle("Turn", turn),
                    Setting::Percent("Width", &mut scale.x, f32::MIN..=f32::MAX),
                    Setting::Percent("Height", &mut scale.y, f32::MIN..=f32::MAX),
                ]
            }
            _ => vec![],
        }
    }

    pub fn run(&self, state: &mut State) -> Result<(), Refusal> {
        let (object, id) = state.edited().ok_or(NO_MESH)?;
        let (map, corners, world) = (state.uv_map(id), state.uv_corners(id), state.doc.world(object));
        let last = state.choice(id).and_then(|c| c.active());
        let mesh = &mut state.doc.body_mut(id).ok_or(NO_MESH)?.mesh;
        if let UvTool::Pin { on } = self {
            if corners.is_empty() {
                return Err(NOTHING_CHOSEN);
            }
            let pins = mesh.layer_mut(PINNED, "");
            corners.iter().for_each(|c| pins[*c as usize] = *on);
            return Ok(());
        }
        let mut places = mesh.uv_places(&map);
        self.lay(mesh, &mut places, &corners, last, world)?;
        if places.iter().any(|p| !p.is_finite()) {
            return Err("These faces are too flat to lay out");
        }
        mesh.set_uv_places(&map, &places);
        Ok(())
    }
    /// Changes `places` for the chosen `corners`. The tools that lay out a whole map take all of it when nothing is chosen.
    fn lay(&self, mesh: &Mesh, places: &mut [Vec2], corners: &BTreeSet<u32>, last: Option<u32>, world: Mat4) -> Result<(), Refusal> {
        let takes_all = matches!(
            self,
            UvTool::Unwrap { .. }
                | UvTool::Auto { .. }
                | UvTool::Project(_)
                | UvTool::ProjectView { .. }
                | UvTool::Pack { .. }
                | UvTool::SameScale
        );
        if corners.is_empty() && !takes_all {
            return Err(NOTHING_CHOSEN);
        }
        let is_whole = |f: &u32| mesh.corners(*f).all(|c| corners.contains(&(c as u32)));
        let is_shown = |f: &u32| !mesh.is_hidden(crate::gfx::gfx3d::mesh::choice::Element::Face, *f);
        let all = (0..mesh.face_count() as u32).filter(is_shown);
        let faces: BTreeSet<u32> = all.filter(|f| corners.is_empty() || is_whole(f)).collect();
        let faces = || if faces.is_empty() { Err(NO_FACES) } else { Ok(&faces) };
        let way = |even: bool| if even { Way::Sizes } else { Way::Angles };
        // Islands count as chosen with any corner of them.
        let islands = |places: &[Vec2]| -> Vec<Vec<u32>> {
            let is_chosen = |f: &u32| corners.is_empty() || mesh.corners(*f).any(|c| corners.contains(&(c as u32)));
            mesh.uv_islands(places).into_iter().filter(|island| island.iter().any(is_chosen)).collect()
        };
        match self {
            UvTool::Unwrap { even, how } => _ = mesh.unwrap(places, faces()?, None, way(*even), how),
            UvTool::Auto { lean, even, how } => _ = mesh.unwrap(places, faces()?, Some(*lean), way(*even), how),
            UvTool::Project(around) => mesh.project(places, faces()?, *around),
            UvTool::ProjectView { seen } => {
                let seen = *seen * world;
                mesh.project_from(places, faces()?, |p| seen.project_point3(p).truncate());
            }
            UvTool::Quads => {
                let faces = faces()?;
                let first = last.filter(|f| faces.contains(f)).or(faces.first().copied()).filter(|f| mesh.face(*f).len() == 4);
                let first = first.ok_or("Click a face with four sides last: the rows start there")?;
                if mesh.uv_area(places, first).abs() < 1e-9 {
                    mesh.unwrap(places, &BTreeSet::from([first]), None, Way::Angles, &Pack::default());
                }
                mesh.follow_quads(places, faces, first);
            }
            UvTool::Relax { times } => mesh.relax_uv(places, corners, *times),
            UvTool::Pack { how, same_size } => {
                let chosen = islands(places).into_iter().flatten().filter(is_shown).collect();
                mesh.pack_uv(places, &chosen, how, *same_size);
            }
            UvTool::Straighten if mesh.straighten(places, corners) == 0 => {
                return Err("Select a row of edges with two ends");
            }
            UvTool::Straighten => {}
            UvTool::Align { axis, to } => arrange::align(places, &mesh.uv_spots(places).grown(corners), *axis, *to),
            UvTool::Stitch if mesh.stitch(places, corners) == 0 => {
                return Err("Select edges where one island was cut from another");
            }
            UvTool::Stitch => {}
            UvTool::Weld => mesh.weld_uv(places, corners),
            UvTool::Flip { axis } => {
                let (low, high) = bounds(corners.iter().map(|c| places[*c as usize])).ok_or(NOTHING_CHOSEN)?;
                for c in mesh.uv_spots(places).grown(corners) {
                    let at = &mut places[c as usize][*axis];
                    *at = low[*axis] + high[*axis] - *at;
                }
            }
            UvTool::SameScale => {
                let islands = islands(places);
                mesh.same_detail(places, &islands);
            }
            UvTool::Stack => {
                let islands = islands(places);
                if islands.len() < 2 {
                    return Err("Select two islands or more");
                }
                mesh.stack(places, &islands);
            }
            UvTool::Move { shift, torn } => {
                let moved = if *torn { corners.clone() } else { mesh.uv_spots(places).grown(corners) };
                moved.iter().for_each(|c| places[*c as usize] = shift.place(places[*c as usize]));
            }
            UvTool::Pin { .. } => {}
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/act/uv/tests.rs"]
mod tests;
