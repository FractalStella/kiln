//! Canvas interaction, overlay and inspector sections of the Spline bend + Portal tooling and of the Liquid source / target handles.
use super::bend::{self, Bend, Curve, Portal};
use super::masks::{MaskDef, MaskMode, Shape};
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum H { Pt(u32, usize), PortalC(u32), PortalR(u32, u8), Liq(Id, usize) }
#[derive(Default)]
pub struct Ui2 { pub drag: Option<H>, pub sel_bend: Option<u32>, pub new_mode: super::liquid2::Mode, pub new_preset: usize }

impl Rig2d {
    fn bends_here(&self) -> Vec<Bend> {
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else { return vec![] };
        doc.ext.bends.iter().filter(|b| Some(b.id) == self.ext_ui.x2.sel_bend || bend::in_subtree(doc, id, b.target) || b.portal.as_ref().and_then(|p| p.body).is_some_and(|x| bend::in_subtree(doc, id, x))).cloned().collect()
    }
    fn jet_here(&self) -> Option<(Id, super::liquid::Liquid)> {
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else { return None };
        doc.ext.liquids.get(&id).filter(|l| l.v2.mode == super::liquid2::Mode::Jet).map(|l| (id, l.clone()))
    }
    fn x2_hit(&self, origin: Pos2, p: Pos2) -> Option<H> {
        let near = |w: V2| (self.w2s(origin, w) - p).length() < 11.0;
        if let Some((id, lq)) = self.jet_here() { let pw = self.pose.as_ref()?.nodes.get(id)?.world; for i in [0, lq.path.len().saturating_sub(1)] { if let Some(q) = lq.path.get(i) { if near(apply(&pw, q[0], q[1])) { return Some(H::Liq(id, i)); } } } }
        for b in self.bends_here() {
            for (i, q) in b.path.iter().enumerate() { if near(*q) { return Some(H::Pt(b.id, i)); } }
            if let Some(pt) = &b.portal { let (s, c) = pt.rot.to_radians().sin_cos();
                if near(pt.c) { return Some(H::PortalC(b.id)); } if near([pt.c[0] + pt.rx * c, pt.c[1] + pt.rx * s]) { return Some(H::PortalR(b.id, 0)); } if near([pt.c[0] - pt.ry * s, pt.c[1] + pt.ry * c]) { return Some(H::PortalR(b.id, 1)); } }
        }
        None
    }
    pub(super) fn x2_interact(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
        if let Some(h) = self.ext_ui.x2.drag {
            if resp.dragged() { if let Some(p) = resp.interact_pointer_pos() { let w = self.s2w(origin, p); self.x2_drag(h, w); } }
            if resp.drag_stopped() { self.ext_ui.x2.drag = None; if let H::Liq(id, _) = h { let g = self.gpu.clone(); if let Some(d) = self.doc.as_mut() { d.relayout_liquid(&g, id, true); } } self.dirty = true; self.refresh_pose(); self.commit(); }
            return true;
        }
        if resp.drag_started() && !ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down()) && !self.space {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) { if let Some(h) = self.x2_hit(origin, p) { self.ext_ui.x2.drag = Some(h); return true; } }
        }
        false
    }
    fn x2_drag(&mut self, h: H, w: V2) {
        match h {
            H::Liq(id, i) => { let Some(l) = self.world_to_local(id, w) else { return }; let g = self.gpu.clone();
                if let Some(doc) = self.doc.as_mut() { if let Some(lq) = doc.ext.liquids.get_mut(&id) { if i < lq.path.len() { lq.path[i] = l; } } doc.relayout_liquid(&g, id, false); } }
            H::Pt(bid, i) => { if let Some(b) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)) { if i < b.path.len() { b.path[i] = w; } } }
            H::PortalC(bid) => { if let Some(p) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)).and_then(|b| b.portal.as_mut()) { p.c = w; } }
            H::PortalR(bid, k) => { if let Some(p) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)).and_then(|b| b.portal.as_mut()) {
                let (dx, dy) = (w[0] - p.c[0], w[1] - p.c[1]);
                if k == 0 { p.rx = dx.hypot(dy).max(4.0); p.rot = dy.atan2(dx).to_degrees(); } else { let (s, c) = p.rot.to_radians().sin_cos(); p.ry = (-dx * s + dy * c).abs().max(4.0); } } }
        }
        if let H::Liq(..) = h {} else { self.sync_bend_masks(); }
        bump_rev(); self.dirty = true; self.refresh_pose();
    }
    /// Keep every portal's "hide beyond the opening" runtime mask in step with its bend.
    pub(super) fn sync_bend_masks(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut next = doc.ext.next_mask_id();
        for i in 0..doc.ext.bends.len() {
            let b = doc.ext.bends[i].clone(); let want = b.portal.as_ref().filter(|p| p.hide).and_then(|_| b.hide_polygon());
            let existing = b.mask_id.filter(|m| doc.ext.masks.iter().any(|x| x.id == *m));
            match (want, existing) {
                (Some(poly), Some(mid)) => { if let Some(m) = doc.ext.masks.iter_mut().find(|m| m.id == mid) { m.shape = Shape::Polygon(poly); m.feather = b.portal.as_ref().map_or(0.0, |p| p.feather); m.target = b.target; m.enabled = b.enabled; } }
                (Some(poly), None) => { let mut m = MaskDef::new(next, b.target, "Portal: hide beyond opening", Shape::Polygon(poly)); m.mode = MaskMode::Subtract; m.feather = b.portal.as_ref().map_or(0.0, |p| p.feather); doc.ext.masks.push(m); doc.ext.bends[i].mask_id = Some(next); next += 1; }
                (None, Some(mid)) => { doc.ext.masks.retain(|m| m.id != mid); doc.ext.bends[i].mask_id = None; }
                (None, None) => {}
            }
        }
    }
    fn subtree_verts(&self, id: Id) -> Vec<V2> {
        let Some(d) = &self.doc else { return vec![] }; let mut out = vec![]; let mut st = vec![id];
        while let Some(n) = st.pop() { st.extend_from_slice(d.children(n)); if let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == n) { out.extend(v.iter().copied()); } }
        out
    }
    /// "Bend + portal" template (or a bare bend path) from the selected object layer / group.
    pub(super) fn bend_template(&mut self, id: Id, portal: bool) {
        let verts = self.subtree_verts(id); if verts.len() < 4 { self.status = "Select a visible layer or group to bend".into(); return; }
        let (o, d, s0, s1) = bend::fit_axis(&verts); let len = (s1 - s0).max(10.0); let nrm = [-d[1], d[0]];
        let half_t = verts.iter().map(|p| ((p[0] - o[0]) * nrm[0] + (p[1] - o[1]) * nrm[1]).abs()).fold(0.0f32, f32::max).max(4.0);
        let at = |a: f32, off: f32| [o[0] + d[0] * (s0 + a) + nrm[0] * off, o[1] + d[1] * (s0 + a) + nrm[1] * off];
        let path = vec![at(0.0, 0.0), at(len * 1.0, 0.0), at(len * 1.9, len * 0.28), at(len * 2.8, len * 0.5)];
        let curve = Curve::new(&path, true); let (pc, _) = curve.at(len * 1.2);
        let body = if portal { self.layer_world.iter().filter(|(i, _)| !bend::in_subtree(self.doc.as_ref().unwrap(), *i, id)).filter(|(_, v)| { let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN); for q in v { x0 = x0.min(q[0]); x1 = x1.max(q[0]); y0 = y0.min(q[1]); y1 = y1.max(q[1]); } pc[0] > x0 && pc[0] < x1 && pc[1] > y0 && pc[1] < y1 }).max_by(|a, b| a.1.len().cmp(&b.1.len()).then(std::cmp::Ordering::Equal)).map(|(i, _)| *i) } else { None };
        let Some(doc) = self.doc.as_mut() else { return };
        let bid = doc.new_id(); let n = doc.ext.bends.len() + 1;
        let mut b = Bend { id: bid, name: format!("Bend path {n}"), target: id, path, origin: o, dir: d, s0, s1, insertion: len, ..Default::default() };
        if portal { b.portal = Some(Portal { c: pc, rx: half_t * 1.5, ry: half_t * 0.6, rot: nrm[1].atan2(nrm[0]).to_degrees(), body, depth_scale: len * 0.5, push_r: half_t * 4.0, push: half_t * 0.35, dimple: half_t * 0.5, ..Default::default() }); b.squeeze = 0.12; b.squeeze_w = half_t * 1.2; b.bulge_w = half_t * 2.0; }
        doc.ext.bends.push(b);
        self.ext_ui.x2.sel_bend = Some(bid); self.sync_bend_masks(); self.auto_subdivide(bid);
        self.status = if portal { "Bend + portal created: drag the path points and the opening handles, set the Insertion depth in the inspector (key it in ANIMATE mode)".into() } else { "Bend path created: drag its points, set the Insertion depth".into() };
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }
    /// Give the bent layers enough grid cells along the long axis (<= 14 px per cell) so they can follow the curve smoothly.
    fn auto_subdivide(&mut self, bid: u32) {
        let g = self.gpu.clone(); let Some(doc) = self.doc.as_ref() else { return }; let Some(b) = doc.ext.bends.iter().find(|b| b.id == bid) else { return };
        let (dir, len) = (b.dir, b.object_len() * (if b.length > 0.0 { 1.0 } else { 1.0 })); let target = b.target;
        let mut ids = vec![]; let mut st = vec![target]; while let Some(n) = st.pop() { st.extend_from_slice(doc.children(n)); if doc.layer(n).is_some() { ids.push(n); } }
        let doc = self.doc.as_mut().unwrap();
        for id in ids {
            let Some(l) = doc.layer(id) else { continue }; if l.mesh.is_contour() || l.bind.is_some() { continue; }
            let (w, h) = (l.w as f32, l.h as f32); let horizontal = dir[0].abs() >= dir[1].abs();
            let cells = ((if horizontal { w } else { h }).min(len.max(w.min(h))) / 14.0).ceil().clamp(2.0, 120.0) as u32;
            let (cols, rows) = if horizontal { (cells, ((h / 48.0).round() as u32).clamp(2, 12)) } else { (((w / 48.0).round() as u32).clamp(2, 12), cells) };
            if l.mesh.cols != cols || l.mesh.rows != rows { doc.set_grid(&g, id, cols, rows); }
        }
    }
    fn key_bend(&mut self, bid: u32, what: &str, v: f32) {
        let Some(_) = self.ensure_anim() else { return }; let t = self.t; let k = bend::key(bid, what);
        if let Some(a) = self.anim_mut() { crate::rig::set_key(a.params.entry(k).or_default(), t, v); }
        bump_rev(); self.dirty = true; self.commit();
    }
    pub(super) fn bend_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let mine = self.bends_here();
        let has_layers = self.doc.as_ref().is_some_and(|d| !self.subtree_verts_cheap(d, id));
        if mine.is_empty() {
            ui.separator(); ui.label(egui::RichText::new("Bend path + Portal").strong().color(accent()));
            if has_layers { ui.horizontal_wrapped(|ui| {
                if ui.button("Bend + portal template").on_hover_text("Sets up a bend path through the selected object (layer or group), an opening (portal) with a hide-beyond mask, and a body layer under it that is pushed / dimpled as the object enters").clicked() { self.bend_template(id, true); }
                if ui.button("Bend path only").clicked() { self.bend_template(id, false); } }); }
            ui.weak("A deformer that makes a long object follow an editable path, with an insertion depth you can key.");
            return;
        }
        let g = self.gpu.clone(); let show = self.show_anim(); let mut del: Option<u32> = None;
        for b0 in mine {
            let mut b = b0.clone(); ui.separator();
            ui.horizontal(|ui| { ui.label(egui::RichText::new(&b.name).strong().color(accent())); ui.checkbox(&mut b.enabled, "on"); if ui.small_button("delete").clicked() { del = Some(b.id); } });
            let (mut moved, mut done) = (false, false); let plen = b.path_len(); let max_ins = plen + b.object_len() * 1.5;
            macro_rules! sl { ($f:expr, $r:expr, $t:expr) => {{ let r = ui.add(egui::Slider::new(&mut $f, $r).text($t)); moved |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); }}; }
            let keyed = |a: Option<&Anim>, w: &str| a.is_some_and(|a| a.params.get(&bend::key(b0.id, w)).is_some_and(|k| !k.is_empty()));
            let cur = self.cur_anim().cloned(); let mut key_ins = None; let mut key_swell = None; let mut key_pts = false;
            ui.horizontal(|ui| { let st = b.state(if show { cur.as_ref() } else { None }, self.t); let mut v = st.insertion - b.pulse_amp * (std::f32::consts::TAU * b.pulse_hz * self.t).sin();
                let r = ui.add(egui::Slider::new(&mut v, 0.0..=max_ins).text("insertion depth px")); if r.changed() { if show { key_ins = Some(v); } else { b.insertion = v; moved = true; } } if r.drag_stopped() { done = true; }
                if ui.small_button(if keyed(cur.as_ref(), "insertion") { "◆" } else { "◇" }).on_hover_text("Key the insertion depth at the playhead").clicked() { key_ins = Some(v); } });
            ui.horizontal(|ui| { let mut v = b.bulge; let r = ui.add(egui::Slider::new(&mut v, -0.8..=2.0).text("swelling")); if r.changed() { if show { key_swell = Some(v); } else { b.bulge = v; moved = true; } } if r.drag_stopped() { done = true; }
                if ui.small_button(if keyed(cur.as_ref(), "swell") { "◆" } else { "◇" }).clicked() { key_swell = Some(v); } });
            sl!(b.bulge_w, 5.0..=300.0, "swelling width"); sl!(b.bulge_pos, -200.0..=max_ins, "swelling position"); sl!(b.bulge_speed, -600.0..=600.0, "swelling travel px/s");
            sl!(b.pulse_amp, 0.0..=120.0, "speed pulse amplitude"); sl!(b.pulse_hz, 0.0..=6.0, "speed pulse Hz");
            let ol3 = b.object_len() * 3.0; sl!(b.length, 0.0..=ol3, "length on path px (0 = own)"); sl!(b.preserve, 0.0..=1.0, "keep volume"); sl!(b.twist, -720.0..=720.0, "twist deg / 100px"); sl!(b.squeeze, 0.0..=0.9, "squeeze at portal"); sl!(b.squeeze_w, 5.0..=300.0, "squeeze width");
            ui.horizontal_wrapped(|ui| { moved |= ui.checkbox(&mut b.smooth, "smooth path").changed(); moved |= ui.checkbox(&mut b.flip, "flip tip end").changed();
                if ui.button("auto-subdivide").on_hover_text("Give the bent layers enough grid cells along their axis (<= 14 px)").clicked() { self.auto_subdivide(b.id); self.dirty = true; self.commit(); }
                if ui.button("key path").on_hover_text("Key all control points at the playhead (ANIMATE mode)").clicked() { key_pts = true; }
                if ui.button("+ point").clicked() { let l = *b.path.last().unwrap(); let p = b.path[b.path.len() - 2]; b.path.push([l[0] + (l[0] - p[0]), l[1] + (l[1] - p[1])]); moved = true; done = true; }
                if b.path.len() > 2 && ui.button("- point").clicked() { b.path.pop(); moved = true; done = true; } });
            // portal
            let mut rm_portal = false;
            if let Some(mut p) = b.portal.take() {
                ui.label(egui::RichText::new("Portal (opening)").strong());
                macro_rules! sp { ($f:expr, $r:expr, $t:expr) => {{ let r = ui.add(egui::Slider::new(&mut $f, $r).text($t)); moved |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); }}; }
                moved |= ui.checkbox(&mut p.hide, "hide object beyond the opening").changed();
                sp!(p.feather, 0.0..=80.0, "edge feather"); sp!(p.rx, 4.0..=600.0, "width"); sp!(p.ry, 4.0..=600.0, "depth"); sp!(p.rot, -180.0..=180.0, "rotation");
                let others: Vec<(Id, String)> = self.doc.as_ref().unwrap().nodes.iter().enumerate().filter(|(i, _)| self.doc.as_ref().is_some_and(|d| (d.roots.contains(i) || d.nodes[*i].parent.is_some()) && !bend::in_subtree(d, *i, b.target))).map(|(i, n)| (i, n.name.clone())).collect();
                ui.horizontal(|ui| { ui.label("body layer"); egui::ComboBox::from_id_salt(("bodyl", b.id)).selected_text(p.body.and_then(|x| others.iter().find(|o| o.0 == x)).map_or("none".to_string(), |o| o.1.clone())).show_ui(ui, |ui| {
                    if ui.selectable_label(p.body.is_none(), "none").clicked() { p.body = None; moved = true; done = true; } for (i, n) in &others { if ui.selectable_label(p.body == Some(*i), n).clicked() { p.body = Some(*i); moved = true; done = true; } } }); });
                sp!(p.push, -80.0..=120.0, "body push (stretch)"); sp!(p.dimple, -120.0..=120.0, "body dimple (pull in)"); sp!(p.push_r, 10.0..=800.0, "body falloff radius"); sp!(p.ripple, 0.0..=40.0, "ripple"); sp!(p.ripple_freq, 0.01..=0.6, "ripple frequency"); sp!(p.depth_scale, 10.0..=800.0, "full effect at depth px");
                if ui.small_button("remove portal").clicked() { rm_portal = true; }
                b.portal = Some(p);
            } else if ui.button("+ add portal").clicked() { let curve = Curve::new(&b.path, b.smooth); let (pc, tg) = curve.at(b.object_len() * 1.2); b.portal = Some(Portal { c: pc, rot: (tg[0]).atan2(-tg[1]).to_degrees(), ..Default::default() }); moved = true; done = true; }
            if rm_portal { b.portal = None; moved = true; done = true; }
            if b != b0 { if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|x| x.id == b.id)) { *x = b.clone(); } self.sync_bend_masks(); bump_rev(); self.dirty = true; self.refresh_pose(); }
            if let Some(v) = key_ins { self.key_bend(b.id, "insertion", v); } if let Some(v) = key_swell { self.key_bend(b.id, "swell", v); }
            if key_pts { for (i, p) in b.path.clone().iter().enumerate() { self.key_bend(b.id, &format!("p{i}x"), p[0]); self.key_bend(b.id, &format!("p{i}y"), p[1]); } }
            if done || moved && false { self.commit(); }
        }
        let _ = g;
        if let Some(bid) = del { if let Some(d) = self.doc.as_mut() { if let Some(m) = d.ext.bends.iter().find(|b| b.id == bid).and_then(|b| b.mask_id) { d.ext.masks.retain(|x| x.id != m); } d.ext.bends.retain(|b| b.id != bid); } self.ext_ui.x2.sel_bend = None; bump_rev(); self.dirty = true; self.commit(); }
    }
    fn subtree_verts_cheap(&self, d: &Doc, id: Id) -> bool { let mut st = vec![id]; while let Some(n) = st.pop() { st.extend_from_slice(d.children(n)); if d.layer(n).is_some() { return false; } } true }
    pub(super) fn x2_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        let s = |q: V2| self.w2s(origin, q); let col = Color32::from_rgb(120, 230, 160); let pc = Color32::from_rgb(255, 120, 200);
        for b in self.bends_here() {
            let st = b.state(if self.show_anim() { self.cur_anim() } else { None }, self.t); let curve = Curve::new(&st.path, b.smooth);
            let n = 80; let pts: Vec<Pos2> = (0..=n).map(|i| s(curve.at(curve.len() * i as f32 / n as f32).0)).collect(); painter.add(egui::Shape::line(pts, Stroke::new(2.0, col)));
            let tip = s(curve.at(st.insertion).0); painter.circle_stroke(tip, 7.0, Stroke::new(2.0, Color32::WHITE));
            for q in &st.path { let r = Rect::from_center_size(s(*q), vec2(10.0, 10.0)); painter.rect_filled(r, 0.0, col); painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle); }
            if let Some(p) = &b.portal { let poly = super::masks::ellipse_poly(p.c, p.rx, p.ry, p.rot, 48); painter.add(egui::Shape::closed_line(poly.iter().map(|q| s(*q)).collect(), Stroke::new(2.0, pc)));
                let (sn, c) = p.rot.to_radians().sin_cos(); for q in [p.c, [p.c[0] + p.rx * c, p.c[1] + p.rx * sn], [p.c[0] - p.ry * sn, p.c[1] + p.ry * c]] { painter.circle_filled(s(q), 5.5, pc); painter.circle_stroke(s(q), 5.5, Stroke::new(1.0, Color32::BLACK)); } }
        }
        if let Some((id, lq)) = self.jet_here() { if let Some(pw) = self.pose.as_ref().and_then(|p| p.nodes.get(id)).map(|n| n.world) {
            let arc: Vec<Pos2> = super::liquid2::arc_points(&lq, 40).iter().map(|q| s(apply(&pw, q[0], q[1]))).collect(); painter.add(egui::Shape::line(arc, Stroke::new(1.5, Color32::from_rgb(90, 200, 255))));
            for (i, name, c) in [(0, "SOURCE", Color32::from_rgb(110, 230, 120)), (lq.path.len() - 1, "TARGET", Color32::from_rgb(255, 100, 90))] { let q = s(apply(&pw, lq.path[i][0], lq.path[i][1])); painter.circle_filled(q, 7.0, c); painter.circle_stroke(q, 7.0, Stroke::new(1.0, Color32::BLACK)); painter.text(q + vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, name, egui::FontId::proportional(11.0), c); } } }
    }
}
