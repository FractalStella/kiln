//! Multi-selection tooling: deform groups (meshes that share one bone binding), layer merging (rasterise to one layer), bulk bind targets and bound-layer helpers for the lists.
use super::{selection::top_level, *};
use crate::theme;

impl Rig2d {
    /// Every plain layer under the given nodes (groups contribute their layers; effect layers are skipped), each once.
    pub(super) fn layers_under(&self, nodes: &[Id]) -> Vec<Id> {
        let Some(doc) = &self.doc else { return vec![] }; let mut out: Vec<Id> = vec![]; let mut stack: Vec<Id> = nodes.to_vec();
        while let Some(i) = stack.pop() { if i >= doc.nodes.len() { continue; } match &doc.nodes[i].kind { Kind::Layer(_) => if !out.contains(&i) && !doc.fx.is_effect(i) { out.push(i) }, Kind::Group { children } => stack.extend(children.iter().copied()) } }
        out.sort(); out
    }
    /// Layers a bind / unbind action applies to: the whole selection when `id` is part of it, else just `id`.
    pub(super) fn bind_targets(&self, id: Id) -> Vec<Id> {
        let sn = self.sel_items().0; if sn.len() > 1 && sn.contains(&id) { let l = self.layers_under(&sn); if !l.is_empty() { return l; } } vec![id]
    }
    /// Bone names a layer is skinned to (empty = not bound).
    pub(super) fn bound_bone_names(&self, id: Id) -> Vec<String> {
        let Some(bd) = self.doc.as_ref().and_then(|d| d.layer(id)).and_then(|l| l.bind.as_ref()) else { return vec![] };
        bd.bones.iter().map(|b| self.bone_name(*b)).collect()
    }
    /// Live layers skinned to bone `b`.
    pub(super) fn bound_count(&self, b: u32) -> usize {
        let Some(doc) = &self.doc else { return 0 };
        (0..doc.nodes.len()).filter(|i| doc.layer(*i).is_some_and(|l| l.bind.as_ref().is_some_and(|bd| bd.bones.contains(&b))) && doc.is_live(*i)).count()
    }
    /// Small bone icon for a bound layer; the tooltip names the bones.
    pub(super) fn bound_icon(&self, ui: &mut egui::Ui, id: Id, tint: Color32) {
        let names = self.bound_bone_names(id); if names.is_empty() { return; }
        let (r, resp) = ui.allocate_exact_size(vec2(14.0, 18.0), egui::Sense::hover()); theme::glyph(ui.painter(), "bone", r.center(), tint.gamma_multiply(0.8));
        resp.on_hover_text(format!("Skinned to: {}", names.join(", ")));
    }

    /// Group the selected layers into one deform group: a group whose layers all skin to the same bone set (selected bones, else the bones they already use, else every bone) so they bend together.
    pub(super) fn group_meshes(&mut self) {
        let (nodes, sbones) = self.sel_items(); let layers = self.layers_under(&nodes);
        if nodes.len() < 2 || layers.len() < 2 { self.status = "Group meshes: select two or more layers".into(); return; }
        let sharp = self.sharp; let Some(doc) = self.doc.as_ref() else { return };
        let mut set: Vec<u32> = if !sbones.is_empty() { sbones } else { layers.iter().filter_map(|l| doc.layer(*l).and_then(|x| x.bind.as_ref())).flat_map(|b| b.bones.iter().copied()).collect() };
        if set.is_empty() { set = doc.bones.iter().map(|b| b.id).collect(); } set.sort(); set.dedup();
        self.group_selection();
        let Sel::Node(gid) = self.sel else { return };
        let Some(doc) = self.doc.as_mut() else { return }; doc.ext.deform.insert(gid);
        let mut n = 0; if !set.is_empty() { for l in &layers { if doc.ext.scene.attach.contains_key(l) { continue; } doc.auto_bind(*l, &set, sharp); n += 1; } }
        if let Some(nd) = doc.nodes.get_mut(gid) { nd.name = format!("Deform group {gid}"); }
        self.status = if set.is_empty() { format!("Deform group of {} layers (no bones yet: bind the group once bones exist)", layers.len()) } else { format!("Deform group: {n} layers share a binding to {} bone(s)", set.len()) };
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }
    /// Keep deform groups bound after the skeleton changes: a new bone joins every group it belongs to (the group had no bones yet,
    /// its parent is already in the group's set, or it lies over the group's layers) and the group is re-skinned; groups whose bones
    /// were deleted re-skin to what is left.
    pub(super) fn refresh_deform_groups(&mut self, added: Option<u32>) -> usize {
        let sharp = self.sharp; let groups: Vec<Id> = self.doc.as_ref().map(|d| d.ext.deform.iter().copied().collect()).unwrap_or_default(); let mut n = 0;
        for g in groups {
            if !self.is_deform_group(g) { continue; }
            let layers: Vec<Id> = { let d = self.doc.as_ref().unwrap(); self.layers_under(&[g]).into_iter().filter(|l| !d.ext.scene.attach.contains_key(l)).collect() }; if layers.is_empty() { continue; }
            let Some(doc) = self.doc.as_mut() else { return n };
            let mut set: Vec<u32> = layers.iter().filter_map(|l| doc.layer(*l).and_then(|x| x.bind.as_ref())).flat_map(|b| b.bones.iter().copied()).filter(|b| doc.bones.iter().any(|x| x.id == *b)).collect(); set.sort(); set.dedup();
            let unbound = layers.iter().any(|l| doc.layer(*l).is_none_or(|x| x.bind.is_none()));
            let mut join = false;
            if let Some(b) = added.and_then(|b| doc.bones.iter().find(|x| x.id == b)) {
                let rest = doc.eval_pose(None, 0.0);
                let (h, t) = rest.bones.get(&b.id).map(|w| (apply(&w.world, 0.0, 0.0), apply(&w.world, b.len, 0.0))).unwrap_or(([0.0; 2], [0.0; 2]));
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for l in &layers { for p in doc.to_world(*l, &rest, &doc.rest_local(*l)) { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
                let m = ((x1 - x0).max(y1 - y0) * 0.1).max(8.0); let inside = |p: V2| p[0] >= x0 - m && p[0] <= x1 + m && p[1] >= y0 - m && p[1] <= y1 + m;
                join = set.is_empty() || b.parent.is_some_and(|p| set.contains(&p)) || inside(h) || inside(t);
                if join { set.push(b.id); }
            }
            if set.is_empty() || !(join || unbound) { continue; }
            for l in &layers { doc.auto_bind(*l, &set, sharp); } n += 1;
        }
        n
    }
    pub(super) fn is_deform_group(&self, id: Id) -> bool { self.doc.as_ref().is_some_and(|d| d.ext.deform.contains(&id) && matches!(d.nodes.get(id).map(|n| &n.kind), Some(Kind::Group { .. }))) }
    /// Dissolve a deform group: layers go back to the parent and keep their individual skin weights.
    pub(super) fn ungroup_meshes(&mut self, id: Id) {
        if let Some(d) = self.doc.as_mut() { d.ext.deform.remove(&id); } self.ungroup(id); self.status = "Deform group dissolved (layers keep their weights)".into();
    }

    /// Merge the selected visible layers into one new layer: composited at 1:1 in the current setup pose (blend modes, opacity, masks, skin / mesh deformation) into a single texture.
    pub(super) fn merge_selection(&mut self) {
        let (nodes, _) = self.sel_items(); let order = self.paint_order(); let g = self.gpu.clone();
        let Some(doc) = self.doc.as_ref() else { return };
        let pose = doc.eval_pose(None, 1e-5);
        let mut layers: Vec<Id> = self.layers_under(&nodes).into_iter().filter(|i| !pose.nodes[*i].hidden).collect();
        layers.sort_by_key(|i| order.iter().position(|x| x == i).unwrap_or(usize::MAX));
        if layers.len() < 2 { self.status = "Merge: select two or more visible layers".into(); return; }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for l in &layers { for p in &doc.deform(*l, None, 1e-5, &pose, false).world { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
        if x0 > x1 { self.status = "Merge: nothing to render".into(); return; }
        let (x0, y0, x1, y1) = (x0.floor(), y0.floor(), x1.ceil(), y1.ceil());
        let (w, h) = ((x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32);
        if w > 4096 || h > 4096 { self.status = format!("Merge: result would be {w}x{h}, over the 4096 px limit"); return; }
        // render only the chosen layers (everything else hidden for the moment)
        let mut keep: HashSet<Id> = layers.iter().copied().collect(); for l in &layers { let mut p = doc.nodes[*l].parent; while let Some(x) = p { keep.insert(x); p = doc.nodes[x].parent; } }
        let Some(doc) = self.doc.as_mut() else { return };
        let saved: Vec<bool> = doc.nodes.iter().map(|n| n.hidden).collect(); for (i, n) in doc.nodes.iter_mut().enumerate() { if !keep.contains(&i) { n.hidden = true; } }
        let mut c = Compositor::new(&g); c.resize(w, h);
        let mut px = { let (list, _) = doc.draw_list(None, 1e-5, false, &|p| [p[0] - x0, y1 - p[1]]); c.compose(&list, [0.0; 3], true); c.read_display() };
        for (n, s) in doc.nodes.iter_mut().zip(saved) { n.hidden = s; }
        for p in px.chunks_mut(4) { let al = p[3] as f32 / 255.0; if al > 0.0 { for k in 0..3 { p[k] = ((p[k] as f32 / al).min(255.0)) as u8; } } }   // premultiplied -> straight
        let top = *layers.last().unwrap(); let mut root = top; while let Some(p) = doc.nodes[root].parent { root = p; }
        let name = format!("Merged {}", doc.nodes[top].name);
        let node = self.blank_layer(&name, None, Xf { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0, ..Default::default() }, w, h, GpuTex::rgba8(&g, w, h, &px), Some(&px));
        let doc = self.doc.as_mut().unwrap(); let id = doc.nodes.len(); doc.nodes.push(node); doc.update_src(id);
        self.link_new_node(id, None, Some(root));
        self.set_items(layers.clone(), vec![], None); self.delete_selection();
        self.sel_only(Sel::Node(id)); self.status = format!("Merged {} layers into '{name}' ({w}x{h}); Ctrl+Z undoes", layers.len());
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }
    /// Inspector controls for a layer's soft mesh shading (applies to the layer being inspected only).
    pub(super) fn shade_ui(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut s) = self.doc.as_ref().and_then(|d| d.layer(id)).map(|l| l.mesh.shade) else { return }; let old = s; let mut done = false;
        ui.horizontal(|ui| { let r = ui.checkbox(&mut s.on, "Soft shading").on_hover_text("Smooth lighting across the deformed mesh, derived from a blurred height of the layer's alpha. Rendered by the preview and by every compositor export (PNG / GIF / video / sprite sheet); glTF ignores it."); done |= r.changed(); });
        if s.on {
            let tips = ["How much the light darkens / brightens the surface", "Light direction in degrees (0 = from the right, 90 = from above, 180 = from the left)", "Blur radius of the height field in texels: larger = softer, rounder shading"];
            let r = ui.add(egui::Slider::new(&mut s.strength, 0.0..=1.5).text("strength")).on_hover_text(tips[0]); done |= r.drag_stopped() || r.lost_focus();
            let r = ui.add(egui::Slider::new(&mut s.angle, -180.0..=180.0).text("light °")).on_hover_text(tips[1]); done |= r.drag_stopped() || r.lost_focus();
            let r = ui.add(egui::Slider::new(&mut s.soft, 1.0..=48.0).text("softness px")).on_hover_text(tips[2]); done |= r.drag_stopped() || r.lost_focus();
        }
        if s != old { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.mesh.shade = s; } bump_rev(); self.dirty = true; if done { self.commit(); } }
    }
    /// Right-click menu entries for several selected nodes; `true` when one was used.
    pub(super) fn multi_actions_menu(&mut self, ui: &mut egui::Ui, nodes: &[Id]) -> bool {
        let tops = { let Some(d) = &self.doc else { return false }; top_level(nodes, |i| d.nodes.get(i).and_then(|n| n.parent)) };
        if nodes.len() > 1 && ui.button("Group meshes (deform group)").on_hover_text("Group the selected layers and skin them all to the same bones (the selected bones, else the bones they already use) so they deform together").clicked() { self.group_meshes(); return true; }
        if nodes.len() > 1 && ui.button("Merge layers").on_hover_text("Rasterise the selected layers (blend, opacity, masks, deformation) into one new layer").clicked() { self.merge_selection(); return true; }
        if let [g] = tops[..] { if self.is_deform_group(g) && ui.button("Ungroup deform group").clicked() { self.ungroup_meshes(g); return true; } }
        false
    }
}
