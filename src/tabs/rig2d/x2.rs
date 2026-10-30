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
            if b.attract { let Some(lv) = b.live(pose) else { continue }; if lv.w <= 0.0 { continue; }
                for q in world.iter_mut() { if body { let o = b.body_attract(&lv, *q, t); q[0] += o[0]; q[1] += o[1]; } if obj { *q = b.map_attract(&lv, *q); } } continue; }
            let st = b.state(anim, t); let curve = Curve::new(&st.path, b.smooth);
            for q in world.iter_mut() { if body { let o = b.body_offset(&curve, &st, *q, t); q[0] += o[0]; q[1] += o[1]; } if obj { *q = b.map(&curve, &st, *q, t); } }
        }
    }
    /// glTF baking works in the node's local space: bend `v` (local) using the node's rest world matrix `m`.
    pub fn bend_local(&self, doc: &Doc, id: usize, anim: Option<&Anim>, t: f32, m: &Aff, v: &mut [V2]) {
        if !self.bends_touch(doc, id) { return; }
        let pose = doc.eval_pose(anim, t); let mut w: Vec<V2> = v.iter().map(|p| apply(m, p[0], p[1])).collect(); self.apply_bends(doc, id, anim, t, &pose, &mut w);
        let im = inv(m); for (p, q) in v.iter_mut().zip(&w) { *p = apply(&im, q[0], q[1]); }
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
