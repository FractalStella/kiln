// Holes and bends: making one, the mesh it needs, and the mask that hides what is inside.
use super::bend::{self, Bend, Curve, Portal};
use super::masks::{MaskDef, MaskMode, Shape};
use super::*;

impl Rig2d {
    pub(super) fn sync_bend_masks(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut next = doc.ext.next_mask_id();
        for i in 0..doc.ext.bends.len() {
            let b = doc.ext.bends[i].clone();
            let want = b.portal.as_ref().filter(|p| p.hide).and_then(|_| b.hide_polygon());
            let existing = b.mask_id.filter(|m| doc.ext.masks.iter().any(|x| x.id == *m));
            match (want, existing) {
                (Some(poly), Some(mid)) => {
                    if let Some(m) = doc.ext.masks.iter_mut().find(|m| m.id == mid) {
                        m.shape = Shape::Polygon(poly);
                        m.feather = b.portal.as_ref().map_or(0.0, |p| p.feather);
                        m.target = b.target;
                        m.enabled = b.enabled;
                    }
                }
                (Some(poly), None) => {
                    let mut m = MaskDef::new(next, b.target, "Portal: hide beyond opening", Shape::Polygon(poly));
                    m.mode = MaskMode::Subtract;
                    m.feather = b.portal.as_ref().map_or(0.0, |p| p.feather);
                    doc.ext.masks.push(m);
                    doc.ext.bends[i].mask_id = Some(next);
                    next += 1;
                }
                (None, Some(mid)) => {
                    doc.ext.masks.retain(|m| m.id != mid);
                    doc.ext.bends[i].mask_id = None;
                }
                (None, None) => {}
            }
        }
    }
    /// The points of a layer, or of all layers in a group, as they lie on the canvas now.
    pub(super) fn subtree_verts(&self, id: Id) -> Vec<V2> {
        let ids = self.layers_under(&[id]);
        self.layer_world.iter().filter(|(i, _)| ids.contains(i)).flat_map(|(_, v)| v.iter().copied()).collect()
    }
    pub(super) fn bend_template(&mut self, id: Id, portal: bool) {
        let verts = self.subtree_verts(id);
        if verts.len() < 4 {
            self.status = "Select a visible layer or group to bend".into();
            return;
        }
        let (o, d, s0, s1) = bend::fit_axis(&verts);
        let len = (s1 - s0).max(10.0);
        let nrm = [-d[1], d[0]];
        let half_t = verts.iter().map(|p| ((p[0] - o[0]) * nrm[0] + (p[1] - o[1]) * nrm[1]).abs()).fold(0.0f32, f32::max).max(4.0);
        let at = |a: f32, off: f32| [o[0] + d[0] * (s0 + a) + nrm[0] * off, o[1] + d[1] * (s0 + a) + nrm[1] * off];
        let path = vec![at(0.0, 0.0), at(len * 1.0, 0.0), at(len * 1.9, len * 0.28), at(len * 2.8, len * 0.5)];
        let curve = Curve::new(&path, true);
        let (pc, _) = curve.at(len * 1.2);
        let body = if portal {
            self.layer_world
                .iter()
                .filter(|(i, _)| !bend::in_subtree(self.doc.as_ref().unwrap(), *i, id))
                .filter(|(_, v)| {
                    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for q in v {
                        x0 = x0.min(q[0]);
                        x1 = x1.max(q[0]);
                        y0 = y0.min(q[1]);
                        y1 = y1.max(q[1]);
                    }
                    pc[0] > x0 && pc[0] < x1 && pc[1] > y0 && pc[1] < y1
                })
                .max_by(|a, b| a.1.len().cmp(&b.1.len()).then(std::cmp::Ordering::Equal))
                .map(|(i, _)| *i)
        } else {
            None
        };
        let Some(doc) = self.doc.as_mut() else { return };
        let bid = doc.new_id();
        let n = doc.ext.bends.len() + 1;
        let mut b = Bend {
            id: bid,
            name: format!("Bend path {n}"),
            target: id,
            path,
            origin: o,
            dir: d,
            s0,
            s1,
            insertion: len,
            ..Default::default()
        };
        if portal {
            b.portal = Some(Portal {
                c: pc,
                rx: half_t * 1.5,
                ry: half_t * 0.6,
                rot: nrm[1].atan2(nrm[0]).to_degrees(),
                body,
                depth_scale: len * 0.5,
                push_r: half_t * 4.0,
                push: half_t * 0.35,
                dimple: half_t * 0.5,
                ..Default::default()
            });
            b.squeeze = 0.12;
            b.squeeze_w = half_t * 1.2;
            b.bulge_w = half_t * 2.0;
        }
        doc.ext.bends.push(b);
        self.ext_ui.x2.sel_bend = Some(bid);
        self.sync_bend_masks();
        self.auto_subdivide(bid);
        self.status = if portal {
            "Bend + portal created: drag the path points and the opening handles, set the Insertion depth in the inspector (key it in Animate mode)".into()
        } else {
            "Bend path created: drag its points, set the Insertion depth".into()
        };
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn make_hole(&mut self, id: Id, c: V2, rim: Option<V2>) {
        self.refresh_pose();
        let verts = self.opaque_points(id);
        if verts.len() < 4 {
            self.status = "Hole: select a visible layer or group (the thing that goes in)".into();
            return;
        }
        let Some(mt) = self.pose.as_ref().and_then(|ps| ps.nodes.get(id)).map(|n| n.world) else { return };
        let (o, d, s0, s1) = bend::fit_axis(&verts);
        let len = (s1 - s0).max(10.0);
        let nrm = [-d[1], d[0]];
        let thick = verts.iter().map(|p| ((p[0] - o[0]) * nrm[0] + (p[1] - o[1]) * nrm[1]).abs()).fold(0.0f32, f32::max).max(4.0);
        let at = |s: f32| [o[0] + d[0] * s, o[1] + d[1] * s];
        let dist = |a: V2, b: V2| (a[0] - b[0]).hypot(a[1] - b[1]);
        let unit = |v: V2| {
            let l = v[0].hypot(v[1]);
            if l < 1e-4 { None } else { Some([v[0] / l, v[1] / l]) }
        };
        let flip = dist(at(s0), c) < dist(at(s1), c);
        let tip = if flip { at(s0) } else { at(s1) };
        let approach = unit([c[0] - tip[0], c[1] - tip[1]]).unwrap_or(if flip { [-d[0], -d[1]] } else { d });
        let (rx, u) = match rim.and_then(|r| unit([r[0] - c[0], r[1] - c[1]]).map(|u| (dist(r, c), u))) {
            Some(x) => x,
            None => (thick * 1.2, [-approach[1], approach[0]]),
        };
        let mut n = [-u[1], u[0]];
        if n[0] * approach[0] + n[1] * approach[1] < 0.0 {
            n = [-n[0], -n[1]];
        }
        let im = inv(&mt);
        let lo = apply(&im, o[0], o[1]);
        let ldr = {
            let q = apply(&im, o[0] + d[0], o[1] + d[1]);
            [q[0] - lo[0], q[1] - lo[1]]
        };
        let k = ldr[0].hypot(ldr[1]).max(1e-6);
        let anchor = self.pick_stack(c).into_iter().find(|i| !bend::in_subtree(self.doc.as_ref().unwrap(), *i, id));
        let Some(doc) = self.doc.as_mut() else { return };
        let bid = doc.new_id();
        let kk = doc.ext.bends.len() + 1;
        let mut b = Bend {
            id: bid,
            name: format!("Hole {kk}"),
            target: id,
            attract: true,
            origin: o,
            dir: d,
            lo,
            ld: [ldr[0] / k, ldr[1] / k],
            s0: s0 * k,
            s1: s1 * k,
            flip,
            range: len * 0.6,
            fit: 1.0,
            thick,
            ..Default::default()
        };
        b.portal = Some(Portal {
            c,
            rx: rx.max(4.0),
            ry: (rx * 0.35).max(3.0),
            feather: 3.0,
            hide: true,
            body: None,
            anchor,
            depth_scale: len * 0.5,
            push_r: rx * 2.0,
            push: 0.0,
            dimple: 0.0,
            ..Default::default()
        });
        if let Some(ps) = self.pose.as_ref() {
            b.set_hole_in(self.doc.as_ref(), ps, c, n);
        }
        if let Some(doc) = self.doc.as_mut() {
            doc.ext.bends.push(b);
        }
        self.ext_ui.x2.sel_bend = Some(bid);
        self.sync_bend_masks();
        let sharp = self.sharp;
        let (refit, kept) = self.fit_hole_mesh(id, thick, sharp);
        self.tool = Tool::Select;
        let mut notes = String::new();
        if refit > 0 {
            notes.push_str(&crate::pl(format!(" Re-meshed {refit} layer(s) with a tight mesh around their visible pixels so they bend cleanly (their mesh shape was rebuilt{}).", if self.doc.as_ref().is_some_and(|d| d.is_bound(id) || !d.bones.is_empty()) { "; skinned layers were re-weighted automatically" } else { "" })));
        }
        if !kept.is_empty() {
            notes.push_str(&format!(" Kept the mesh of {} (it has deform keys, drive shapes or a hand-edited shape) - if it bends coarsely, give it more mesh detail in Mesh & skin.", kept.join(", ")));
        }
        if let Some(a) = anchor {
            if let Some(n) = self.doc.as_ref().and_then(|d| d.nodes.get(a)) {
                notes
                    .push_str(&format!(" It is attached to '{}' and moves with it, bones included (change it under Attached to).", n.name));
            }
        }
        self.status = format!(
            "Hole made.{notes} Now move / rotate / animate the object: near the hole it bends in and disappears inside. Pink handles move / size the hole (Shift-drag when they sit on the object)."
        );
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn opaque_points(&self, id: Id) -> Vec<V2> {
        let (Some(d), Some(ps)) = (self.doc.as_ref(), self.pose.as_ref()) else { return vec![] };
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        let t = self.pose_t();
        let (mut out, mut all) = (vec![], vec![]);
        let mut st = vec![id];
        while let Some(n) = st.pop() {
            st.extend_from_slice(d.children(n));
            let Some(l) = d.layer(n) else { continue };
            if ps.nodes[n].hidden {
                continue;
            }
            let wv = d.deform(n, anim, t, ps, false).world;
            let (tris, uvs) = (l.tris(), l.uvs());
            let (pw, ph) = (l.pick.w as f32, l.pick.h as f32);
            for tri in tris.chunks_exact(3) {
                let ix = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
                if ix.iter().any(|i| *i >= wv.len() || i * 2 + 1 >= uvs.len()) {
                    continue;
                }
                let uv: Vec<[f32; 2]> = ix.iter().map(|i| [uvs[i * 2] * pw, uvs[i * 2 + 1] * ph]).collect();
                let den = (uv[1][1] - uv[2][1]) * (uv[0][0] - uv[2][0]) + (uv[2][0] - uv[1][0]) * (uv[0][1] - uv[2][1]);
                if den.abs() < 1e-9 {
                    continue;
                }
                let (x0, x1) = (
                    uv.iter().map(|q| q[0]).fold(f32::MAX, f32::min).floor() as i32,
                    uv.iter().map(|q| q[0]).fold(f32::MIN, f32::max).ceil() as i32,
                );
                let (y0, y1) = (
                    uv.iter().map(|q| q[1]).fold(f32::MAX, f32::min).floor() as i32,
                    uv.iter().map(|q| q[1]).fold(f32::MIN, f32::max).ceil() as i32,
                );
                for y in y0.max(0)..y1.min(l.pick.h as i32) {
                    for x in x0.max(0)..x1.min(l.pick.w as i32) {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let a = ((uv[1][1] - uv[2][1]) * (px - uv[2][0]) + (uv[2][0] - uv[1][0]) * (py - uv[2][1])) / den;
                        let b = ((uv[2][1] - uv[0][1]) * (px - uv[2][0]) + (uv[0][0] - uv[2][0]) * (py - uv[2][1])) / den;
                        let c = 1.0 - a - b;
                        if a < -1e-4 || b < -1e-4 || c < -1e-4 {
                            continue;
                        }
                        let wp = [
                            a * wv[ix[0]][0] + b * wv[ix[1]][0] + c * wv[ix[2]][0],
                            a * wv[ix[0]][1] + b * wv[ix[1]][1] + c * wv[ix[2]][1],
                        ];
                        if l.pick.a[(y as u32 * l.pick.w + x as u32) as usize] > 12 {
                            out.push(wp);
                        }
                    }
                }
            }
            all.extend(wv);
        }
        if out.len() >= 4 { out } else { all }
    }
    pub(super) fn fit_hole_mesh(&mut self, target: Id, thick: f32, sharp: f32) -> (usize, Vec<String>) {
        let g = self.gpu.clone();
        let Some(doc) = self.doc.as_mut() else { return (0, vec![]) };
        let spacing = (thick / 2.5).clamp(4.0, 16.0);
        let (mut n, mut kept) = (0, vec![]);
        let mut ids = vec![];
        let mut st = vec![target];
        while let Some(x) = st.pop() {
            st.extend_from_slice(doc.children(x));
            if doc.layer(x).is_some() && !doc.fx.is_effect(x) && !doc.ext.liquids.contains_key(&x) {
                ids.push(x);
            }
        }
        for id in ids {
            let Some(l) = doc.layer(id) else { continue };
            if l.mesh.is_contour() && l.mesh.density > 0.0 && l.mesh.density <= spacing * 1.5 {
                continue;
            }
            let precious = doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty()))
                || doc.ext.rigx.touches_deform(id)
                || l.mesh.off.iter().any(|o| o.abs() > 1e-3);
            if precious {
                kept.push(format!("'{}'", doc.nodes[id].name));
                continue;
            }
            if doc.set_contour_sharp(&g, id, 2.5, spacing, 3.0, sharp).is_ok() {
                n += 1;
            }
        }
        (n, kept)
    }
    pub(super) fn auto_subdivide(&mut self, bid: u32) {
        let g = self.gpu.clone();
        let Some(doc) = self.doc.as_ref() else { return };
        let Some(b) = doc.ext.bends.iter().find(|b| b.id == bid) else { return };
        let (dir, len) = (b.dir, b.object_len());
        let ids = doc.layers_under(&[b.target]);
        let doc = self.doc.as_mut().unwrap();
        for id in ids {
            let Some(l) = doc.layer(id) else { continue };
            if l.mesh.is_contour() || l.bind.is_some() {
                continue;
            }
            let (w, h) = (l.w as f32, l.h as f32);
            let horizontal = dir[0].abs() >= dir[1].abs();
            let cells = ((if horizontal { w } else { h }).min(len.max(w.min(h))) / 14.0).ceil().clamp(2.0, 120.0) as u32;
            let (cols, rows) = if horizontal {
                (((w / 14.0).ceil() as u32).clamp(cells, 120), ((h / 14.0).ceil() as u32).clamp(2, 120))
            } else {
                (((w / 14.0).ceil() as u32).clamp(2, 120), ((h / 14.0).ceil() as u32).clamp(cells, 120))
            };
            if l.mesh.cols != cols || l.mesh.rows != rows {
                let old = MeshData::of(doc, id);
                doc.set_grid(&g, id, cols, rows);
                carry_mesh(doc, id, &old);
            }
        }
    }
    pub(super) fn key_bend(&mut self, bid: u32, what: &str, v: f32) {
        let Some(_) = self.ensure_anim() else { return };
        let t = self.t;
        let k = bend::key(bid, what);
        if let Some(a) = self.anim_mut() {
            crate::gfx::rig2d::rig::set_key(a.params.entry(k).or_default(), t, v);
        }
        bump_rev();
        self.dirty = true;
    }
}
