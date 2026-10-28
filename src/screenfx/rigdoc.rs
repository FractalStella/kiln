//! Rig 2D side tables for Screen FX: effect layers (adjustment layers living in the layer tree as 1x1 transparent layers) and per-layer shader stacks.
//! Everything is serde-default so old projects load; animated parameters live in `Anim::params`.
use super::{FxPass, FxStack, PassKind};
use crate::rig::{sample_keys, Anim};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct EffectLayer { pub stack: FxStack, #[serde(default)] pub alpha_mask: bool }
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct FxDoc {
    #[serde(default)] pub effect_layers: HashMap<usize, EffectLayer>,
    #[serde(default)] pub layer_stacks: HashMap<usize, FxStack>,
}
pub fn prefix(node: usize) -> String { format!("fx{node}.") }

/// Resolve animated values of `stack` (belonging to `node`) at time `t`.
pub fn resolve(stack: &FxStack, node: usize, anim: Option<&Anim>, t: f32) -> FxStack {
    match anim { Some(a) if !a.params.is_empty() => stack.resolve(&prefix(node), &|n, d| a.params.get(n).map_or(d, |k| sample_keys(k, t, d))), _ => stack.clone() }
}
impl FxDoc {
    pub fn is_effect(&self, id: usize) -> bool { self.effect_layers.contains_key(&id) }
    /// Are there effect layers that would change the picture (used by exporters to keep the frame stable)?
    pub fn any_effect_active(&self, doc: &crate::doc::Doc) -> bool { let live = live_nodes(doc); self.effect_layers.iter().any(|(id, e)| e.stack.any_active() && live.get(*id).copied().unwrap_or(false) && !doc.nodes[*id].hidden) }
    pub fn any_effect(&self, doc: &crate::doc::Doc) -> bool { let live = live_nodes(doc); self.effect_layers.keys().any(|id| live.get(*id).copied().unwrap_or(false)) || self.layer_stacks.iter().any(|(id, s)| s.any_active() && live.get(*id).copied().unwrap_or(false)) }
    pub fn effect_pass(&self, id: usize, anim: Option<&Anim>, t: f32) -> Option<FxPass> {
        let e = self.effect_layers.get(&id)?; if !e.stack.any_active() { return None; }
        Some(FxPass { stack: resolve(&e.stack, id, anim, t).active_only(), time: super::clock(t), kind: PassKind::Adjust { alpha_mask: e.alpha_mask } })
    }
    pub fn layer_pass(&self, id: usize, anim: Option<&Anim>, t: f32) -> Option<FxPass> {
        let s = self.layer_stacks.get(&id)?; if !s.any_active() { return None; }
        Some(FxPass { stack: resolve(s, id, anim, t).active_only(), time: super::clock(t), kind: PassKind::Layer })
    }
    /// Names of every animatable parameter key present on `anim` for node `id` (for UI markers).
    pub fn animated(anim: Option<&Anim>, id: usize, uid: u32, key: &str) -> bool { anim.is_some_and(|a| a.params.get(&FxStack::anim_name(&prefix(id), uid, key)).is_some_and(|k| !k.is_empty())) }
}

/// Nodes reachable from the roots (deleted nodes stay in `Doc::nodes`).
pub fn live_nodes(doc: &crate::doc::Doc) -> Vec<bool> {
    let mut live = vec![false; doc.nodes.len()]; let mut st: Vec<usize> = doc.roots.clone();
    while let Some(i) = st.pop() { if i < live.len() && !live[i] { live[i] = true; st.extend_from_slice(doc.children(i)); } }
    live
}
