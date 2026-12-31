//! What can be done to a scene. An action holds its own settings: the panel shows those of the last one, and changing them
//! undoes it and does it again in the new way.
//!
//! - `transform`: moving, turning and scaling, and what it all goes about.
//! - `mesh`: the tools of Edit mode.
//! - `uv`: the tools of the UV view.
//! - `objects`: the tools of Object mode, and adding things.
use super::doc::work::{State, Work};
use glam::Vec3;
use std::ops::RangeInclusive;

pub mod mesh;
pub mod objects;
pub mod transform;
pub mod uv;

/// Why an action did nothing, for the message to the user.
pub type Refusal = &'static str;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Transform(transform::Transform),
    Mesh(mesh::MeshTool),
    Uv(uv::UvTool),
    Object(objects::ObjectTool),
}

/// A setting of an action, for whoever draws it.
pub enum Setting<'a> {
    /// Metres.
    Length(&'static str, &'a mut f32, RangeInclusive<f32>),
    Number(&'static str, &'a mut f32, RangeInclusive<f32>),
    /// A share, shown in percent.
    Percent(&'static str, &'a mut f32, RangeInclusive<f32>),
    /// Radians.
    Angle(&'static str, &'a mut f32),
    Count(&'static str, &'a mut u32, RangeInclusive<u32>),
    Switch(&'static str, &'a mut bool),
    /// Metres along X, Y and Z.
    Move(&'static str, &'a mut Vec3),
    Scale(&'static str, &'a mut Vec3),
}

impl Action {
    /// As menus, the panel and the undo list call it.
    pub fn label(&self) -> &'static str {
        match self {
            Action::Transform(t) => t.label(),
            Action::Mesh(t) => t.label(),
            Action::Uv(t) => t.label(),
            Action::Object(t) => t.label(),
        }
    }
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        match self {
            Action::Transform(t) => t.settings(),
            Action::Mesh(t) => t.settings(),
            Action::Uv(t) => t.settings(),
            Action::Object(t) => t.settings(),
        }
    }
    /// Does it. After a refusal the state is only good to be thrown away.
    pub fn run(&self, state: &mut State) -> Result<(), Refusal> {
        match self {
            Action::Transform(t) => t.run(state),
            Action::Mesh(t) => t.run(state),
            Action::Uv(t) => t.run(state),
            Action::Object(t) => t.run(state),
        }?;
        state.doc.check_detail()
    }
}

impl Work {
    /// Does an action as one step of undo, or nothing at all.
    pub fn act(&mut self, action: &Action) -> Result<(), Refusal> {
        self.cancel();
        self.try_out(action)?;
        self.keep(action);
        Ok(())
    }
    /// Makes one step of an action that was tried out. One with settings is a step even when nothing is different, so
    /// that the settings can go on from there.
    pub fn keep(&mut self, action: &Action) {
        self.finish_as(action.label(), !action.clone().settings().is_empty());
    }
    /// Shows what an action would do, from how the scene was before the last try. `finish` keeps it, `cancel` does not.
    pub fn try_out(&mut self, action: &Action) -> Result<(), Refusal> {
        let done = action.run(self.begin());
        if done.is_err() {
            self.cancel();
        }
        done
    }
    /// Does the last step again in another way. After a refusal it stays as it was.
    pub fn act_again(&mut self, action: &Action) -> Result<(), Refusal> {
        self.change_last(action.label(), |state| action.run(state))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/model/act/tests.rs"]
mod tests;
