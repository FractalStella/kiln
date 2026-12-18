//! Ruler layers (card 229): drawing rulers and a symmetry setup kept as a layer, so a canvas can hold several sets
//! and the eye turns each on and off. A ruler layer has no paint (its pixels stay clear and refuse paint); strokes
//! follow the rulers of every ruler layer that shows, and take the symmetry of the topmost one that has it on. Its
//! changes are layer changes, so `Stack::track` makes them undo steps.
use super::super::buf::PixBuf;
use super::super::symmetry::Symmetry;
use super::{Layer, LayerKind, Stack};
use crate::ui::canvas2d::assist::Ruler;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct RulerLayer {
    pub rulers: Vec<Ruler>,
    pub sym: Symmetry,
}

impl RulerLayer {
    pub fn json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }
    pub fn from_json(v: &serde_json::Value) -> Option<RulerLayer> {
        if v.is_null() { None } else { serde_json::from_value(v.clone()).ok() }
    }
}

impl Stack {
    /// Ruler layers that show (their eye and their folders' eyes on), bottom first.
    fn ruler_layers(&self) -> impl Iterator<Item = (usize, &RulerLayer)> {
        self.list.iter().enumerate().filter_map(|(k, l)| l.rulers.as_ref().filter(|_| l.shown && !self.hidden_by_folder(k)).map(|r| (k, r)))
    }
    /// The rulers strokes follow: those of every ruler layer that shows.
    pub fn rulers_shown(&self) -> Vec<Ruler> {
        self.ruler_layers().flat_map(|(_, r)| r.rulers.iter().cloned()).collect()
    }
    /// The symmetry strokes take: the topmost ruler layer that shows and has one on, else none.
    pub fn symmetry(&self) -> Symmetry {
        self.ruler_layers().filter(|(_, r)| r.sym.active()).last().map(|(_, r)| r.sym).unwrap_or_default()
    }
    /// The ruler layer that ruler and symmetry edits go to: the current layer when it is one, else the topmost ruler
    /// layer that shows.
    pub fn ruler_target(&self) -> Option<usize> {
        if self.list.get(self.active).is_some_and(|l| l.kind() == LayerKind::Rulers) {
            return Some(self.active);
        }
        self.ruler_layers().last().map(|(k, _)| k)
    }
    /// Runs `f` on the target ruler layer, first adding one at the top when there is none. The current layer stays
    /// current, so turning on a mirror or adding a ruler never takes the brush off the layer being painted.
    pub fn edit_rulers<R>(&mut self, live: &PixBuf, f: impl FnOnce(&mut RulerLayer) -> R) -> R {
        let k = match self.ruler_target() {
            Some(k) => k,
            None => self.add_ruler_layer(live, RulerLayer::default()),
        };
        f(self.list[k].rulers.get_or_insert_default())
    }
    /// Puts a ruler layer at the top of the list, outside any folder, and returns its place. The current layer
    /// stays current.
    pub fn add_ruler_layer(&mut self, live: &PixBuf, r: RulerLayer) -> usize {
        self.next += 1;
        let n = self.list.iter().filter(|l| l.rulers.is_some()).count();
        let name = if n == 0 { "Rulers".to_string() } else { format!("Rulers {}", n + 1) };
        let mut layer = Layer::plain(self.next, name);
        // Clear pixels, like any layer: the live buffer takes them if the layer is made current.
        layer.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        layer.rulers = Some(r);
        self.list.push(layer);
        self.list.len() - 1
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/rulers/tests.rs"]
mod tests;
