//! Rebuilding the sculpted mesh with even faces, beside the window.
use super::{Id, Modelling, NO_FACES, NO_MESH};
use crate::{
    gfx::gfx3d::mesh::{
        Mesh,
        levels::{Levels, Refusal},
        remesh::{detail_of, remesh},
    },
    modules::model::doc::Body,
    ui::background::{self, Pending},
};

pub(super) const REBUILDING: &str = "Rebuilding with even faces...";

/// The simple mesh, and the levels over it with the one that shows when the detail is kept.
type Made = Result<(Mesh, Option<(Levels, Mesh)>), Refusal>;
struct Going {
    slot: Option<Pending<Made>>,
    /// The mesh as it was at the start.
    of: (Id, u64),
}
pub(super) struct Rebuild {
    pub(super) faces: usize,
    pub(super) keeps_detail: bool,
    going: Option<Going>,
}
impl Default for Rebuild {
    fn default() -> Rebuild {
        Rebuild { faces: 20_000, keeps_detail: false, going: None }
    }
}
impl Rebuild {
    pub(super) fn is_going(&self) -> bool {
        self.going.is_some()
    }
    /// What it makes is not wanted any more.
    pub(super) fn stop(&mut self) {
        self.going = None;
    }
}

impl Modelling {
    pub(super) fn begin_rebuilding(&mut self) {
        let Some((_, mesh)) = self.sculpted() else { return self.refused = Some(NO_MESH) };
        let Some(body) = self.work.doc().body(mesh).cloned() else { return };
        if body.mesh.face_count() == 0 {
            return self.refused = Some(NO_FACES);
        }
        let rebuild = &mut self.sculpt.rebuild;
        let (faces, keeps_detail, key) = (rebuild.faces, rebuild.keeps_detail, body.key());
        let slot = background::start(move || background::aside(|| made(&body, faces, keeps_detail)));
        rebuild.going = Some(Going { slot: Some(slot), of: (mesh, key) });
    }
    /// Puts the rebuilt mesh in the place of the old one, as one step of undo.
    pub(in super::super) fn take_rebuilt(&mut self) {
        // It would break off what the mouse holds.
        if self.is_shaping() || self.held.is_some() || self.work.is_going_on() || self.is_stroking() {
            return;
        }
        let Some(going) = &mut self.sculpt.rebuild.going else { return };
        let of = going.of;
        let Some(made) = background::done(&mut going.slot) else { return };
        self.sculpt.rebuild.going = None;
        let (mesh, detail) = match made {
            Some(Ok(made)) => made,
            Some(Err(why)) => return self.refused = Some(why),
            None => return self.refused = Some("Rebuilding broke off: try again"),
        };
        if !self.is_as_it_was(of) {
            return self.refused = Some("The mesh changed while it was rebuilt: rebuild it again");
        }
        self.give_up();
        self.work.change("Rebuild with even faces", |state| {
            if let Some(body) = state.doc.body_mut(of.0) {
                body.replace(mesh, detail);
            }
        });
    }
}

fn made(body: &Body, faces: usize, keeps_detail: bool) -> Made {
    let levels = body.levels();
    // With its mask and face sets when it is the one that shows.
    let finest = if levels.level() == levels.top() { body.sculpted() } else { levels.build(levels.top()) };
    let mesh = remesh(&finest, faces)?;
    let detail = keeps_detail.then(|| detail_of(&mesh, &finest)).transpose()?;
    Ok((mesh, detail))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/sculpt/rebuild/tests.rs"]
mod tests;
