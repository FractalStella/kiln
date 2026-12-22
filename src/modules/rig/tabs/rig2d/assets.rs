use super::ext::Fill;
use super::*;
use crate::modules::SharedTex;
use crate::ui::window;

#[derive(Clone, Copy)]
pub struct AssetDrag(pub u32);

impl Rig2d {
    fn shared_tex(&self, id: u32) -> Option<SharedTex> {
        self.ext_ui.shared.iter().find(|t| t.id == id).cloned()
    }
    fn upload_cached(&mut self, t: &SharedTex) -> Option<&GpuTex> {
        let key = (t.id, t.rev);
        if !self.ext_ui.gtex.contains_key(&key) {
            self.ext_ui.gtex.retain(|k, _| k.0 != t.id);
            self.ext_ui.gtex.insert(key, GpuTex::rgba8(&self.gpu, t.w.max(1), t.h.max(1), &t.rgba));
        }
        self.ext_ui.gtex.get(&key)
    }
    pub(super) fn link_new_node(&mut self, id: Id, parent: Option<Id>, after: Option<Id>) {
        let Some(doc) = self.doc.as_mut() else { return };
        let siblings = match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children
                } else {
                    return;
                }
            }
            None => &mut doc.roots,
        };
        match after.and_then(|a| siblings.iter().position(|x| *x == a)) {
            Some(i) => siblings.insert(i + 1, id),
            None => siblings.push(id),
        }
    }
    pub(super) fn blank_layer(&self, name: &str, parent: Option<Id>, xf: Xf, w: u32, h: u32, color: GpuTex, rgba: Option<&[u8]>) -> Node {
        let (cols, rows) = (((w as f32 / 48.0).round() as u32).clamp(2, 12), ((h as f32 / 48.0).round() as u32).clamp(2, 12));
        let pick = match rgba {
            Some(px) => PickMask::from_rgba(w, h, px),
            None => PickMask { w: (w + 7) / 8, h: (h + 7) / 8, a: vec![255; (((w + 7) / 8) * ((h + 7) / 8)) as usize] },
        };
        Node {
            name: name.into(),
            parent,
            hidden: false,
            xf,
            kind: Kind::Layer(LayerData {
                w,
                h,
                pivot: [0.5, 0.5],
                src: [0.0, 0.0, w as f32, h as f32],
                blend: Blend::Normal,
                tint: [1.0; 3],
                color,
                geo: LayerGeo::new(&self.gpu, cols, rows),
                masks: vec![],
                clip: None,
                mesh: Mesh { cols, rows, ..Default::default() },
                bind: None,
                fx: vec![],
                pick,
            }),
        }
    }
    pub fn asset_add_layer(&mut self, t: &SharedTex, at: Option<V2>) {
        if self.doc.is_none() || t.w == 0 || t.h == 0 {
            return;
        }
        let xf = Xf { x: at.map_or(0.0, |a| a[0]), y: at.map_or(0.0, |a| a[1]), ..Default::default() };
        let node = self.blank_layer(&t.name, None, xf, t.w, t.h, GpuTex::rgba8(&self.gpu, t.w, t.h, &t.rgba), Some(&t.rgba));
        let doc = self.doc.as_mut().unwrap();
        let id = doc.nodes.len();
        doc.nodes.push(node);
        doc.roots.push(id);
        doc.update_src(id);
        self.sel = Sel::Node(id);
        self.status = format!("Added '{}' ({}x{}) as a layer", t.name, t.w, t.h);
        self.commit();
    }
    pub fn asset_fill(&mut self, t: &SharedTex, target: Id) {
        let Some(doc) = self.doc.as_ref() else { return };
        let Some(l) = doc.layer(target) else {
            self.status = "Select a layer to fill".into();
            return;
        };
        let (w, h, src, pivot, mesh, bind, fx) = (l.w, l.h, l.src, l.pivot, l.mesh.clone(), l.bind.clone(), l.fx.clone());
        let (parent, xf, name) = (doc.nodes[target].parent, doc.nodes[target].xf, format!("{} fill", doc.nodes[target].name));
        let color = procs::rgba_target(&self.gpu, w, h);
        let mut node = self.blank_layer(&name, parent, xf, w, h, color, None);
        if let Kind::Layer(nl) = &mut node.kind {
            nl.src = src;
            nl.pivot = pivot;
            nl.mesh = mesh;
            nl.bind = bind;
            nl.fx = fx;
            nl.clip = Some(target);
            nl.mesh.keep.clear();
            let g = self.gpu.clone();
            nl.rebuild_geo(&g);
        }
        let doc = self.doc.as_mut().unwrap();
        let id = doc.nodes.len();
        doc.nodes.push(node);
        for a in &mut doc.anims {
            if let Some(tr) = a.nodes.get(&target).cloned() {
                a.nodes.insert(id, tr);
            }
        }
        let mut f = Fill::new(t.id, Some(target));
        f.scale = (doc.height as f32 / 8.0 / t.h.max(1) as f32).max(1.0);
        doc.ext.fills.insert(id, f);
        self.link_new_node(id, parent, Some(target));
        self.refill(id);
        self.sel = Sel::Node(id);
        self.status = format!(
            "Filled '{}' with '{}' (clipped to the layer; tune scale / rotation / offset in the inspector)",
            self.doc.as_ref().unwrap().nodes[target].name,
            t.name
        );
        self.commit();
    }
    pub fn asset_use_as_texture(&mut self, t: &SharedTex, id: Id) {
        let g = self.gpu.clone();
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.layer(id).is_none() || doc.ext.liquids.contains_key(&id) || doc.ext.fills.contains_key(&id) {
            self.status = "Select a normal sprite layer to replace its texture".into();
            return;
        }
        if let Some(l) = doc.layer_mut(id) {
            l.w = t.w;
            l.h = t.h;
            l.color = GpuTex::rgba8(&g, t.w, t.h, &t.rgba);
            l.pick = PickMask::from_rgba(t.w, t.h, &t.rgba);
            let (c, r) = (((t.w as f32 / 48.0).round() as u32).clamp(2, 12), ((t.h as f32 / 48.0).round() as u32).clamp(2, 12));
            l.mesh = Mesh { cols: c, rows: r, tight: false, ..Default::default() };
            l.rebuild_geo(&g);
            l.bind = None;
        }
        for a in &mut doc.anims {
            if let Some(tr) = a.nodes.get_mut(&id) {
                tr.ffd.clear();
            }
        }
        doc.update_src(id);
        bump_rev();
        self.status = format!("Layer now uses '{}' ({}x{}); undo restores the setup but not the old pixels", t.name, t.w, t.h);
        self.commit();
    }
    pub fn asset_tiled_bg(&mut self, t: &SharedTex) {
        let Some(doc) = self.doc.as_ref() else { return };
        let (w, h) = (doc.width, doc.height);
        let node =
            self.blank_layer(&format!("{} background", t.name), None, Xf::default(), w, h, procs::rgba_target(&self.gpu, w, h), None);
        let doc = self.doc.as_mut().unwrap();
        let id = doc.nodes.len();
        doc.nodes.push(node);
        doc.roots.insert(0, id);
        doc.update_src(id);
        let mut f = Fill::new(t.id, None);
        f.scale = (doc.height as f32 / 8.0 / t.h.max(1) as f32).max(1.0);
        doc.ext.fills.insert(id, f);
        self.refill(id);
        self.sel = Sel::Node(id);
        self.status = format!("Tiled background from '{}' added at the bottom", t.name);
        self.commit();
    }
    pub fn refill(&mut self, id: Id) {
        let Some(f) = self.doc.as_ref().and_then(|d| d.ext.fills.get(&id)).cloned() else { return };
        let Some(t) = self.shared_tex(f.tex) else {
            self.status = "The fill's source texture is no longer in the library".into();
            return;
        };
        let Some(p) = procs::get() else { return };
        let g = self.gpu.clone();
        self.upload_cached(&t);
        let Some(src) = self.ext_ui.gtex.get(&(t.id, t.rev)) else { return };
        let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) else { return };
        if !procs::is_target(&l.color) {
            l.color = procs::rgba_target(&g, l.w, l.h);
        }
        p.render_pattern(&l.color, src, f.scale, f.rot, f.off, f.tint, f.opacity);
        self.dirty = true;
    }

    pub(super) fn assets_window(&mut self, ctx: &egui::Context) {
        if !self.ext_ui.assets_open {
            return;
        }
        let mut open = true;
        let sel_layer = if let Sel::Node(i) = self.sel { self.doc.as_ref().and_then(|d| d.layer(i)).map(|_| i) } else { None };
        let mut act: Option<(u8, SharedTex)> = None;
<<<<<<< HEAD
        window::Window::new("Assets").open(&mut open).default_pos(pos2(190.0, 70.0)).default_width(330.0).default_height(420.0).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label("search"); crate::theme::kit::text_edit_singleline(ui, &mut self.ext_ui.assets_q); });
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Textures made in Paint / Generate / Patterns. Drag one onto the canvas to add it as a layer.");
=======
        egui::Window::new("Assets").open(&mut open).default_pos(pos2(190.0, 70.0)).default_width(330.0).default_height(420.0).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label("Search"); crate::theme::kit::text_edit_singleline(ui, &mut self.ext_ui.assets_q); });
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Textures made in Paint. Drag one onto the canvas to add it as a layer.");
>>>>>>> origin/release
            let q = self.ext_ui.assets_q.to_lowercase();
            let list: Vec<SharedTex> = self.ext_ui.shared.iter().filter(|t| q.is_empty() || t.name.to_lowercase().contains(&q)).cloned().collect();
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                if list.is_empty() { ui.weak(if self.ext_ui.shared.is_empty() { "The library is empty - make a texture in Paint." } else { "No match." }); }
                for t in &list {
                    let th = self.thumb(ctx, t); let selected = self.ext_ui.asset_sel == Some(t.id);
                    crate::theme::group().fill(if selected { crate::theme::CONTROL } else { Color32::TRANSPARENT }).show(ui, |ui| { ui.horizontal(|ui| {
                        let r = ui.dnd_drag_source(egui::Id::unique(("asset_drag", t.id)), AssetDrag(t.id), |ui| { ui.add(egui::Image::new((th.id(), vec2(56.0, 56.0 * (th.size()[1] as f32 / th.size()[0].max(1) as f32).clamp(0.2, 2.0)))).sense(egui::Sense::click())) });
                        if r.response.clicked() || r.inner.clicked() { self.ext_ui.asset_sel = Some(t.id); }
                        ui.vertical(|ui| { ui.label(egui::RichText::new(&t.name).strong()); ui.weak(format!("{}x{}", t.w, t.h));
                            ui.horizontal_wrapped(|ui| {
                                if crate::theme::small(ui, "Add as layer").on_hover_text("New sprite layer at the texture's resolution").clicked() { act = Some((0, t.clone())); }
                                if ui.add_enabled(sel_layer.is_some(), crate::theme::kit::Button::new("Fill selected").small()).on_disabled_hover_text("Select a layer first").on_hover_text("Tile it over the selected layer's silhouette (a clipped fill layer with scale / rotation / offset)").clicked() { act = Some((1, t.clone())); }
                                if ui.add_enabled(sel_layer.is_some(), crate::theme::kit::Button::new("Use as texture").small()).on_disabled_hover_text("Select a layer first").on_hover_text("Replace the selected layer's pixels with this texture").clicked() { act = Some((2, t.clone())); }
                                if crate::theme::small(ui, "Tiled background").on_hover_text("A full-document tiled layer at the bottom").clicked() { act = Some((3, t.clone())); }
                            }); });
                    }); });
                }
            });
            ui.separator();
            egui::CollapsingHeader::new("Shaders").default_open(false).show(ui, |ui| {
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Shader assets are not available here yet.");
            });
        });
        if !open {
            self.ext_ui.assets_open = false;
        }
        if let Some((k, t)) = act {
            match (k, sel_layer) {
                (0, _) => self.asset_add_layer(&t, None),
                (1, Some(i)) => self.asset_fill(&t, i),
                (2, Some(i)) => self.asset_use_as_texture(&t, i),
                _ => self.asset_tiled_bg(&t),
            }
            self.dirty = true;
        }
    }
    fn thumb(&mut self, ctx: &egui::Context, t: &SharedTex) -> egui::TextureHandle {
        if let Some((rev, h)) = self.ext_ui.thumbs.get(&t.id) {
            if *rev == t.rev {
                return h.clone();
            }
        }
        let (tw, th) = if t.w >= t.h {
            (64usize, ((64 * t.h as usize) / t.w.max(1) as usize).max(1))
        } else {
            (((64 * t.w as usize) / t.h.max(1) as usize).max(1), 64)
        };
        let mut px = Vec::with_capacity(tw * th * 4);
        for y in 0..th {
            for x in 0..tw {
                let (sx, sy) = ((x * t.w as usize / tw).min(t.w as usize - 1), (y * t.h as usize / th).min(t.h as usize - 1));
                let i = (sy * t.w as usize + sx) * 4;
                let a = t.rgba[i + 3] as u32;
                let chk = if (x / 8 + y / 8) % 2 == 0 { 70 } else { 100 };
                for c in 0..3 {
                    px.push(((t.rgba[i + c] as u32 * a + chk * (255 - a)) / 255) as u8);
                }
                px.push(255);
            }
        }
        let h = crate::ui::texture::upload(ctx, format!("asset{}", t.id), [tw, th], &px, egui::TextureOptions::LINEAR);
        self.ext_ui.thumbs.insert(t.id, (t.rev, h.clone()));
        h
    }
}
