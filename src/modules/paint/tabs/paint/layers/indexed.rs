//! An indexed canvas: its layers hold only the colours of its slots (`slots.rs`). Drawing ends in `PixBuf::end` or one of
//! its `replace_*`, which snap what changed to them; `Stack::add` and `reshape` snap whole pictures; a slot's new colour
//! recolours every layer (`Stack::recolour`, or `follow` when a Palette node of the board changed it). Masks are not
//! colours and stay as they are. Opacity, blend modes and effects still mix.
use super::super::buf::PixBuf;
use super::super::ops::Img;
use super::{Slots, Stack};
use crate::gfx::retro;
use std::collections::HashSet;
use std::sync::Arc;

impl Stack {
    /// Gives the buffer being drawn on the canvas's colours, so what is drawn there snaps to them; a mask gets none.
    pub fn lend_colours(&self, live: &mut PixBuf) {
        live.colours = if self.editing_mask() { None } else { self.colours.clone() };
    }
    /// The same for every layer's own pixels, wherever the layer is: their undo steps are read by them.
    pub(super) fn lend_all(&mut self) {
        let colours = self.colours.clone();
        for b in self.every_layer().filter_map(|l| l.buf.as_mut()) {
            b.colours.clone_from(&colours);
        }
    }
    /// Pixels made for a new layer, in the canvas's colours.
    pub(super) fn in_colours(&self, w: i32, h: i32, px: Vec<u8>) -> Vec<u8> {
        let mut img = Img { w, h, d: px };
        if let Some(c) = &self.colours {
            c.snap(&mut img);
        }
        img.d
    }
    /// Every colour the layers have, the most used first.
    pub fn used_colours(&self, live: &PixBuf) -> Vec<[u8; 3]> {
        let mut seen = HashSet::new();
        let all = retro::used((0..self.list.len()).map(|k| &self.pixels(k, live).px));
        all.into_iter().map(|([r, g, b, _], _)| [r, g, b]).filter(|c| seen.insert(*c)).collect()
    }
    /// The colours of an indexed canvas change with the palette `source` it takes them from: no undo step, as undo goes by
    /// the node that has it. The brush colours change by the answer; None when nothing did.
    pub fn follow(&mut self, live: &mut PixBuf, source: &Slots) -> Option<super::super::slots::Recolour> {
        let was = self.colours.clone()?;
        let to = was.following(source, || self.used_colours(live).into_iter().collect())?;
        let by = was.changes(&to);
        self.carry(live, Arc::new(to));
        self.resync();
        Some(by)
    }
    /// The colours for a canvas made for machine `m`: all it has when it is a small fixed set, else the ones the
    /// picture uses most (or `palette` on an empty canvas), merged down to as many as it shows at once.
    pub fn fitted(&self, live: &PixBuf, palette: &[[u8; 3]], m: &'static retro::Machine) -> Option<Arc<Slots>> {
        if !m.fixed.is_empty() && m.fixed.len() <= m.colours {
            return Slots::new(m.fixed, Some(m));
        }
        let mut used = retro::used((0..self.list.len()).map(|k| &self.pixels(k, live).px));
        if used.is_empty() {
            used = palette.iter().map(|c| ([c[0], c[1], c[2], 255], 1)).collect();
        }
        let few: Vec<[u8; 3]> = retro::fitted(&used, m).iter().map(|c| [c[0], c[1], c[2]]).collect();
        Slots::new(&few, Some(m))
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/indexed/tests.rs"]
mod tests;
