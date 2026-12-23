//! A canvas locked to a palette: its layers hold only these colours. Drawing ends in `PixBuf::end` or one of its
//! `replace_*`, which snap what changed to them; `Stack::add` and `reshape` snap whole pictures; changing a colour of the list recolours the picture
//! (`Stack::repaint`). Masks are not colours and stay as they are. Opacity, blend modes and effects still mix.
use super::super::buf::PixBuf;
use super::super::ops::{self, Img};
use super::Stack;
use crate::gfx::retro;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Half see-through: a machine shows a pixel at this alpha or more, and drops one under it.
const SOLID: u8 = 128;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Locked {
    pub colours: Vec<[u8; 3]>,
    /// The old hardware whose limits the canvas keeps (`retro::Machine::name`), which also has no half-clear pixels.
    #[serde(default)]
    pub machine: Option<String>,
}

impl Locked {
    /// Locked to `colours`, each once; None with no colour.
    pub fn new(colours: &[[u8; 3]], machine: Option<&retro::Machine>) -> Option<Arc<Locked>> {
        let mut once: Vec<[u8; 3]> = Vec::with_capacity(colours.len());
        for c in colours {
            let c = machine.map_or(*c, |m| on(*c, m));
            if !once.contains(&c) {
                once.push(c);
            }
        }
        (!once.is_empty()).then(|| Arc::new(Locked { colours: once, machine: machine.map(|m| m.name.to_string()) }))
    }
    pub fn machine(&self) -> Option<&'static retro::Machine> {
        retro::machine(self.machine.as_deref()?)
    }
    /// The canvas kept these: read from its saved layers.
    pub fn read(v: &serde_json::Value) -> Option<Arc<Locked>> {
        serde_json::from_value::<Locked>(v.clone()).ok().filter(|l| !l.colours.is_empty()).map(Arc::new)
    }
    /// Moves every pixel to its nearest colour.
    pub fn snap(&self, img: &mut Img) {
        ops::quantize_palette(img, &self.colours);
        if self.machine.is_some() {
            for p in img.d.chunks_exact_mut(4) {
                p[3] = if p[3] < SOLID { 0 } else { 255 };
            }
        }
    }
    /// `c` as the canvas will hold it.
    pub fn nearest(&self, c: [u8; 4]) -> [u8; 4] {
        let mut one = Img { w: 1, h: 1, d: c.to_vec() };
        self.snap(&mut one);
        [one.d[0], one.d[1], one.d[2], one.d[3]]
    }
}

/// `c` as machine `m` shows it.
fn on(c: [u8; 3], m: &retro::Machine) -> [u8; 3] {
    let [r, g, b, _] = retro::on_machine([c[0], c[1], c[2], 255], m);
    [r, g, b]
}

/// Every pixel of colour `from` in `to`, with its alpha kept.
pub fn swap(img: &mut Img, from: [u8; 3], to: [u8; 3]) {
    for p in img.d.chunks_exact_mut(4).filter(|p| p[..3] == from) {
        p[..3].copy_from_slice(&to);
    }
}

impl Stack {
    /// Gives the buffer being drawn on the canvas's colours, so what is drawn there snaps to them; a mask gets none.
    pub fn lend_colours(&self, live: &mut PixBuf) {
        live.colours = if self.editing_mask() { None } else { self.colours.clone() };
    }
    /// Pixels made for a new layer, in the canvas's locked colours.
    pub(super) fn in_colours(&self, w: i32, h: i32, px: Vec<u8>) -> Vec<u8> {
        let mut img = Img { w, h, d: px };
        if let Some(c) = &self.colours {
            c.snap(&mut img);
        }
        img.d
    }
    /// The colours for a canvas made for machine `m`: all it has when it is a small fixed set, else the ones the
    /// picture uses most (or `palette` on an empty canvas), merged down to as many as it shows at once.
    pub fn fitted(&self, live: &PixBuf, palette: &[[u8; 3]], m: &'static retro::Machine) -> Option<Arc<Locked>> {
        if !m.fixed.is_empty() && m.fixed.len() <= m.colours {
            return Locked::new(m.fixed, Some(m));
        }
        let mut used = retro::used((0..self.list.len()).map(|k| &self.pixels(k, live).px));
        if used.is_empty() {
            used = palette.iter().map(|c| ([c[0], c[1], c[2], 255], 1)).collect();
        }
        let few: Vec<[u8; 3]> = retro::fitted(&used, m).iter().map(|c| [c[0], c[1], c[2]]).collect();
        Locked::new(&few, Some(m))
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/locked/tests.rs"]
mod tests;
