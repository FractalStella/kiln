//! Extra document hooks for the effects-masking and bend / portal features (kept out of ext.rs to limit churn in shared files).
use super::bend::Curve;
use super::ext::Ext;
use crate::doc::*;
use crate::gpu::{procs, GpuMask};
use crate::rig::*;
use std::sync::Arc;

impl Ext {
    /// Does any bend / portal deform layer `id`?
    pub fn bends_touch(&self, doc: &Doc, id: usize) -> bool { self.bends.iter().any(|b| b.affects_object(doc, id) || b.affects_body(doc, id)) }
    /// Bend the world vertices of layer `id` (object of a bend path) and push the ones of a portal's body layer.
    pub fn apply_bends(&self, doc: &Doc, id: usize, anim: Option<&Anim>, t: f32, pose: &Pose, world: &mut [V2]) {
        for b in &self.bends {
            let (obj, body) = (b.affects_object(doc, id), b.affects_body(doc, id)); if !obj && !body { continue; }
            if b.attract { let Some(lv) = b.live_in(doc, pose) else { continue }; if lv.w <= 0.0 { continue; }
                for q in world.iter_mut() { if body { let o = b.body_attract(&lv, *q, t); q[0] += o[0]; q[1] += o[1]; } if obj { *q = b.map_attract(&lv, *q); } } continue; }
            let st = b.state(anim, t); let curve = Curve::new(&st.path, b.smooth);
            for q in world.iter_mut() { if body { let o = b.body_offset(&curve, &st, *q, t); q[0] += o[0]; q[1] += o[1]; } if obj { *q = b.map(&curve, &st, *q, t); } }
        }
    }
    /// glTF baking works in the layer's local (pre-skin) space: map `v` to the world with the animated pose (node world, or each vertex's
    /// skin matrix for a bound layer), bend it, and map it back with the inverse of the same matrices. `pose` / `rest` are evaluated when not given.
    pub fn bend_local(&self, doc: &Doc, id: usize, anim: Option<&Anim>, t: f32, pose: Option<&Pose>, rest: Option<&Pose>, v: &mut [V2]) {
        if !self.bends_touch(doc, id) { return; }
        let own_p; let pose = match pose { Some(p) => p, None => { own_p = doc.eval_pose(anim, t); &own_p } };
        let own_r; let rest = match rest { Some(r) => r, None => { own_r = doc.eval_pose(None, 0.0); &own_r } };
        let mats = doc.vertex_mats(id, pose, rest); if mats.len() != v.len() { return; }
        let mut w: Vec<V2> = v.iter().zip(&mats).map(|(p, m)| apply(m, p[0], p[1])).collect(); self.apply_bends(doc, id, anim, t, pose, &mut w);
        for ((p, q), m) in v.iter_mut().zip(&w).zip(&mats) { *p = apply(&inv(m), q[0], q[1]); }
    }
    /// Stage-sized runtime mask for an effect layer: its own masks and those of every ancestor group (empty when there are none).
    pub fn rt_masks_stage(&self, doc: &Doc, id: usize, pose: &Pose, to_px: &dyn Fn(V2) -> V2) -> Vec<Arc<GpuMask>> {
        let defs = self.chain_defs(doc, id); if defs.is_empty() { return vec![]; }
        let Some(p) = procs::get() else { return vec![] };
        let (w, h) = (doc.width.max(1), doc.height.max(1));
        let (shapes, init) = super::masks::pack(&defs, pose, to_px, [0.0, 0.0]); if shapes.is_empty() { return vec![]; }
        let tex = procs::target(&p.g, w, h, eframe::wgpu::TextureFormat::R8Unorm); p.render_mask(&tex, &shapes);
        vec![Arc::new(GpuMask { tex, x: 0, y: 0, init })]
    }
}
