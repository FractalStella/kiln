//! The Gradient tool: a drag over the view or the flat picture blends the two colours over all of one object, also over its
//! sides that do not show.
use super::super::Modelling;
use super::{Going, Over};
use crate::{
    gfx::picture::{
        coat::Inks,
        gradient::{Fade, Ramp, Shape, ends, param},
        maps::Painting,
    },
    modules::model::doc::Id,
    ui::gradient::Stop,
};
use glam::Vec2;

#[derive(Clone, Copy, Default)]
pub(super) struct Kind {
    pub(super) fade: Fade,
    pub(super) shape: Shape,
}
/// A gradient that is being drawn.
pub(super) struct Drag {
    /// The texels of the object, and where each lies in the view or on the sheet.
    spots: Vec<(u32, Vec2)>,
    ramp: Ramp,
    shape: Shape,
    pub(super) from: (f32, f32),
    pub(super) to: (f32, f32),
}
impl Drag {
    pub(super) fn lay(&self, inks: &Inks, painting: &mut Painting) {
        let way = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let colour = |at: Vec2| self.ramp.at(param(self.shape, way, (at.x - self.from.0, at.y - self.from.1)), 0.0);
        // A click alone is no gradient, nor is a drag that came back.
        if way == (0.0, 0.0) {
            painting.cancel_stroke();
        } else {
            inks.blend(&self.spots, colour, painting);
        }
    }
}

impl Modelling {
    pub(super) fn begin_gradient(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) {
        let Some((surface, object)) = self.object_at(sheet, at, is_flat) else { return };
        let is_its = |t: usize| surface.objects[t] == object;
        let spots = if is_flat {
            let w = self.sheet_size().x as u32;
            let place = |i: u32| Vec2::new((i % w) as f32, (i / w) as f32) + 0.5;
            surface.sheet.texels_of(is_its).into_iter().map(|i| (i, place(i))).collect()
        } else {
            self.look(&surface).spots(&surface.sheet, is_its)
        };
        let t = &self.texture;
        let opaque = |[r, g, b]: [u8; 3]| [r, g, b, 255];
        let (near, far) = ends(t.blend.fade, opaque(t.colour), opaque(t.second));
        let drag = Drag {
            spots,
            ramp: Ramp::new(&[Stop { at: 0.0, col: near }, Stop { at: 1.0, col: far }]),
            shape: t.blend.shape,
            from: at,
            to: at,
        };
        let over = if is_flat { Over::Flat } else { Over::Model { surface, looks: vec![] } };
        let inks = t.inks();
        let Some(painting) = self.view.paintings.get_mut(sheet) else { return };
        painting.live.begin();
        self.texture.going =
            Some(Going { sheet, parts: vec![], gradient: Some(drag), placed: None, works: false, over, inks, name: "Gradient" });
    }
}
