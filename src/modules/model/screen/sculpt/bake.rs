//! Baking the sculpted detail as bumps on the sheets of the simple mesh, beside everything else.
use super::{Id, Modelling, NO_MESH};
use crate::{
    gfx::gfx3d::{
        bake::{Baked, Face, Picture, Reach, normals},
        mesh::{Mesh, layers::MATERIAL, levels::Levels},
    },
    modules::model::doc::{Body, Doc, flat::uv_maps, sheets::Normals},
    ui::background::{self, Pending},
};
use glam::Vec2;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

/// How much further than the detail stands away the rays look for it, and the least they do, of the size of the mesh.
const ROOM: f32 = 1.5;
const LEAST: f32 = 0.005;

/// What a baking has made: each sheet with its size and its bumps. None once it was stopped.
type Made = Option<Vec<(Id, [u32; 2], Baked)>>;
pub(super) struct Baking {
    slot: Option<Pending<Made>>,
    /// The mesh as it was at the start.
    of: (Id, u64),
    /// Of 1000, for the sheet that is worked on.
    share: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

/// A mesh, and the sheet that each of its materials has.
struct OnSheets {
    body: Body,
    sheets: Vec<Option<Id>>,
}
impl OnSheets {
    fn new(doc: &Doc, body: &Body) -> OnSheets {
        OnSheets { body: body.clone(), sheets: body.slots.iter().map(|m| doc.sheet_of(*m).map(|s| s.id)).collect() }
    }
    /// The triangles that lie on a sheet, by the first UV map, which the game shows.
    fn on(&self, sheet: Id) -> Vec<(Face, [Vec2; 3])> {
        let mesh = &self.body.mesh;
        let Some(places) = uv_maps(mesh).first().map(|map| mesh.uv_places(map)) else { return vec![] };
        if !self.sheets.contains(&Some(sheet)) {
            return vec![];
        }
        let slots = mesh.layer(MATERIAL, "");
        let is_on = |face: u32| {
            let slot = usize::try_from(slots.map_or(0, |s| s[face as usize]));
            slot.is_ok_and(|slot| self.sheets.get(slot) == Some(&Some(sheet)))
        };
        let on_paper = |c: u32| Vec2::new(places[c as usize].x, 1.0 - places[c as usize].y);
        faces(mesh).into_iter().filter(|(.., face)| is_on(*face)).map(|(face, corners, _)| (face, corners.map(on_paper))).collect()
    }
}

/// Each triangle with the smooth normals of its corners, and its corners in the mesh.
fn faces(mesh: &Mesh) -> Vec<(Face, [u32; 3], u32)> {
    let (cut, normal) = (mesh.triangles(), mesh.corner_normals());
    let face = |(corners, face): (&[u32; 3], &u32)| {
        let at = corners.map(|c| mesh.point(mesh.corner_point(c)));
        (Face { at, normal: corners.map(|c| normal[c as usize]) }, *corners, *face)
    };
    cut.corners.iter().zip(&cut.face).map(face).collect()
}
/// How far away from the simple mesh the sculpted one can stand: what rounding it off takes away, and the strokes.
fn reach(levels: &Levels, simple: &Mesh, fine: &Mesh) -> f32 {
    let most = |a: &Mesh, b: &Mesh| a.points().iter().zip(b.points()).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
    let smooth = levels.smooth(levels.top());
    let size = simple.bounds().map_or(0.0, |(low, high)| low.distance(high));
    // The points of a mesh are the first ones of its finer levels.
    ((most(simple, &smooth) + most(&smooth, fine)) * ROOM).max(size * LEAST)
}

impl super::Sculpting {
    pub(super) fn stop_baking(&mut self) {
        if let Some(baking) = self.baking.take() {
            baking.stop.store(true, Ordering::Relaxed);
        }
    }
    /// How far the baking is, 0 to 1.
    pub(super) fn baked(&self) -> Option<f32> {
        self.baking.as_ref().map(|b| b.share.load(Ordering::Relaxed) as f32 / 1000.0)
    }
}
impl Modelling {
    /// The sheets that the sculpted mesh lies on, or why its bumps have no place.
    pub(super) fn sheets_to_bake(&self) -> Result<Vec<(Id, [u32; 2])>, &'static str> {
        let doc = self.work.doc();
        let body = self.sculpted().and_then(|(_, mesh)| doc.body(mesh)).ok_or(NO_MESH)?;
        if !body.is_detailed() {
            return Err("There is no detail to bake: add a level and sculpt on it first");
        }
        if uv_maps(&body.mesh).is_empty() {
            return Err("Unwrap it first, in the UV area: the bumps go on its UV map");
        }
        let mut sheets: Vec<_> = body.slots.iter().filter_map(|m| doc.sheet_of(*m)).map(|s| (s.id, s.size)).collect();
        sheets.sort_unstable();
        sheets.dedup();
        if sheets.is_empty() { Err("Give its material a sheet first, in the Texture area") } else { Ok(sheets) }
    }
    pub(super) fn begin_baking(&mut self) {
        let sheets = match self.sheets_to_bake() {
            Ok(sheets) => sheets,
            Err(why) => return self.refused = Some(why),
        };
        let Some((_, mesh)) = self.sculpted() else { return };
        let doc = self.work.doc();
        let Some(body) = doc.body(mesh) else { return };
        let (key, own) = (body.key(), OnSheets::new(doc, body));
        let others: Vec<OnSheets> = doc.other_bodies(mesh).map(|b| OnSheets::new(doc, b)).collect();
        self.sculpt.stop_baking();
        let (share, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let slot = {
            let (share, stop) = (share.clone(), stop.clone());
            background::start(move || bake(&own, &others, sheets, &share, &stop))
        };
        self.sculpt.baking = Some(Baking { slot: Some(slot), of: (mesh, key), share, stop });
    }
    /// Puts what was baked on its sheets, as one step of undo.
    pub(in super::super) fn take_baked(&mut self) {
        // It would break off what the mouse holds.
        if self.is_shaping() || self.held.is_some() || self.work.is_going_on() || self.is_stroking() {
            return;
        }
        let Some(baking) = &mut self.sculpt.baking else { return };
        let of = baking.of;
        let Some(made) = background::done(&mut baking.slot) else { return };
        self.sculpt.baking = None;
        let Some(made) = made.flatten() else { return self.refused = Some("Baking broke off: try again") };
        if !self.is_as_it_was(of) {
            return self.refused = Some("The mesh changed while it was baked: bake again");
        }
        self.give_up();
        let mut is_same = true;
        self.work.change("Bake bumps", |state| {
            for (sheet, size, baked) in made {
                // One that was made larger meanwhile, or is gone, cannot take it.
                let Some(sheet) = state.doc.sheet_mut(sheet).filter(|s| s.size == size) else {
                    is_same = false;
                    continue;
                };
                let was = sheet.under.as_ref().map(|n| n.px().as_slice());
                sheet.under = Some(Normals::new(Arc::new(baked.onto(was))));
            }
        });
        if !is_same {
            self.refused = Some("A sheet changed while it was baked: bake again");
        }
    }
}

fn bake(own: &OnSheets, others: &[OnSheets], sheets: Vec<(Id, [u32; 2])>, share: &AtomicU32, stop: &AtomicBool) -> Made {
    let levels = own.body.levels();
    let fine = levels.build(levels.top());
    let far = reach(&levels, &own.body.mesh, &fine);
    let high: Vec<Face> = faces(&fine).into_iter().map(|(face, ..)| face).collect();
    let bake = |(sheet, size): (Id, [u32; 2])| {
        let low = own.on(sheet);
        let others: Vec<[Vec2; 3]> = others.iter().flat_map(|o| o.on(sheet)).map(|(_, uv)| uv).collect();
        let picture = Picture { size: (size[0] as i32, size[1] as i32), low: &low, others: &others };
        Some((sheet, size, normals(picture, &high, Reach { out: far, within: far }, share, stop)?))
    };
    sheets.into_iter().map(bake).collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/sculpt/bake/tests.rs"]
mod tests;
