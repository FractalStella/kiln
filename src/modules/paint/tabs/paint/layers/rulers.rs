//! Ruler layers (card 229): drawing rulers and a symmetry setup kept as a layer, so a canvas can hold several sets
//! and the eye turns each on and off. A ruler layer has no paint (its pixels stay clear and refuse paint); strokes
//! follow the rulers of every ruler layer that shows. One ruler layer is the target (`ruler_target`): edits go to it,
//! and its symmetry is the one strokes take, so what the tool bar shows is what strokes do. Its changes are layer
//! changes, so `Stack::track` makes them undo steps.
use super::super::buf::PixBuf;
use super::super::symmetry::Symmetry;
use super::{Layer, Stack};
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
    /// The symmetry strokes take: the target ruler layer's, else none.
    pub fn symmetry(&self) -> Symmetry {
        self.ruler_target().and_then(|k| self.list[k].rulers.as_ref()).map(|r| r.sym).unwrap_or_default()
    }
    /// The ruler layer that ruler and symmetry edits go to and whose symmetry strokes take: the current layer when it
    /// is a ruler layer that shows, else the topmost ruler layer that shows.
    pub fn ruler_target(&self) -> Option<usize> {
        if self.ruler_layers().any(|(k, _)| k == self.active) {
            return Some(self.active);
        }
        self.ruler_layers().last().map(|(k, _)| k)
    }
    /// The ruler layer whose rulers and mirror line can be moved by hand: the current layer, when it is a ruler layer
    /// that shows. From any other layer they guide and mirror strokes but stay where they are.
    pub fn held_rulers(&self) -> Option<usize> {
        self.ruler_target().filter(|k| *k == self.active)
    }
    /// Runs `f` on the target ruler layer. With none showing, the topmost hidden one (outside hidden folders) is shown
    /// again for it, and with none at all one is added at the top, so an edit always lands where it can be seen. The
    /// current layer stays current, so turning on a mirror or adding a ruler never takes the brush off the layer
    /// being painted.
    pub fn edit_rulers<R>(&mut self, live: &PixBuf, f: impl FnOnce(&mut RulerLayer) -> R) -> R {
        let hidden = || (0..self.list.len()).rev().find(|k| self.list[*k].rulers.is_some() && !self.hidden_by_folder(*k));
        let k = match self.ruler_target().or_else(hidden) {
            Some(k) => k,
            None => self.add_ruler_layer(live, RulerLayer::default()),
        };
        self.list[k].shown = true;
        f(self.list[k].rulers.get_or_insert_default())
    }
    /// Puts a ruler layer at the top of the list, outside any folder, and returns its place. The current layer
    /// stays current.
    pub fn add_ruler_layer(&mut self, live: &PixBuf, r: RulerLayer) -> usize {
        self.next += 1;
        // The first name no layer has, so History's "Rulers of ..." always names one layer.
        let free = |n: &String| !self.list.iter().any(|l| l.name == *n);
        let name = std::iter::once("Rulers".to_string()).chain((2..).map(|i| format!("Rulers {i}"))).find(free).unwrap_or_default();
        let mut layer = Layer::plain(self.next, name);
        // Clear pixels, like any layer: the live buffer takes them if the layer is made current.
        layer.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        layer.rulers = Some(r);
        self.list.push(layer);
        self.list.len() - 1
    }
    /// The ruler layers in saved layer data (`save_with`'s meta), for a canvas whose layers can't be kept because its
    /// picture was changed elsewhere: they add nothing to the picture, so they stay.
    pub fn saved_rulers(meta: &serde_json::Value) -> Vec<RulerLayer> {
        meta["layers"].as_array().into_iter().flatten().filter_map(|m| RulerLayer::from_json(&m["rulers"])).collect()
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/rulers/tests.rs"]
mod tests;
