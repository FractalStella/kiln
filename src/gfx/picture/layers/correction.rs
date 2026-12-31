//! Correction layers (QA-0279): a layer without paint that recolours what is under it (levels, curves, hue...). Its
//! settings stay editable; its opacity, blend mode, mask and clipping say how much of it shows and where.
use super::super::adjust::{self, CORRECTIONS, Kind, Params};
use super::super::buf::PixBuf;
use super::super::ops::Img;
use super::folders::Node;
use super::{BlendSpace, CLEAR, Layer, Stack, Working, decoded, encoded, mix_at};
use crate::gfx::colour_map::Map;
use serde_json::{Value, json};
use std::sync::Arc;

/// What a correction layer does. Made whole and never changed: a new setting is a new one, so the map always fits.
#[derive(Debug)]
pub struct Correction {
    pub kind: Kind,
    /// Only this kind's settings are taken; the others stay as they start.
    pub params: Params,
    map: Map,
    mark: u64,
}

impl PartialEq for Correction {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.params == other.params
    }
}

/// A kind's name in saved files.
fn key(kind: Kind) -> &'static str {
    match kind {
        Kind::Levels => "levels",
        Kind::Curves => "curves",
        Kind::HueSat => "hue",
        Kind::Balance => "balance",
        Kind::HueMix => "hue_mix",
        Kind::SplitTone => "split_tone",
        Kind::GradientMap => "gradient_map",
        Kind::Threshold => "threshold",
        Kind::Posterize => "posterize",
        Kind::Invert => "invert",
        _ => "",
    }
}

impl Correction {
    /// The correction of `kind` with its settings out of `from`; None for a filter that can't be one.
    pub fn new(kind: Kind, from: &Params) -> Option<Arc<Correction>> {
        let mut params = Params::default();
        params.take(kind, from);
        let map = adjust::colour_map(kind, &params)?;
        let mark = crate::auto_export::hash(json_of(kind, &params).to_string().as_bytes());
        Some(Arc::new(Correction { kind, params, map, mark }))
    }
    pub fn map(&self) -> &Map {
        &self.map
    }
    /// Names these settings: the unsaved check and the GPU's copy of the map go by it.
    pub fn mark(&self) -> u64 {
        self.mark
    }
    pub(super) fn json(&self) -> Value {
        json_of(self.kind, &self.params)
    }
    /// A setting that is missing or wrong is as in a new correction; None for a kind this Kiln does not know.
    pub(super) fn from_json(v: &Value) -> Option<Arc<Correction>> {
        let name = v["kind"].as_str()?;
        let kind = CORRECTIONS.into_iter().find(|k| key(*k) == name)?;
        fn read<T: serde::de::DeserializeOwned>(v: &Value, name: &str, unset: T) -> T {
            serde_json::from_value(v[name].clone()).unwrap_or(unset)
        }
        let d = Params::default();
        let params = Params {
            levels: read(v, "levels", d.levels),
            curves: read(v, "curves", d.curves.clone()),
            hsbc: read(v, "hsbc", d.hsbc),
            colorize: read(v, "colorize", d.colorize),
            balance: read(v, "balance", d.balance),
            balance_luma: read(v, "keep_light", d.balance_luma),
            hues: read(v, "hues", d.hues),
            split: read(v, "colours", d.split),
            split_amt: read(v, "strength", d.split_amt),
            gmap: read(v, "stops", d.gmap.clone()),
            threshold: read(v, "level", d.threshold),
            steps: read(v, "steps", d.steps),
            ..d
        };
        Correction::new(kind, &params)
    }
}

fn json_of(kind: Kind, p: &Params) -> Value {
    let mut v = match kind {
        Kind::Levels => json!({ "levels": p.levels }),
        Kind::Curves => json!({ "curves": p.curves }),
        Kind::HueSat => json!({ "hsbc": p.hsbc, "colorize": p.colorize }),
        Kind::Balance => json!({ "balance": p.balance, "keep_light": p.balance_luma }),
        Kind::HueMix => json!({ "hues": p.hues }),
        Kind::SplitTone => json!({ "colours": p.split, "strength": p.split_amt }),
        Kind::GradientMap => json!({ "stops": p.gmap }),
        Kind::Threshold => json!({ "level": p.threshold }),
        Kind::Posterize => json!({ "steps": p.steps }),
        _ => json!({}),
    };
    v["kind"] = key(kind).into();
    v
}

/// `under` with `map` laid over it like an opaque layer of the corrected colours, `cover` (0 to 1) of it. What is clear
/// stays clear. `place` is `mix_at`'s pixel and row width.
pub(super) fn corrected(
    under: Working,
    map: &Map,
    cover: f32,
    (opacity, mode): (f32, u8),
    space: BlendSpace,
    (pixel, width): (usize, usize),
) -> Working {
    let [r, g, b, a] = under;
    if a <= 0.0 || cover <= 0.0 {
        return under;
    }
    let was = encoded(under, space);
    let [tr, tg, tb] = map.at([was[0], was[1], was[2]]);
    let [tr, tg, tb, _] = decoded([tr, tg, tb, 255], space);
    let [r, g, b, _] = mix_at([r, g, b, 1.0], [tr, tg, tb, cover], opacity, mode, pixel, width);
    [r, g, b, a]
}

impl Stack {
    /// A new correction layer over the current one, made current.
    pub fn add_correction(&mut self, live: &mut PixBuf, correction: Arc<Correction>) {
        let name = self.free_name_like(correction.kind.name());
        self.add(live, None, Some(name));
        self.list[self.active].correction = Some(correction);
    }
    /// `name`, or with a number after it when a layer is already called that.
    pub(super) fn free_name_like(&self, name: &str) -> String {
        if !self.has_name(name) {
            return name.to_string();
        }
        crate::util::text::free_name(2, |n| format!("{name} {n}"), |name| self.has_name(name))
    }

    /// What mixes under layer `k`, for `seen_in`: the entries below it in its folder, and when that folder lets its
    /// contents through, those below the folder too.
    fn nodes_under(&self, k: usize) -> Vec<Node> {
        let below = |folder: Option<usize>, k: usize| {
            let mut nodes = match folder {
                Some(f) => self.level_nodes(self.list[f].uid),
                None => self.tree(),
            };
            nodes.truncate(nodes.iter().position(|n| n.index() == k).unwrap_or(0));
            nodes
        };
        let mut up = self.folder_of(k);
        let mut nodes = below(up, k);
        while let Some(f) = up.filter(|&f| self.list[f].passes_through()) {
            up = self.folder_of(f);
            let mut outer = below(up, f);
            outer.push(Node::Folder(f, nodes));
            nodes = outer;
        }
        nodes
    }
    /// The picture under layer `k`, every `step`th pixel both ways: what a correction there works on.
    pub fn picture_under(&self, live: &PixBuf, k: usize, step: usize) -> Img {
        let (nodes, fx, step) = (self.nodes_under(k), self.fx_images(live), step.max(1));
        let (w, h) = (live.w.max(0) as usize, live.h.max(0) as usize);
        let at: Vec<usize> = (0..h).step_by(step).flat_map(|y| (0..w).step_by(step).map(move |x| (y * w + x) * 4)).collect();
        use rayon::prelude::*;
        let d =
            at.par_iter().flat_map_iter(|i| encoded(self.seen_in(&nodes, &self.source(live, &fx), *i, CLEAR, None), self.blend)).collect();
        Img { w: w.div_ceil(step) as i32, h: h.div_ceil(step) as i32, d }
    }
}

impl Layer {
    /// Whether a merge can take it: it has pixels, or changes those of the layers under it. A guide goes nowhere.
    pub fn merges(&self) -> bool {
        (self.has_pixels() || self.correction.is_some()) && !self.guide
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/correction/tests.rs"]
mod tests;
