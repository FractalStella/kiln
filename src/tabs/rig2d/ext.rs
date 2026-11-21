//! Document extension data for Liquid layers, runtime masks and tiled fills, plus the hooks the compositor path uses (draw list, exports, undo).
use super::liquid::{self, Liquid};
use super::masks::{self, Follow, MaskDef};
use crate::doc::*;
use crate::gpu::{procs, GpuMask, Gpu, LayerGeo};
use crate::model::Blend;
use crate::rig::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{atomic::{AtomicBool, Ordering}, Arc}};

/// A tiled-texture fill layer (rendered into the layer's own texture by the GPU; `target` = the layer it is clipped to, if any).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Fill { pub tex: u32, pub target: Option<usize>, pub scale: f32, pub rot: f32, pub off: [f32; 2], pub opacity: f32, pub tint: [f32; 3] }
impl Fill { pub fn new(tex: u32, target: Option<usize>) -> Self { Fill { tex, target, scale: 1.0, rot: 0.0, off: [0.0; 2], opacity: 1.0, tint: [1.0; 3] } } }

/// The last export (format, file or folder, engine), done again after every save while `on_save` (see exportui.rs).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportTo { pub kind: u8, pub dest: String, pub unity: bool, pub on_save: bool }

#[derive(Default, Serialize, Deserialize)]
pub struct Ext {
    #[serde(default)] pub export_to: Option<ExportTo>,
    #[serde(default)] pub liquids: HashMap<usize, Liquid>,
    #[serde(default)] pub masks: Vec<MaskDef>,
    #[serde(default)] pub fills: HashMap<usize, Fill>,
    /// Switch folders and drive controls (see rig/drive.rs)
    #[serde(default)] pub rigx: crate::rig::drive::RigX,
    /// Locked layers / groups (cannot be picked, box-selected or moved on the canvas) and locked bones; sorted sets keep the undo snapshots stable.
    #[serde(default)] pub locked: std::collections::BTreeSet<usize>,
    /// Deform groups: groups whose layers share one bone binding (see multi.rs)
    #[serde(default)] pub deform: std::collections::BTreeSet<usize>,
    #[serde(default)] pub locked_bones: std::collections::BTreeSet<u32>,
    /// Spline bend deformers (+ portals), see bend.rs
    #[serde(default)] pub bends: Vec<super::bend::Bend>,
    /// Text / speech-bubble layers (rasterised into the layer; kept so they stay editable), see text.rs
    /// The whole-picture view filter (an effect layer kept on top), see fx_layers::set_filter
    #[serde(default)] pub filter_layer: Option<usize>,
    #[serde(default)] pub texts: std::collections::BTreeMap<usize, super::text::TextDef>,
    /// Group compositing (isolation + blend mode); BTreeMap keeps undo snapshots stable. Missing = flat Normal.
    #[serde(default)] pub groups: std::collections::BTreeMap<usize, crate::model::GroupProps>,
    /// Layer-to-bone attachments, global wind / gravity and cameras (see rig/scene.rs)
    #[serde(default)] pub scene: crate::rig::scene::Scene,
    /// Live link to the .clip / .psd the rig was opened from (see sync.rs) and each imported node's path in that file
    #[serde(default)] pub source: Option<super::sync::Source>,
    #[serde(default)] pub src_keys: std::collections::BTreeMap<usize, String>,
    /// paths in the source file that are not wanted in the rig (left out when it was linked): sync never adds them
    #[serde(default)] pub src_skip: std::collections::BTreeSet<String>,
    /// Editor-only: draw liquids at this time regardless of the playhead (SETUP-mode preview).
    #[serde(skip)] pub preview_t: Option<f32>,
    /// Editor-only: set while ghost (onion) lists are built so they do not overwrite the live liquid textures.
    #[serde(skip)] pub frozen: AtomicBool,
    /// Editor-only: the `TextDef` each text layer's pixels were last rasterised from (undo / load re-rasterise the ones that differ).
    #[serde(skip)] pub text_drawn: HashMap<usize, super::text::TextDef>,
}
impl Ext {
    #[cfg(test)] pub fn is_empty(&self) -> bool { self.liquids.is_empty() && self.masks.is_empty() }
    pub fn next_mask_id(&self) -> u32 { self.masks.iter().map(|m| m.id).max().unwrap_or(0) + 1 }
    pub fn masks_of(&self, node: usize) -> impl Iterator<Item = &MaskDef> { self.masks.iter().filter(move |m| m.target == node) }
    /// Time the liquid is drawn at: preview override, else the playhead while effects are live, else a developed still.
    pub fn liquid_time(&self, lq: &Liquid, with_fx: bool, t: f32) -> f32 { self.preview_t.unwrap_or(if with_fx { t } else { lq.settled_t() }) }
    /// Render a liquid layer's texture for this frame (GPU only; cost is the primitive count).
    pub fn prepare_liquid(&self, l: &LayerData, id: usize, with_fx: bool, t: f32) {
        let Some(lq) = self.liquids.get(&id) else { return }; if self.frozen.load(Ordering::Relaxed) { return; }
        let Some(p) = procs::get() else { return }; if !procs::is_target(&l.color) { return; }
        render_liquid(p, &l.color, lq, self.liquid_time(lq, with_fx, t));
    }
    /// Rasterise the layer's mask chain (ancestor groups first) for this frame; masks live in target pixels.
    pub fn rt_masks(&self, doc: &Doc, id: usize, pose: &Pose, to_px: &dyn Fn(V2) -> V2, positions: &[[f32; 2]]) -> Vec<Arc<GpuMask>> {
        if self.masks.is_empty() || positions.is_empty() { return vec![]; }
        let defs = self.chain_defs(doc, id); if defs.is_empty() { return vec![]; }
        let Some(p) = procs::get() else { return vec![] };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in positions { x0 = x0.min(q[0]); y0 = y0.min(q[1]); x1 = x1.max(q[0]); y1 = y1.max(q[1]); }
        let (ox, oy) = ((x0.floor() - 1.0).max(-4096.0), (y0.floor() - 1.0).max(-4096.0));
        let (w, h) = (((x1.ceil() + 1.0).min(8192.0) - ox).max(1.0) as u32, ((y1.ceil() + 1.0).min(8192.0) - oy).max(1.0) as u32);
        let (shapes, init) = masks::pack(&defs, pose, to_px, [ox, oy]); if shapes.is_empty() { return vec![]; }
        let tex = procs::target(&p.g, w, h, eframe::wgpu::TextureFormat::R8Unorm); p.render_mask(&tex, &shapes);
        vec![Arc::new(GpuMask { tex, x: ox as i32, y: oy as i32, init })]
    }
    pub fn chain_defs(&self, doc: &Doc, id: usize) -> Vec<&MaskDef> {
        let mut chain = vec![id]; let mut p = doc.nodes[id].parent; while let Some(x) = p { chain.push(x); p = doc.nodes[x].parent; if chain.len() > 64 { break; } }
        chain.reverse(); chain.iter().flat_map(|n| self.masks.iter().filter(move |m| m.target == *n && m.enabled)).collect()
    }
}
pub fn render_liquid(p: &procs::Procs, tex: &crate::gpu::GpuTex, lq: &Liquid, t: f32) { crate::gpu::liq2::draw(&p.g, tex, lq, t); }

fn node_animated(doc: &Doc, mut id: Option<usize>) -> bool {
    while let Some(n) = id { if doc.anims.iter().any(|a| a.nodes.get(&n).is_some_and(|t| t.animates_trs())) { return true; } id = doc.nodes[n].parent; } false
}
impl Doc {
    /// The deform group (see multi.rs) that layer / group `id` belongs to: its nearest ancestor that is one.
    #[cfg(test)] pub fn deform_group_of(&self, id: usize) -> Option<usize> {
        let mut p = self.nodes.get(id)?.parent; let mut n = 0; while let Some(x) = p { if self.ext.deform.contains(&x) { return Some(x); } p = self.nodes.get(x)?.parent; n += 1; if n > 64 { break; } } None
    }
    /// Keep every deform group skinned to ONE bone set: the union of the (still existing) bones its layers use, plus `added` when that new
    /// bone belongs to the group (the group had no bones yet, its parent bone is in the set, or it lies over the group's layers). Layers not
    /// skinned to exactly that set (new members, layers that lost a deleted bone, unbound ones) are re-skinned with automatic weights (`sharp`);
    /// the others keep their weights. Call it after bones are added / deleted and after layers are moved into a group. Returns the groups touched.
    pub fn reskin_deform_groups(&mut self, added: Option<u32>, sharp: f32) -> usize {
        let groups: Vec<usize> = self.ext.deform.iter().copied().filter(|g| *g < self.nodes.len() && matches!(self.nodes[*g].kind, Kind::Group { .. }) && self.is_live(*g)).collect(); let mut n = 0;
        for g in groups {
            let mut layers = vec![]; let mut st = vec![g]; while let Some(x) = st.pop() { match &self.nodes[x].kind { Kind::Group { children } => st.extend(children.iter().copied()), Kind::Layer(_) => if !self.fx.is_effect(x) && !self.ext.scene.attach.contains_key(&x) && !self.ext.liquids.contains_key(&x) { layers.push(x) } } }
            if layers.is_empty() { continue; }
            let mut set: Vec<u32> = layers.iter().filter_map(|l| self.layer(*l).and_then(|x| x.bind.as_ref())).flat_map(|b| b.bones.iter().copied()).filter(|b| self.bones.iter().any(|x| x.id == *b)).collect(); set.sort(); set.dedup();
            if let Some(b) = added.and_then(|b| self.bones.iter().find(|x| x.id == b)).cloned() { if !set.contains(&b.id) {
                let rest = self.rest_pose(); let (h, t) = rest.bones.get(&b.id).map(|w| (apply(&w.world, 0.0, 0.0), apply(&w.world, b.len, 0.0))).unwrap_or(([0.0; 2], [0.0; 2]));
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for l in &layers { for p in self.to_world(*l, &rest, &self.rest_local(*l)) { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
                let m = ((x1 - x0).max(y1 - y0) * 0.1).max(8.0); let inside = |p: V2| p[0] >= x0 - m && p[0] <= x1 + m && p[1] >= y0 - m && p[1] <= y1 + m;
                if set.is_empty() || b.parent.is_some_and(|p| set.contains(&p)) || inside(h) || inside(t) { set.push(b.id); set.sort(); } } }
            if set.is_empty() { continue; }
            let mut touched = false;
            for l in &layers { let same = self.layer(*l).and_then(|x| x.bind.as_ref()).is_some_and(|b| { let mut v = b.bones.clone(); v.sort(); v == set });
                if !same { self.auto_bind(*l, &set, sharp); touched = true; } }
            if touched { n += 1; }
        }
        n
    }
    /// After loading / undo: liquid and fill layers need render-target textures of the right size.
    pub fn fix_procedural(&mut self, g: &Gpu) {
        for lq in self.ext.liquids.values_mut() { super::liquid2::sanitize(lq); }
        let ids: Vec<usize> = self.ext.liquids.keys().copied().chain(self.ext.fills.keys().copied()).collect();
        for id in ids { if id >= self.nodes.len() { continue; }
            let want = self.ext.liquids.get(&id).map(|l| l.size());
            let Some(l) = self.layer_mut(id) else { continue };
            let (w, h) = want.unwrap_or((l.w, l.h));
            if l.w != w || l.h != h { l.w = w; l.h = h; l.color = procs::rgba_target(g, w, h); l.rebuild_geo(g); }
            else if !procs::is_target(&l.color) { let t = procs::rgba_target(g, l.w, l.h); copy_tex(g, &l.color, &t); l.color = t; }
        }
    }
    /// New liquid layer along `path_world` (world coords). Returns its node id.
    pub fn add_liquid(&mut self, g: &Gpu, parent: Option<usize>, path_world: &[V2], scale: f32) -> usize {
        let rest = self.eval_pose(None, 0.0); let pw = parent.map_or(IDENT, |p| rest.nodes[p].world); let ipw = inv(&pw);
        let local: Vec<V2> = path_world.iter().map(|p| apply(&ipw, p[0], p[1])).collect();
        let mut lq = Liquid::new(local, scale); let c = lq.recenter(); let (w, h) = lq.size();
        let id = self.nodes.len(); let (cols, rows) = (((w as f32 / 200.0).round() as u32).clamp(2, 8), ((h as f32 / 200.0).round() as u32).clamp(2, 8));
        let n = self.ext.liquids.len() + 1;
        let layer = LayerData { w, h, pivot: [0.5, 0.5], src: [0.0, 0.0, w as f32, h as f32], blend: Blend::Normal, tint: [1.0; 3], color: procs::rgba_target(g, w, h), geo: LayerGeo::new(g, cols, rows), masks: vec![], clip: None,
            mesh: Mesh { cols, rows, ..Default::default() }, bind: None, fx: vec![], pick: PickMask { w: (w + 7) / 8, h: (h + 7) / 8, a: liquid::pick_alpha(&lq, w, h) } };
        self.nodes.push(Node { name: format!("Liquid {n}"), parent, hidden: false, xf: Xf { x: c[0], y: c[1], ..Default::default() }, kind: Kind::Layer(layer) });
        match parent { Some(p) => if let Kind::Group { children } = &mut self.nodes[p].kind { children.push(id) }, None => self.roots.push(id) }
        self.ext.liquids.insert(id, lq); self.update_src(id); id
    }
    /// Keep a procedural layer's `src` rect (used by clip / imported-mask lookups) at its rest position in document pixels.
    pub fn update_src(&mut self, id: usize) {
        let rest = self.eval_pose(None, 0.0); let (dw, dh) = (self.width as f32, self.height as f32);
        let Some(l) = self.layer_mut(id) else { return }; let w = rest.nodes[id].world;
        let (w0, h0) = (l.w as f32, l.h as f32); l.src = [dw / 2.0 + w[4] - w0 / 2.0, dh / 2.0 - w[5] - h0 / 2.0, w0, h0];
    }
    /// Re-fit a liquid layer after its parameters or path changed: recentre the path, move the node so nothing shifts on screen, resize the texture.
    pub fn relayout_liquid(&mut self, g: &Gpu, id: usize, pick: bool) {
        let Some(lq) = self.ext.liquids.get_mut(&id) else { return }; let c = lq.recenter(); let (w, h) = lq.size();
        if c[0].abs() > 1e-4 || c[1].abs() > 1e-4 {
            let x = self.nodes[id].xf; let m = trs(0.0, 0.0, x.rot, x.sx, x.sy); let d = [m[0] * c[0] + m[2] * c[1], m[1] * c[0] + m[3] * c[1]];
            self.nodes[id].xf.x += d[0]; self.nodes[id].xf.y += d[1];
            for a in &mut self.anims { if let Some(t) = a.nodes.get_mut(&id) { for k in &mut t.x { k.v += d[0]; } for k in &mut t.y { k.v += d[1]; } } }
        }
        let lq = self.ext.liquids.get(&id).cloned().unwrap();
        if let Some(l) = self.layer_mut(id) {
            if l.w != w || l.h != h { l.w = w; l.h = h; l.color = procs::rgba_target(g, w, h); l.rebuild_geo(g); }
            if pick { l.pick = PickMask { w: (w + 7) / 8, h: (h + 7) / 8, a: liquid::pick_alpha(&lq, w, h) }; }
        }
        self.update_src(id); bump_rev();
    }
    /// Bake the layer's runtime masks (rest pose) into straight-alpha pixels `rgba` (w x h) for the glTF exporter. Returns Some(animated) when masks were applied.
    pub fn bake_masks(&self, g: &Gpu, id: usize, rgba: &mut [u8]) -> Option<bool> {
        let defs = self.ext.chain_defs(self, id); if defs.is_empty() { return None; }
        let p = procs::get()?; let Some(l) = self.layer(id) else { return None };
        let rest = self.eval_pose(None, 0.0); let iw = inv(&rest.nodes[id].world); let b = self.layer_bounds(id);
        let to_px = move |q: V2| { let a = apply(&iw, q[0], q[1]); [a[0] - b.x0, b.y1 - a[1]] };
        let (shapes, _) = masks::pack(&defs, &rest, &to_px, [0.0, 0.0]); if shapes.is_empty() { return None; }
        let tex = procs::target(&p.g, l.w, l.h, eframe::wgpu::TextureFormat::R8Unorm); p.render_mask(&tex, &shapes);
        let a = g.read_tex(&tex, 1); for (px, m) in rgba.chunks_mut(4).zip(a) { px[3] = (px[3] as u32 * m as u32 / 255) as u8; }
        let layer_moves = node_animated(self, Some(id)) || (self.is_bound(id) && self.anims.iter().any(|a| a.bones.values().any(|t| t.animates_trs())));
        let animated = defs.iter().any(|d| match d.follow { Follow::Node(n) if n == id => false, Follow::Node(n) => node_animated(self, Some(n)) || layer_moves, Follow::Bone(bn) => self.anims.iter().any(|a| a.bones.get(&bn).is_some_and(|t| t.animates_trs())) || layer_moves, Follow::None => layer_moves });
        Some(animated)
    }
    /// glTF cannot play procedural layers: render the developed still into their textures before they are read back.
    pub fn bake_liquids_static(&self) { if let Some(p) = procs::get() { for (id, lq) in &self.ext.liquids { if let Some(l) = self.layer(*id) { if procs::is_target(&l.color) { render_liquid(p, &l.color, lq, lq.settled_t()); } } } } }
}
fn copy_tex(g: &Gpu, from: &crate::gpu::GpuTex, to: &crate::gpu::GpuTex) {
    use eframe::wgpu; let mut enc = g.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_texture(from.tex.as_image_copy(), to.tex.as_image_copy(), wgpu::Extent3d { width: from.w.min(to.w), height: from.h.min(to.h), depth_or_array_layers: 1 }); g.queue.submit([enc.finish()]);
}
