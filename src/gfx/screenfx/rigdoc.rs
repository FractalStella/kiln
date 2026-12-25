use super::{FxPass, FxStack, PassKind};
use crate::gfx::rig2d::rig::{Anim, sample_keys};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct EffectLayer {
    pub stack: FxStack,
    #[serde(default)]
    pub alpha_mask: bool,
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct FxDoc {
    #[serde(default)]
    pub effect_layers: HashMap<usize, EffectLayer>,
    #[serde(default)]
    pub layer_stacks: HashMap<usize, FxStack>,
}
pub fn prefix(node: usize) -> String {
    format!("fx{node}.")
}
/// The layer a name made with `prefix` belongs to, and the rest of the name.
pub fn split_prefix(name: &str) -> Option<(usize, &str)> {
    let (node, rest) = name.strip_prefix("fx")?.split_once('.')?;
    Some((node.parse().ok()?, rest))
}

/// Removes the keys of a layer's effects, which would otherwise drive whatever effects take their places.
pub fn drop_keys(anims: &mut [Anim], node: usize) {
    let prefix = prefix(node);
    for a in anims {
        a.params.retain(|k, _| !k.starts_with(&prefix));
    }
}

pub fn resolve(stack: &FxStack, node: usize, anim: Option<&Anim>, t: f32) -> FxStack {
    match anim {
        Some(a) if !a.params.is_empty() => stack.resolve(&prefix(node), &|n, d| a.params.get(n).map_or(d, |k| sample_keys(k, t, d))),
        _ => stack.clone(),
    }
}
impl FxDoc {
    pub fn is_effect(&self, id: usize) -> bool {
        self.effect_layers.contains_key(&id)
    }
    pub fn any_effect_active(&self, doc: &crate::gfx::rig2d::doc::Doc) -> bool {
        let live = live_nodes(doc);
        self.effect_layers.iter().any(|(id, e)| e.stack.any_active() && live.get(*id).copied().unwrap_or(false) && !doc.nodes[*id].hidden)
    }
    pub fn any_effect(&self, doc: &crate::gfx::rig2d::doc::Doc) -> bool {
        let live = live_nodes(doc);
        self.effect_layers.keys().any(|id| live.get(*id).copied().unwrap_or(false))
            || self.layer_stacks.iter().any(|(id, s)| s.any_active() && live.get(*id).copied().unwrap_or(false))
    }
    /// Whether a visible effect moves by itself, so that the picture has to be drawn again and again.
    pub fn any_moving(&self, doc: &crate::gfx::rig2d::doc::Doc) -> bool {
        let live = live_nodes(doc);
        let mut stacks = self.effect_layers.iter().map(|(id, e)| (id, &e.stack)).chain(&self.layer_stacks);
        stacks.any(|(id, s)| s.any_moving() && live.get(*id).copied().unwrap_or(false) && !doc.nodes[*id].hidden)
    }
    pub fn effect_pass(&self, id: usize, anim: Option<&Anim>, t: f32) -> Option<FxPass> {
        let e = self.effect_layers.get(&id)?;
        if !e.stack.any_active() {
            return None;
        }
        Some(FxPass {
            stack: resolve(&e.stack, id, anim, t).active_only(),
            time: super::clock(t),
            kind: PassKind::Adjust { alpha_mask: e.alpha_mask },
        })
    }
    pub fn layer_pass(&self, id: usize, anim: Option<&Anim>, t: f32) -> Option<FxPass> {
        let s = self.layer_stacks.get(&id)?;
        if !s.any_active() {
            return None;
        }
        Some(FxPass { stack: resolve(s, id, anim, t).active_only(), time: super::clock(t), kind: PassKind::Layer })
    }
    pub fn animated(anim: Option<&Anim>, id: usize, uid: u32, key: &str) -> bool {
        anim.is_some_and(|a| a.params.get(&FxStack::anim_name(&prefix(id), uid, key)).is_some_and(|k| !k.is_empty()))
    }
}

pub fn live_nodes(doc: &crate::gfx::rig2d::doc::Doc) -> Vec<bool> {
    let mut live = vec![false; doc.nodes.len()];
    let mut st: Vec<usize> = doc.roots.clone();
    while let Some(i) = st.pop() {
        if i < live.len() && !live[i] {
            live[i] = true;
            st.extend_from_slice(doc.children(i));
        }
    }
    live
}
