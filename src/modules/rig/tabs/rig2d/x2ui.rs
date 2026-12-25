use super::bend::{self, Bend, Curve};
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
    pub(super) fn bends_here(&self) -> Vec<Bend> {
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
                painter.add(egui::Shape::convex_polygon(sp.clone(), crate::theme::a(crate::theme::SHADOW, 60), Stroke::NONE));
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
                painter.add(egui::Shape::convex_polygon(sp.clone(), crate::theme::a(crate::theme::SHADOW, 60), Stroke::NONE));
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
                for (i, name, c) in [(0, "SOURCE", crate::theme::GROUP_4), (lq.path.len() - 1, "Target", crate::theme::GROUP_1)] {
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
