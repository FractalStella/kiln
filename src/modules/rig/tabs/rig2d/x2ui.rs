use super::bend::{self, Bend, Curve, Portal};
use super::masks::{MaskDef, MaskMode, Shape};
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum H {
    Pt(u32, usize),
    PortalC(u32),
    PortalR(u32, u8),
    Liq(Id, usize),
    Ins(u32),
}
#[derive(Default)]
pub struct Ui2 {
    pub drag: Option<H>,
    pub sel_bend: Option<u32>,
    pub new_mode: super::liquid2::Mode,
    pub new_preset: usize,
}

impl Rig2d {
    fn bends_here(&self) -> Vec<Bend> {
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else { return vec![] };
        doc.ext
            .bends
            .iter()
            .filter(|b| {
                Some(b.id) == self.ext_ui.x2.sel_bend
                    || bend::in_subtree(doc, id, b.target)
                    || b.portal.as_ref().and_then(|p| p.body).is_some_and(|x| bend::in_subtree(doc, id, x))
            })
            .cloned()
            .collect()
    }
    fn jet_here(&self) -> Option<(Id, super::liquid::Liquid)> {
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else { return None };
        doc.ext.liquids.get(&id).filter(|l| l.v2.mode == super::liquid2::Mode::Jet).map(|l| (id, l.clone()))
    }
    fn x2_hit(&self, origin: Pos2, p: Pos2) -> Option<H> {
        let near = |w: V2| (self.w2s(origin, w) - p).length() < 11.0;
        let wp = self.s2w(origin, p);
        let shift = self.multi.mods.shift;
        let over_obj =
            |b: &Bend| !shift && self.doc.as_ref().is_some_and(|d| self.pick(wp).is_some_and(|i| bend::in_subtree(d, i, b.target)));
        if let Some((id, lq)) = self.jet_here() {
            let pw = self.pose.as_ref()?.nodes.get(id)?.world;
            for i in [0, lq.path.len().saturating_sub(1)] {
                if let Some(q) = lq.path.get(i) {
                    if near(apply(&pw, q[0], q[1])) {
                        return Some(H::Liq(id, i));
                    }
                }
            }
        }
        for b in self.bends_here() {
            if b.attract {
                if over_obj(&b) {
                    continue;
                }
                let Some(lv) = self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)) else { continue };
                let r = b.portal.as_ref().map_or(20.0, |p| p.rx);
                let u = [lv.n[1], -lv.n[0]];
                if near(lv.c) {
                    return Some(H::PortalC(b.id));
                }
                if near([lv.c[0] + u[0] * r, lv.c[1] + u[1] * r]) {
                    return Some(H::PortalR(b.id, 0));
                }
                continue;
            }
            let st = b.state(if self.show_anim() { self.cur_anim() } else { None }, self.t);
            let curve = Curve::new(&st.path, b.smooth);
            if (self.w2s(origin, curve.at(st.insertion).0) - p).length() < 14.0 {
                return Some(H::Ins(b.id));
            }
            for (i, q) in st.path.iter().enumerate() {
                if near(*q) {
                    return Some(H::Pt(b.id, i));
                }
            }
            if let Some(pt) = &b.portal {
                let (s, c) = pt.rot.to_radians().sin_cos();
                if near(pt.c) {
                    return Some(H::PortalC(b.id));
                }
                if near([pt.c[0] + pt.rx * c, pt.c[1] + pt.rx * s]) {
                    return Some(H::PortalR(b.id, 0));
                }
                if near([pt.c[0] - pt.ry * s, pt.c[1] + pt.ry * c]) {
                    return Some(H::PortalR(b.id, 1));
                }
            }
        }
        None
    }
    pub(super) fn x2_interact(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
        if let Some(h) = self.ext_ui.x2.drag {
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let w = self.s2w(origin, p);
                    self.x2_drag(h, w);
                }
            }
            if resp.drag_stopped() {
                self.ext_ui.x2.drag = None;
                if let H::Liq(id, _) = h {
                    let g = self.gpu.clone();
                    if let Some(d) = self.doc.as_mut() {
                        d.relayout_liquid(&g, id, true);
                    }
                }
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
            return true;
        }
        if resp.drag_started() && !ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down()) && !self.space {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                if let Some(h) = self.x2_hit(origin, p) {
                    self.ext_ui.x2.drag = Some(h);
                    return true;
                }
            }
        }
        false
    }
    fn x2_drag(&mut self, h: H, w: V2) {
        match h {
            H::Liq(id, i) => {
                let Some(l) = self.world_to_local(id, w) else { return };
                let g = self.gpu.clone();
                if let Some(doc) = self.doc.as_mut() {
                    if let Some(lq) = doc.ext.liquids.get_mut(&id) {
                        if i < lq.path.len() {
                            lq.path[i] = l;
                        }
                    }
                    doc.relayout_liquid(&g, id, false);
                }
            }
            H::Ins(bid) => {
                let Some(b) = self.doc.as_ref().and_then(|d| d.ext.bends.iter().find(|b| b.id == bid)).cloned() else { return };
                let anim = self.show_anim();
                let st = b.state(if anim { self.cur_anim() } else { None }, self.t);
                let curve = Curve::new(&st.path, b.smooth);
                let mut a = curve.nearest(w);
                let len = curve.len();
                if a >= len - 0.5 {
                    let (e, tg) = curve.at(len);
                    a = len + ((w[0] - e[0]) * tg[0] + (w[1] - e[1]) * tg[1]).max(0.0);
                }
                if a <= 0.5 {
                    let (e, tg) = curve.at(0.0);
                    a = ((w[0] - e[0]) * tg[0] + (w[1] - e[1]) * tg[1]).min(0.0);
                }
                let v = a.clamp(-b.object_len(), len + b.object_len() * 1.5)
                    - b.pulse_amp * (std::f32::consts::TAU * b.pulse_hz * self.t).sin();
                if self.mode == Mode::Animate {
                    if self.ensure_anim().is_some() {
                        let t = self.t;
                        if let Some(an) = self.anim_mut() {
                            crate::gfx::rig2d::rig::set_key(an.params.entry(bend::key(bid, "insertion")).or_default(), t, v);
                        }
                    }
                } else if let Some(b) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)) {
                    b.insertion = v;
                }
                self.status = format!("Depth {:.0} px{}", v, if self.mode == Mode::Animate { " (keyed at the playhead)" } else { "" });
            }
            H::Pt(bid, i) => {
                if self.mode == Mode::Animate {
                    if self.ensure_anim().is_some() {
                        let t = self.t;
                        if let Some(an) = self.anim_mut() {
                            crate::gfx::rig2d::rig::set_key(an.params.entry(bend::key(bid, &format!("p{i}x"))).or_default(), t, w[0]);
                            crate::gfx::rig2d::rig::set_key(an.params.entry(bend::key(bid, &format!("p{i}y"))).or_default(), t, w[1]);
                        }
                    }
                    self.status = "Path point keyed at the playhead".into();
                } else if let Some(b) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)) {
                    if i < b.path.len() {
                        b.path[i] = w;
                    }
                }
            }
            H::PortalC(bid) | H::PortalR(bid, _)
                if self.doc.as_ref().is_some_and(|d| d.ext.bends.iter().any(|b| b.id == bid && b.attract)) =>
            {
                let Some(pose) = self.pose.take() else { return };
                let mut bb = self.doc.as_ref().and_then(|d| d.ext.bends.iter().find(|b| b.id == bid)).cloned();
                let dref = self.doc.as_ref();
                if let Some(b) = bb.as_mut() {
                    if let Some((c, n)) = b.hole_in(dref, &pose) {
                        match h {
                            H::PortalC(_) => b.set_hole_in(dref, &pose, w, n),
                            _ => {
                                let (dx, dy) = (w[0] - c[0], w[1] - c[1]);
                                let r = dx.hypot(dy).max(3.0);
                                let u = [dx / r, dy / r];
                                let mut nn = [-u[1], u[0]];
                                if nn[0] * n[0] + nn[1] * n[1] < 0.0 {
                                    nn = [-nn[0], -nn[1]];
                                }
                                if let Some(p) = b.portal.as_mut() {
                                    let k = p.ry / p.rx.max(1e-3);
                                    p.rx = r;
                                    p.ry = (r * k).max(2.0);
                                }
                                b.set_hole_in(dref, &pose, c, nn);
                            }
                        }
                    }
                }
                if let (Some(b), Some(d)) = (bb, self.doc.as_mut()) {
                    if let Some(x) = d.ext.bends.iter_mut().find(|x| x.id == bid) {
                        *x = b;
                    }
                }
                self.pose = Some(pose);
            }
            H::PortalC(bid) => {
                if let Some(p) =
                    self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)).and_then(|b| b.portal.as_mut())
                {
                    p.c = w;
                }
            }
            H::PortalR(bid, k) => {
                if let Some(p) =
                    self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|b| b.id == bid)).and_then(|b| b.portal.as_mut())
                {
                    let (dx, dy) = (w[0] - p.c[0], w[1] - p.c[1]);
                    if k == 0 {
                        p.rx = dx.hypot(dy).max(4.0);
                        p.rot = dy.atan2(dx).to_degrees();
                    } else {
                        let (s, c) = p.rot.to_radians().sin_cos();
                        p.ry = (-dx * s + dy * c).abs().max(4.0);
                    }
                }
            }
        }
        if let H::Liq(..) = h {
        } else {
            self.sync_bend_masks();
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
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
    fn subtree_verts(&self, id: Id) -> Vec<V2> {
        let Some(d) = &self.doc else { return vec![] };
        let mut out = vec![];
        let mut st = vec![id];
        while let Some(n) = st.pop() {
            st.extend_from_slice(d.children(n));
            if let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == n) {
                out.extend(v.iter().copied());
            }
        }
        out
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
    fn opaque_points(&self, id: Id) -> Vec<V2> {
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
    fn fit_hole_mesh(&mut self, target: Id, thick: f32, sharp: f32) -> (usize, Vec<String>) {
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
    fn auto_subdivide(&mut self, bid: u32) {
        let g = self.gpu.clone();
        let Some(doc) = self.doc.as_ref() else { return };
        let Some(b) = doc.ext.bends.iter().find(|b| b.id == bid) else { return };
        let (dir, len) = (b.dir, b.object_len() * (if b.length > 0.0 { 1.0 } else { 1.0 }));
        let target = b.target;
        let mut ids = vec![];
        let mut st = vec![target];
        while let Some(n) = st.pop() {
            st.extend_from_slice(doc.children(n));
            if doc.layer(n).is_some() {
                ids.push(n);
            }
        }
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
                doc.set_grid(&g, id, cols, rows);
            }
        }
    }
    fn key_bend(&mut self, bid: u32, what: &str, v: f32) {
        let Some(_) = self.ensure_anim() else { return };
        let t = self.t;
        let k = bend::key(bid, what);
        if let Some(a) = self.anim_mut() {
            crate::gfx::rig2d::rig::set_key(a.params.entry(k).or_default(), t, v);
        }
        bump_rev();
        self.dirty = true;
    }
    pub(super) fn bend_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let mine = self.bends_here();
        let has_layers = self.doc.as_ref().is_some_and(|d| !self.subtree_verts_cheap(d, id));
        if mine.is_empty() {
            if !has_layers {
                return;
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Hole").strong().color(accent()));
                if crate::theme::btn_any(ui, "Make a hole (J)")
                    .on_hover_text("Pick the Hole tool, then drag where the opening is: this object bends into it")
                    .clicked()
                {
                    self.tool = Tool::Hole;
                }
                if crate::theme::small(ui, "bend path only").on_hover_text("A path this object follows, without an opening").clicked() {
                    self.bend_template(id, false);
                }
            });
            return;
        }
        let show = self.show_anim();
        let mut del: Option<u32> = None;
        let mut conv: Option<(u32, Id, V2, V2)> = None;
        let mut want_sel: Option<Sel> = None;
        for b0 in mine {
            let mut b = b0.clone();
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&b.name).strong().color(accent()));
                crate::forge_ui::toggle(ui, &mut b.enabled, "on", "");
                if crate::theme::small(ui, "delete").clicked() {
                    del = Some(b.id);
                }
            });
            if b.attract {
                let (mut moved, mut done) = (false, false);
                if let Some(lv) = self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)) {
                    ui.weak(if lv.w <= 0.0 {
                        "Out of reach: move the object's tip toward the hole.".to_string()
                    } else if Bend::depth(&lv) > 0.0 {
                        format!("Inside: {:.0} px deep", Bend::depth(&lv))
                    } else {
                        format!("Attracted {:.0}%", lv.w * 100.0)
                    });
                }
                macro_rules! sa {
                    ($ui:expr, $f:expr, $r:expr, $t:expr, $tip:expr) => {{
                        let r = $ui.add(crate::theme::slider(&mut $f, $r).text($t)).on_hover_text($tip);
                        moved |= r.changed();
                        done |= r.drag_stopped() || r.lost_focus();
                    }};
                }
                if let (Some(doc), Some(pose)) = (self.doc.as_ref(), self.pose.as_ref()) {
                    let p = b.portal.as_ref();
                    let (an, ab) = (p.and_then(|p| p.anchor), p.and_then(|p| p.anchor_bone));
                    let tgt = b.target;
                    let layer_name = |i: usize| doc.nodes.get(i).map_or("?".to_string(), |n| n.name.clone());
                    let cur = match (ab, an) {
                        (Some(bn), _) => format!("bone  {}", doc.bones.iter().find(|x| x.id == bn).map_or("?", |x| x.name.as_str())),
                        (None, Some(i)) => format!("layer  {}", layer_name(i)),
                        _ => "nothing (fixed in the scene)".to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Attached to").strong());
                        ui.label(egui::RichText::new(&cur).color(if an.is_some() || ab.is_some() {
                            accent()
                        } else {
                            crate::theme::TEXT_MUTED
                        }));
                        if let (None, Some(i)) = (ab, an) {
                            if crate::theme::small(ui, "select").on_hover_text("Select the layer the hole is on").clicked() {
                                want_sel = Some(Sel::Node(i));
                            }
                        }
                        if let Some(bn) = ab {
                            if crate::theme::small(ui, "select").on_hover_text("Select the bone the hole is on").clicked() {
                                want_sel = Some(Sel::Bone(bn));
                            }
                        }
                    });
                    let layers: Vec<(usize, String)> = (0..doc.nodes.len())
                        .filter(|i| doc.is_live(*i) && !doc.fx.is_effect(*i) && !bend::in_subtree(doc, *i, tgt))
                        .map(|i| (i, doc.nodes[i].name.clone()))
                        .collect();
                    ui.horizontal(|ui| {
                        let mut pick: Option<(Option<usize>, Option<u32>)> = None;
                        crate::theme::kit::ComboBox::from_id_salt(("holeon_layer", b.id))
                            .selected_text("layer…")
                            .width(110.0)
                            .height(300.0)
                            .show_ui(ui, |ui| {
                                for (i, n) in &layers {
                                    if crate::theme::kit::selectable_label(ui, ab.is_none() && an == Some(*i), n).clicked() {
                                        pick = Some((Some(*i), None));
                                    }
                                }
                            });
                        if !doc.bones.is_empty() {
                            crate::theme::kit::ComboBox::from_id_salt(("holeon_bone", b.id))
                                .selected_text("bone…")
                                .width(110.0)
                                .height(300.0)
                                .show_ui(ui, |ui| {
                                    for bn in &doc.bones {
                                        if crate::theme::kit::selectable_label(ui, ab == Some(bn.id), &bn.name).clicked() {
                                            pick = Some((None, Some(bn.id)));
                                        }
                                    }
                                });
                        }
                        if (an.is_some() || ab.is_some())
                            && crate::theme::small(ui, "detach")
                                .on_hover_text("Keep the hole where it is but stop it following anything")
                                .clicked()
                        {
                            pick = Some((None, None));
                        }
                        if let Some((n, bo)) = pick {
                            b.reattach(Some(doc), pose, n, bo);
                            moved = true;
                            done = true;
                        }
                    });
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "The hole follows the bone or layer it is attached to.");
                }
                if let (Some(lv), Some(p)) =
                    (self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)), b.portal.as_ref())
                {
                    if crate::theme::small(ui, "re-fit to the object").on_hover_text("Measure the object again (its visible pixels) and rebuild the hole at the same spot - use this if it bends from the wrong place").clicked() {
                    conv = Some((b.id, b.target, lv.c, [lv.c[0] + lv.n[1] * p.rx, lv.c[1] - lv.n[0] * p.rx])); }
                }
                let ol = self
                    .doc
                    .as_ref()
                    .zip(self.pose.as_ref())
                    .and_then(|(d, ps)| b.live_in(d, ps))
                    .map_or(b.object_len(), |lv| lv.len)
                    .max(b.range * 0.5)
                    .max(10.0);
                sa!(ui, b.range, 1.0..=ol * 2.0, "reach px", "How far from the hole the tip starts bending toward it");
                sa!(ui, b.fit, 0.0..=1.0, "fit to the hole", "How much it narrows to the hole's width as it enters");
                if let Some(mut p) = b.portal.take() {
                    moved |= crate::forge_ui::toggle(ui, &mut p.hide, "hidden inside", "");
                    let rx0 = p.rx;
                    sa!(ui, p.rx, 3.0..=600.0, "hole width", "Half width of the opening (also the pink rim handle)");
                    if p.rx != rx0 {
                        p.ry = (p.ry * p.rx / rx0.max(1e-3)).max(2.0);
                    }
                    let surf = p.body.or(p.anchor);
                    if surf.is_none() {
                        let tgt = b.target;
                        let others: Vec<(Id, String)> = self
                            .doc
                            .as_ref()
                            .map(|d| {
                                (0..d.nodes.len())
                                    .filter(|i| {
                                        d.layer(*i).is_some() && d.is_live(*i) && !d.fx.is_effect(*i) && !bend::in_subtree(d, *i, tgt)
                                    })
                                    .map(|i| (i, d.nodes[i].name.clone()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.label("surface");
                            crate::theme::kit::ComboBox::from_id_salt(("holesurf", b.id)).selected_text("pick a layer").show_ui(ui, |ui| {
                                for (i, n) in &others {
                                    if crate::theme::kit::selectable_label(ui, false, n).clicked() {
                                        p.body = Some(*i);
                                        moved = true;
                                        done = true;
                                    }
                                }
                            });
                        });
                    }
                    let mut give = p.dimple;
                    let r = ui
                        .add_enabled(surf.is_some() || p.body.is_some(), crate::theme::slider(&mut give, 0.0..=120.0).text("surface give"))
                        .on_hover_text("How much the surface around the hole stretches and sinks as it goes in")
                        .on_disabled_hover_text("The hole is not on a layer: pick the surface layer above to let it stretch and sink");
                    if r.changed() {
                        let f = if p.dimple.abs() > 1e-3 { give / p.dimple } else { 1.0 };
                        p.dimple = give;
                        p.push = if p.push.abs() > 1e-3 { p.push * f } else { give * 0.7 };
                        if give > 0.0 {
                            p.body = p.body.or(p.anchor);
                        }
                        moved = true;
                    }
                    done |= r.drag_stopped();
                    egui::CollapsingHeader::new("Fine tuning").id_salt(("holefine", b.id)).show(ui, |ui| {
                        sa!(ui, p.push_r, 10.0..=800.0, "give radius", "");
                        sa!(ui, p.ripple, 0.0..=40.0, "ripple", "");
                        sa!(ui, p.depth_scale, 10.0..=800.0, "full give at depth", "");
                        sa!(ui, b.thick, 2.0..=400.0, "object half thickness", "Used for the fit");
                        moved |= crate::forge_ui::toggle(ui, &mut b.flip, "other end is the tip", "");
                    });
                    b.portal = Some(p);
                }
                if b != b0 {
                    if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|x| x.id == b.id)) {
                        *x = b.clone();
                    }
                    bump_rev();
                    self.dirty = true;
                    self.refresh_pose();
                }
                if done {
                    self.commit();
                }
                continue;
            }
            if let Some(p) = &b.portal {
                if ui.add(crate::theme::kit::Button::new(egui::RichText::new("Switch to an attracting hole (no path)").strong())).on_hover_text("Old path-style hole: replace it with one that pulls the object in when you move it near, and only hides what is inside the hole").clicked() {
                let (sn, cs) = p.rot.to_radians().sin_cos(); conv = Some((b.id, b.target, p.c, [p.c[0] + cs * p.rx, p.c[1] + sn * p.rx])); }
            }
            let (mut moved, mut done) = (false, false);
            let plen = b.path_len();
            let max_ins = plen + b.object_len() * 1.5;
            macro_rules! sl {
                ($ui:expr, $f:expr, $r:expr, $t:expr) => {{
                    let r = $ui.add(crate::theme::slider(&mut $f, $r).text($t));
                    moved |= r.changed();
                    done |= r.drag_stopped() || r.lost_focus();
                }};
            }
            let keyed = |a: Option<&Anim>, w: &str| a.is_some_and(|a| a.params.get(&bend::key(b0.id, w)).is_some_and(|k| !k.is_empty()));
            let cur = self.cur_anim().cloned();
            let mut key_ins = None;
            let mut key_swell = None;
            let mut key_pts = false;
            ui.horizontal(|ui| {
                let st = b.state(if show { cur.as_ref() } else { None }, self.t);
                let mut v = st.insertion - b.pulse_amp * (std::f32::consts::TAU * b.pulse_hz * self.t).sin();
                let r = ui
                    .add(crate::theme::slider(&mut v, 0.0..=max_ins).text("depth"))
                    .on_hover_text("How far it is pushed along the path (same as dragging its glowing tip on the canvas)");
                if r.changed() {
                    if show {
                        key_ins = Some(v);
                    } else {
                        b.insertion = v;
                        moved = true;
                    }
                }
                if r.drag_stopped() {
                    done = true;
                }
                if crate::theme::small(ui, if keyed(cur.as_ref(), "insertion") { "◆" } else { "◇" })
                    .on_hover_text("Key the depth at the playhead")
                    .clicked()
                {
                    key_ins = Some(v);
                    done = true;
                }
            });
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Tip pushes in. Pink moves the hole. Green bends.");
            let mut rm_portal = false;
            if let Some(mut p) = b.portal.take() {
                ui.horizontal(|ui| {
                    moved |= crate::forge_ui::toggle(ui, &mut p.hide, "hidden inside the hole", "");
                    let mut give = p.dimple;
                    let r = ui
                        .add(crate::theme::slider(&mut give, 0.0..=120.0).text("body give"))
                        .on_hover_text("How much the surface around the hole stretches and sinks as it goes in");
                    if r.changed() {
                        let f = if p.dimple.abs() > 1e-3 { give / p.dimple } else { 1.0 };
                        p.dimple = give;
                        p.push = if p.push.abs() > 1e-3 { p.push * f } else { give * 0.7 };
                        moved = true;
                    }
                    done |= r.drag_stopped();
                });
                egui::CollapsingHeader::new("Fine tuning").id_salt(("bendfine", b.id)).show(ui, |ui| {
                    sl!(ui, p.feather, 0.0..=80.0, "rim softness");
                    sl!(ui, p.rx, 4.0..=600.0, "hole width");
                    sl!(ui, p.ry, 3.0..=600.0, "hole depth");
                    sl!(ui, p.rot, -180.0..=180.0, "hole tilt");
                    let others: Vec<(Id, String)> = self
                        .doc
                        .as_ref()
                        .unwrap()
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| {
                            self.doc.as_ref().is_some_and(|d| {
                                (d.roots.contains(i) || d.nodes[*i].parent.is_some()) && !bend::in_subtree(d, *i, b.target)
                            })
                        })
                        .map(|(i, n)| (i, n.name.clone()))
                        .collect();
                    ui.horizontal(|ui| {
                        ui.label("surface");
                        crate::theme::kit::ComboBox::from_id_salt(("bodyl", b.id))
                            .selected_text(
                                p.body.and_then(|x| others.iter().find(|o| o.0 == x)).map_or("none".to_string(), |o| o.1.clone()),
                            )
                            .show_ui(ui, |ui| {
                                if crate::theme::kit::selectable_label(ui, p.body.is_none(), "none").clicked() {
                                    p.body = None;
                                    moved = true;
                                    done = true;
                                }
                                for (i, n) in &others {
                                    if crate::theme::kit::selectable_label(ui, p.body == Some(*i), n).clicked() {
                                        p.body = Some(*i);
                                        moved = true;
                                        done = true;
                                    }
                                }
                            });
                    });
                    sl!(ui, p.push_r, 10.0..=800.0, "give radius");
                    sl!(ui, p.ripple, 0.0..=40.0, "ripple");
                    sl!(ui, p.ripple_freq, 0.01..=0.6, "ripple frequency");
                    sl!(ui, p.depth_scale, 10.0..=800.0, "full give at depth");
                    if crate::theme::small(ui, "remove the hole (keep the bend)").clicked() {
                        rm_portal = true;
                    }
                });
                b.portal = Some(p);
            } else if crate::theme::btn(ui, "+ hole at the end of the path").clicked() {
                let curve = Curve::new(&b.path, b.smooth);
                let (pc, tg) = curve.at(b.object_len() * 1.2);
                b.portal = Some(Portal { c: pc, rot: (tg[0]).atan2(-tg[1]).to_degrees(), ..Default::default() });
                moved = true;
                done = true;
            }
            egui::CollapsingHeader::new("Shape & motion").id_salt(("bendshape", b.id)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut v = b.bulge;
                    let r = ui.add(crate::theme::slider(&mut v, -0.8..=2.0).text("swelling"));
                    if r.changed() {
                        if show {
                            key_swell = Some(v);
                        } else {
                            b.bulge = v;
                            moved = true;
                        }
                    }
                    if r.drag_stopped() {
                        done = true;
                    }
                    if crate::theme::small(ui, if keyed(cur.as_ref(), "swell") { "◆" } else { "◇" }).clicked() {
                        key_swell = Some(v);
                        done = true;
                    }
                });
                sl!(ui, b.bulge_w, 5.0..=300.0, "swelling width");
                sl!(ui, b.bulge_pos, -200.0..=max_ins, "swelling position");
                sl!(ui, b.bulge_speed, -600.0..=600.0, "swelling travel px/s");
                sl!(ui, b.pulse_amp, 0.0..=120.0, "in-out pulse px");
                sl!(ui, b.pulse_hz, 0.0..=6.0, "pulse Hz");
                let ol3 = b.object_len() * 3.0;
                sl!(ui, b.length, 0.0..=ol3, "length on path (0 = own)");
                sl!(ui, b.preserve, 0.0..=1.0, "keep volume");
                sl!(ui, b.twist, -720.0..=720.0, "twist");
                sl!(ui, b.squeeze, 0.0..=0.9, "squeeze at the rim");
                sl!(ui, b.squeeze_w, 5.0..=300.0, "squeeze width");
                ui.horizontal_wrapped(|ui| {
                    moved |= crate::forge_ui::toggle(ui, &mut b.smooth, "smooth path", "");
                    moved |= crate::forge_ui::toggle(ui, &mut b.flip, "other end first", "");
                    if crate::theme::btn(ui, "key path").on_hover_text("Key all path points at the playhead (Animate mode)").clicked() {
                        key_pts = true;
                        done = true;
                    }
                    if crate::theme::btn(ui, "+ point").clicked() {
                        let n = b.path.len();
                        let l = b.path.last().copied().unwrap_or([0.0; 2]);
                        let p = if n >= 2 { b.path[n - 2] } else { [l[0] - 50.0, l[1]] };
                        b.path.push([l[0] + (l[0] - p[0]), l[1] + (l[1] - p[1])]);
                        moved = true;
                        done = true;
                    }
                    if b.path.len() > 2 && crate::theme::btn(ui, "- point").clicked() {
                        b.path.pop();
                        moved = true;
                        done = true;
                    }
                    if crate::theme::btn_any(ui, "more mesh detail")
                        .on_hover_text("Give the bent layers enough grid cells along their axis (<= 14 px) to curve smoothly")
                        .clicked()
                    {
                        self.auto_subdivide(b.id);
                        self.dirty = true;
                        done = true;
                    }
                });
            });
            if rm_portal {
                b.portal = None;
                moved = true;
                done = true;
            }
            if b != b0 {
                if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|x| x.id == b.id)) {
                    *x = b.clone();
                }
                self.sync_bend_masks();
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
            }
            if let Some(v) = key_ins {
                self.key_bend(b.id, "insertion", v);
            }
            if let Some(v) = key_swell {
                self.key_bend(b.id, "swell", v);
            }
            if key_pts {
                for (i, p) in b.path.clone().iter().enumerate() {
                    self.key_bend(b.id, &format!("p{i}x"), p[0]);
                    self.key_bend(b.id, &format!("p{i}y"), p[1]);
                }
            }
            if done || (moved && false) {
                self.commit();
            }
        }
        if let Some(sl) = want_sel {
            self.sel_only(sl);
        }
        if let Some((bid, tgt, c, rim)) = conv {
            if let Some(d) = self.doc.as_mut() {
                if let Some(m) = d.ext.bends.iter().find(|b| b.id == bid).and_then(|b| b.mask_id) {
                    d.ext.masks.retain(|x| x.id != m);
                }
                d.ext.bends.retain(|b| b.id != bid);
            }
            bump_rev();
            self.refresh_pose();
            self.make_hole(tgt, c, Some(rim));
            return;
        }
        if let Some(bid) = del {
            if let Some(d) = self.doc.as_mut() {
                if let Some(m) = d.ext.bends.iter().find(|b| b.id == bid).and_then(|b| b.mask_id) {
                    d.ext.masks.retain(|x| x.id != m);
                }
                d.ext.bends.retain(|b| b.id != bid);
            }
            self.ext_ui.x2.sel_bend = None;
            bump_rev();
            self.dirty = true;
            self.commit();
        }
    }
    pub(super) fn action_bar(&mut self, ui: &egui::Ui, origin: Pos2, view: Rect) {
        let Sel::Node(id) = self.sel else { return };
        if self.sel_count() > 1 || self.sc.cam_view {
            return;
        }
        let Some(doc) = &self.doc else { return };
        if id >= doc.nodes.len() || doc.fx.is_effect(id) {
            return;
        }
        let v = self.subtree_verts(id);
        if v.is_empty() {
            return;
        }
        let (mut x0, mut x1, mut ytop) = (f32::MAX, f32::MIN, f32::MAX);
        for p in &v {
            let q = self.w2s(origin, *p);
            x0 = x0.min(q.x);
            x1 = x1.max(q.x);
            ytop = ytop.min(q.y);
        }
        let has_bones = !doc.bones.is_empty();
        let bound = doc.layer(id).is_some_and(|l| l.bind.is_some());
        let is_layer = doc.layer(id).is_some();
        let hidden = !self.own_visible(id);
        let locked = self.node_locked(id);
        let w = 8.0 * 32.0;
        let at = pos2(
            ((x0 + x1) / 2.0 - w / 2.0).clamp(view.min.x + 4.0, (view.max.x - w - 4.0).max(view.min.x + 4.0)),
            (ytop - 44.0).clamp(view.min.y + 4.0, (view.max.y - 40.0).max(view.min.y + 4.0)),
        );
        let mut act: Option<u8> = None;
        egui::Area::new(egui::Id::unique("rig2d_actbar")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(2.0).show(ui, |ui| { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0;
                if has_bones && theme::tool_button(ui, "bones", bound, if bound { "Re-bind to bones" } else { "Bind to bones" }, "", "Skin it to the bones with automatic weights (all bones, or the ones ticked in Mesh & skin). Then the Weights tool (W) refines it.").clicked() { act = Some(0); }
                if is_layer && theme::tool_button(ui, "mesh", self.tool == Tool::Mesh, "Bend the picture", "M", "Mesh tool: drag the dots to warp it").clicked() { act = Some(1); }
                if theme::tool_button(ui, "mask", self.tool == Tool::Mask, "Mask", "K", "Draw what part of it shows").clicked() { act = Some(2); }
                if theme::tool_button(ui, "hole", self.tool == Tool::Hole, "Put it in a hole", "J", "Put it in a hole: drag where the hole is; move the object near it and it bends in").clicked() { act = Some(3); }
                if theme::tool_button(ui, "eye", hidden, if hidden { "Show" } else { "Hide" }, "", "").clicked() { act = Some(4); }
                if theme::tool_button(ui, "lock", locked, if locked { "Unlock" } else { "Lock" }, "", "Locked: can't be clicked or moved on the canvas").clicked() { act = Some(5); }
                if theme::tool_button(ui, "duplicate", false, "Duplicate", "Ctrl+D", "").clicked() { act = Some(6); }
                if theme::tool_button(ui, "delete", false, "Delete", "Del", "").clicked() { act = Some(7); }
            }); });
        });
        match act {
            Some(0) => {
                let all: Vec<u32> = self.doc.as_ref().unwrap().bones.iter().map(|b| b.id).collect();
                let ticked: Vec<u32> = all.iter().copied().filter(|b| self.bind_set.contains(b)).collect();
                let set = if ticked.is_empty() { all } else { ticked };
                let sh = self.sharp;
                let tg = self.layers_under(&self.bind_targets(id));
                let mut n = 0;
                if let Some(d) = self.doc.as_mut() {
                    for t in &tg {
                        if !d.ext.scene.attach.contains_key(t) {
                            d.auto_bind(*t, &set, sh);
                            n += 1;
                        }
                    }
                }
                self.status = crate::pl(format!("Bound {n} layer(s) to {} bone(s) - Weights tool (W) to refine", set.len()));
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
            Some(1) => self.tool = Tool::Mesh,
            Some(2) => self.tool = Tool::Mask,
            Some(3) => self.tool = Tool::Hole,
            Some(4) => self.set_visible(id, hidden),
            Some(5) => self.set_locks(&[id], &[], !locked),
            Some(6) => self.duplicate_selection(),
            Some(7) => self.request_delete(),
            _ => {}
        }
    }
    fn subtree_verts_cheap(&self, d: &Doc, id: Id) -> bool {
        let mut st = vec![id];
        while let Some(n) = st.pop() {
            st.extend_from_slice(d.children(n));
            if d.layer(n).is_some() {
                return false;
            }
        }
        true
    }
    pub(super) fn x2_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        let s = |q: V2| self.w2s(origin, q);
        let col = crate::theme::GROUP_4;
        let pc = crate::theme::GROUP_8;
        for b in self.bends_here() {
            if b.attract {
                let Some(lv) = self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)) else { continue };
                let Some(p) = &b.portal else { continue };
                let u = [lv.n[1], -lv.n[0]];
                let rot = u[1].atan2(u[0]).to_degrees();
                let poly = super::masks::ellipse_poly(lv.c, p.rx, p.ry, rot, 48);
                let sp: Vec<Pos2> = poly.iter().map(|q| s(*q)).collect();
                painter.add(egui::Shape::convex_polygon(sp.clone(), crate::theme::a(crate::theme::BACKGROUND, 60), Stroke::NONE));
                painter.add(egui::Shape::closed_line(sp, Stroke::new(2.0, pc)));
                let into = s([lv.c[0] + lv.n[0] * p.rx.max(18.0), lv.c[1] + lv.n[1] * p.rx.max(18.0)]);
                painter.arrow(s(lv.c), into - s(lv.c), Stroke::new(1.5, pc));
                for q in [lv.c, [lv.c[0] + u[0] * p.rx, lv.c[1] + u[1] * p.rx]] {
                    painter.circle_filled(s(q), 5.5, pc);
                    painter.circle_stroke(s(q), 5.5, Stroke::new(1.0, crate::theme::BACKGROUND));
                }
                let (t0, t1) = (s(lv.tip), s(lv.c));
                let a = (60.0 + 195.0 * lv.w) as u8;
                painter.extend(egui::Shape::dashed_line(
                    &[t0, t1],
                    Stroke::new(1.0 + lv.w * 1.5, crate::theme::a(crate::theme::DECORATION, a)),
                    6.0,
                    4.0,
                ));
                painter.circle_stroke(t0, 6.0, Stroke::new(1.5, crate::theme::DECORATION));
                let label = if lv.w <= 0.0 {
                    "out of reach".to_string()
                } else if Bend::depth(&lv) > 0.0 {
                    format!("{:.0} px in", Bend::depth(&lv))
                } else {
                    format!("{:.0}%", lv.w * 100.0)
                };
                painter.text(
                    t1 + vec2(p.rx * self.view.zoom + 8.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                    label,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    pc,
                );
                let (link, nm) = match (p.anchor_bone, p.anchor) {
                    (Some(bn), _) => (
                        self.bone_ends(bn).map(|(h, t, _)| [(h[0] + t[0]) / 2.0, (h[1] + t[1]) / 2.0]),
                        self.doc.as_ref().and_then(|d| d.bones.iter().find(|x| x.id == bn)).map(|x| format!("on bone {}", x.name)),
                    ),
                    (None, Some(an)) => (
                        self.pose.as_ref().and_then(|ps| ps.nodes.get(an)).map(|n| [n.world[4], n.world[5]]),
                        self.doc.as_ref().and_then(|d| d.nodes.get(an)).map(|n| format!("on layer {}", n.name)),
                    ),
                    _ => (None, Some("not attached".to_string())),
                };
                if let Some(l) = link {
                    painter.extend(egui::Shape::dashed_line(&[t1, s(l)], Stroke::new(1.2, pc.gamma_multiply(0.7)), 3.0, 4.0));
                    painter.circle_filled(s(l), 3.5, pc);
                }
                if let Some(nm) = nm {
                    painter.text(
                        t1 + vec2(p.rx * self.view.zoom + 8.0, 6.0),
                        egui::Align2::LEFT_TOP,
                        nm,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        pc.gamma_multiply(0.85),
                    );
                }
                continue;
            }
            let st = b.state(if self.show_anim() { self.cur_anim() } else { None }, self.t);
            let curve = Curve::new(&st.path, b.smooth);
            let n = 80;
            let pts: Vec<Pos2> = (0..=n).map(|i| s(curve.at(curve.len() * i as f32 / n as f32).0)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, col)));
            for q in &st.path {
                painter.circle_filled(s(*q), 4.0, col);
                painter.circle_stroke(s(*q), 4.0, Stroke::new(1.0, crate::theme::BACKGROUND));
            }
            if let Some(p) = &b.portal {
                let poly = super::masks::ellipse_poly(p.c, p.rx, p.ry, p.rot, 48);
                let sp: Vec<Pos2> = poly.iter().map(|q| s(*q)).collect();
                painter.add(egui::Shape::convex_polygon(sp.clone(), crate::theme::a(crate::theme::BACKGROUND, 60), Stroke::NONE));
                painter.add(egui::Shape::closed_line(sp, Stroke::new(2.0, pc)));
                let (sn, c) = p.rot.to_radians().sin_cos();
                for q in [p.c, [p.c[0] + p.rx * c, p.c[1] + p.rx * sn], [p.c[0] - p.ry * sn, p.c[1] + p.ry * c]] {
                    painter.circle_filled(s(q), 5.5, pc);
                    painter.circle_stroke(s(q), 5.5, Stroke::new(1.0, crate::theme::BACKGROUND));
                }
            }
            let (tp, tg) = curve.at(st.insertion);
            let tip = s(tp);
            let dir = (s([tp[0] + tg[0], tp[1] + tg[1]]) - tip).normalized();
            let glow = crate::theme::DECORATION;
            painter.circle_filled(tip, 9.0, crate::theme::a(crate::theme::DECORATION, 70));
            painter.circle_stroke(tip, 7.0, Stroke::new(2.0, glow));
            let ah = tip + dir * 22.0;
            painter.line_segment([tip + dir * 8.0, ah], Stroke::new(2.0, glow));
            let side = vec2(-dir.y, dir.x);
            painter.add(egui::Shape::convex_polygon(vec![ah + dir * 6.0, ah - side * 5.0, ah + side * 5.0], glow, Stroke::NONE));
        }
        if let Some((id, lq)) = self.jet_here().filter(|(_, l)| !l.path.is_empty()) {
            if let Some(pw) = self.pose.as_ref().and_then(|p| p.nodes.get(id)).map(|n| n.world) {
                let arc: Vec<Pos2> = super::liquid2::arc_points(&lq, 40).iter().map(|q| s(apply(&pw, q[0], q[1]))).collect();
                painter.add(egui::Shape::line(arc, Stroke::new(1.5, crate::theme::GROUP_6)));
                for (i, name, c) in [(0, "SOURCE", crate::theme::SUCCESS), (lq.path.len() - 1, "Target", crate::theme::DANGER)] {
                    let q = s(apply(&pw, lq.path[i][0], lq.path[i][1]));
                    painter.circle_filled(q, 7.0, c);
                    painter.circle_stroke(q, 7.0, Stroke::new(1.0, crate::theme::BACKGROUND));
                    painter.text(
                        q + vec2(10.0, -10.0),
                        egui::Align2::LEFT_BOTTOM,
                        name,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        c,
                    );
                }
            }
        }
    }
}
