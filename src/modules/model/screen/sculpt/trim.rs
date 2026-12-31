//! Trim: an outline drawn over the mesh cuts away what lies under it.
use super::{super::hold::TOOL_LINE, Going, Modelling, Work, keys};
use crate::{
    gfx::gfx3d::{
        mesh::{modify::Trouble, sculpt::trim::crosses_itself},
        pick::Ray,
    },
    modules::model::doc::detail::DETAILED,
    theme,
};
use eframe::egui;
use glam::{Mat4, Vec2, Vec3};

/// From one corner of the outline to the next, at least, and how wide it must be to count as one, in points of the view.
const STEP: f32 = 4.0;
const LEAST: f32 = 6.0;
/// How far before and behind the mesh the cut reaches, of its depth.
const ROOM: f32 = 0.1;

impl Modelling {
    pub(super) fn begin_trim(&mut self, at: Vec2, world: Mat4) {
        self.sculpt.going =
            Some(Going { work: Work::Trim(vec![at]), name: keys::label(&keys::SCULPT, "sculpt_trim"), world, began: Vec3::ZERO });
    }
    pub(super) fn draw_trim(&mut self, to: Vec2) {
        if let Some(Going { work: Work::Trim(outline), .. }) = &mut self.sculpt.going
            && outline.last().is_none_or(|last| last.distance(to) >= STEP)
        {
            outline.push(to);
        }
    }
    pub(super) fn draw_outline(&self, p: &egui::Painter, from: egui::Pos2) {
        let Some(Going { work: Work::Trim(outline), .. }) = &self.sculpt.going else { return };
        let line = outline.iter().map(|at| from + egui::vec2(at.x, at.y)).collect();
        p.add(egui::Shape::closed_line(line, egui::Stroke::new(TOOL_LINE, theme::ACCENT)));
    }
    /// Cuts, once the outline is drawn. A mere click takes the object under it, as with the brushes.
    pub(super) fn trim(&mut self, outline: &[Vec2], world: Mat4) {
        let (low, high) = outline.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
        if (high - low).min_element() < LEAST {
            if let Some(at) = outline.first() {
                self.take_other(*at);
            }
            return;
        }
        if crosses_itself(outline) {
            return self.refused = Some("The outline crosses itself: draw it without a loop");
        }
        if self.sculpted().and_then(|(_, mesh)| self.work.doc().body(mesh)).is_some_and(|b| b.is_detailed()) {
            return self.refused = Some(DETAILED);
        }
        let (rays, ahead): (Vec<Ray>, Vec3) = (outline.iter().map(|at| self.view.eye().ray(*at)).collect(), self.view.cam.forward());
        let symmetry = self.sculpt.symmetry;
        self.change_sculpted(keys::label(&keys::SCULPT, "sculpt_trim"), |mesh| {
            let Some((near, far)) = mesh.bounds().and_then(|bounds| caps(&rays, ahead, world, bounds)) else {
                return Err("The mesh lies behind the view");
            };
            let made = mesh.trimmed(&near, &far, &symmetry).map_err(|why| match why {
                Trouble::TooBig => "The mesh has too many faces to trim: rebuild it with fewer in the Detail panel",
                _ => "Trimming did not work out here: draw another outline",
            })?;
            if made.face_count() == 0 {
                return Err("This would take all of the mesh away");
            }
            *mesh = made;
            Ok(())
        });
    }
}

/// The outline before the mesh and behind it, in the mesh's own space. Each lies flat across the view. None when all of
/// the mesh is behind the eye.
fn caps(rays: &[Ray], ahead: Vec3, world: Mat4, (low, high): (Vec3, Vec3)) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
    let corner = |k: usize| Vec3::new([low.x, high.x][k & 1], [low.y, high.y][k >> 1 & 1], [low.z, high.z][k >> 2]);
    let depths = (0..8).map(|k| world.transform_point3(corner(k)).dot(ahead));
    let (near, far) = depths.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), d| (a.min(d), b.max(d)));
    let room = ((far - near) * ROOM).max(f32::EPSILON);
    // Nothing is cut that the view does not show because it is too near.
    let eye = rays.first()?.0.dot(ahead);
    let (near, far) = ((near - room).max(eye), far + room);
    let back = world.inverse();
    let at = |depth: f32| {
        rays.iter().map(|(from, way)| back.transform_point3(*from + *way * ((depth - from.dot(ahead)) / way.dot(ahead)))).collect()
    };
    (near < far).then(|| (at(near), at(far)))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/sculpt/trim/tests.rs"]
mod tests;
