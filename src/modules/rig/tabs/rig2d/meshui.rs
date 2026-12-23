use super::*;
use crate::theme;

#[derive(Default)]
pub struct MeshUi {
    pub active: Option<usize>,
}
pub struct MDrag {
    node: Id,
    base: Vec<f32>,
    wts: Vec<f32>,
    w0: V2,
    jinv: Vec<[f32; 4]>,
    animate: bool,
}
pub const CURVES: [&str; 3] = ["smooth", "linear", "sharp"];
pub fn falloff(curve: u8, x: f32) -> f32 {
    let s = (1.0 - x).clamp(0.0, 1.0);
    match curve {
        1 => s,
        2 => s * s * s,
        _ => s * s * (3.0 - 2.0 * s),
    }
}
fn inv2(m: [f32; 4]) -> [f32; 4] {
    let det = m[0] * m[3] - m[1] * m[2];
    let det = if det.abs() < 1e-9 { 1e-9 } else { det };
    [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det]
}
fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

impl Rig2d {
    pub(super) fn nearest_vert(&self, origin: Pos2, p: Pos2, id: Id) -> Option<usize> {
        let (_, v) = self.layer_world.iter().find(|(i, _)| *i == id)?;
        let (mut best, mut bd) = (None, 14.0f32);
        for (k, q) in v.iter().enumerate() {
            let d = (self.w2s(origin, *q) - p).length();
            if d < bd {
                bd = d;
                best = Some(k);
            }
        }
        best
    }
    pub(super) fn mesh_drag_begin(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        let Sel::Node(id) = self.sel else {
            if let Some(i) = self.pick(w) {
                self.sel = Sel::Node(i);
                self.status = "Mesh: layer selected - drag a vertex".into();
            }
            self.drag = Some(Drag::Pan);
            return;
        };
        let Some(best) = self.nearest_vert(origin, p, id) else {
            if let Some(i) = self.pick(w) {
                if i != id {
                    self.sel = Sel::Node(i);
                }
            } else {
                self.status = "Mesh: press on a vertex dot of the selected layer (or click another layer to select it)".into();
            }
            self.drag = Some(Drag::Pan);
            return;
        };
        let Some(&(_, ref v)) = self.layer_world.iter().find(|(i, _)| *i == id) else { return };
        let (Some(doc), Some(pose)) = (&self.doc, &self.pose) else { return };
        let animate = self.mode == Mode::Animate;
        let n = v.len();
        let (soft, curve, zoom) = (self.soft, self.x.soft_curve, self.view.zoom);
        let wts: Vec<f32> = (0..n)
            .map(|k| {
                if k == best {
                    1.0
                } else if soft > 0.0 {
                    falloff(curve, ((v[k][0] - v[best][0]).hypot(v[k][1] - v[best][1])) * zoom / soft)
                } else {
                    0.0
                }
            })
            .collect();
        let base: Vec<f32> = if animate {
            self.cur_anim()
                .and_then(|a| a.nodes.get(&id))
                .and_then(|t| sample_vec(&t.ffd, self.t, n * 2))
                .unwrap_or_else(|| vec![0.0; n * 2])
        } else {
            doc.layer(id).map(|l| if l.mesh.off.len() == n * 2 { l.mesh.off.clone() } else { vec![0.0; n * 2] }).unwrap_or_default()
        };
        let jinv = jacobians(doc, pose, id, n);
        if animate {
            self.ensure_anim();
        }
        self.x.mesh.active = Some(best);
        self.drag = Some(Drag::Mesh(MDrag { node: id, base, wts, w0: w, jinv, animate }));
    }
    pub(super) fn mesh_drag_move(&mut self, m: &MDrag, w: V2) {
        let (dx, dy) = (w[0] - m.w0[0], w[1] - m.w0[1]);
        let mut v = m.base.clone();
        for (i, k) in m.wts.iter().enumerate() {
            if *k != 0.0 {
                let j = m.jinv.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]);
                v[i * 2] += (j[0] * dx + j[2] * dy) * k;
                v[i * 2 + 1] += (j[1] * dx + j[3] * dy) * k;
            }
        }
        let (time, aid, rest0) = (self.t, self.anim, self.qa.rest_key);
        if let Some(doc) = self.doc.as_mut() {
            if m.animate {
                if let Some(a) = aid.and_then(|aid| doc.anims.iter_mut().find(|a| a.id == aid)) {
                    let tr = &mut a.nodes.entry(m.node).or_default().ffd;
                    if rest0 && time > 1e-4 && tr.is_empty() {
                        set_vkey(tr, 0.0, vec![0.0; v.len()]);
                    }
                    set_vkey(tr, time, v);
                }
            } else if let Some(l) = doc.layer_mut(m.node) {
                l.mesh.off = v;
            }
        }
        bump_rev();
        self.dirty = true;
    }
    pub(super) fn mesh_overlay(&self, painter: &egui::Painter, origin: Pos2, hover: Option<Pos2>) {
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else {
            if self.tool == Tool::Mesh {
                painter.text(
                    painter.clip_rect().left_top() + vec2(12.0, 12.0),
                    egui::Align2::LEFT_TOP,
                    "Mesh: click a layer, then drag its vertex dots (soft radius in the inspector)",
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::ACCENT,
                );
            }
            return;
        };
        let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == id) else { return };
        let Some(l) = doc.layer(id) else { return };
        let mesh_tool = self.tool == Tool::Mesh;
        if !(self.show_mesh || mesh_tool) {
            return;
        }
        let s: Vec<Pos2> = v.iter().map(|q| self.w2s(origin, *q)).collect();
        let tris = l.tris();
        let mut edges: HashMap<(u32, u32), u8> = HashMap::new();
        for t in tris.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let wire = Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.62));
        let edge = Stroke::new(1.5, theme::ACCENT);
        for ((a, b), n) in &edges {
            if *a as usize >= s.len() || *b as usize >= s.len() {
                continue;
            }
            painter.line_segment([s[*a as usize], s[*b as usize]], if *n == 1 { edge } else { wire });
        }
        if !mesh_tool {
            return;
        }
        let hover_v = hover.and_then(|p| self.nearest_vert(origin, p, id));
        let active = if matches!(self.drag, Some(Drag::Mesh(_))) { self.x.mesh.active } else { hover_v };
        let (soft, curve, zoom) = (self.soft, self.x.soft_curve, self.view.zoom);
        for (k, q) in s.iter().enumerate() {
            let wgt = match active {
                Some(a) if a == k => 1.0,
                Some(a) if soft > 0.0 && a < v.len() => falloff(curve, ((v[k][0] - v[a][0]).hypot(v[k][1] - v[a][1])) * zoom / soft),
                _ => 0.0,
            };
            if wgt > 0.0 {
                painter.circle_filled(*q, 2.5 + 4.0 * wgt, lerp_col(theme::ACCENT, theme::ACCENT, wgt));
            } else {
                painter.rect_filled(Rect::from_center_size(*q, vec2(4.0, 4.0)), 0.0, theme::TEXT.gamma_multiply(0.8));
            }
        }
        if let Some(a) = active {
            if a < s.len() {
                painter.circle_stroke(s[a], 8.0, Stroke::new(2.0, theme::TEXT));
                painter.circle_filled(s[a], 4.0, theme::ACCENT);
                if soft > 0.0 {
                    painter.circle(s[a], soft, theme::ACCENT.gamma_multiply(0.08), Stroke::new(1.5, theme::ACCENT));
                    for f in [0.5f32, 0.25] {
                        let _ = f;
                    }
                    painter.text(
                        s[a] + vec2(soft * 0.72, -soft * 0.72),
                        egui::Align2::LEFT_BOTTOM,
                        format!("soft {:.0}px · {}", soft, CURVES[curve as usize % 3]),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::ACCENT,
                    );
                }
            }
        } else if let (Some(p), true) = (hover, soft > 0.0) {
            painter.circle_stroke(p, soft, Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.5)));
        }
        painter.text(
            painter.clip_rect().left_top() + vec2(12.0, 12.0),
            egui::Align2::LEFT_TOP,
            format!(
                "Mesh · {} · {} vertices, {} triangles · {}",
                if self.mode == Mode::Animate { "Animate: drags key a deform" } else { "Setup: drags reshape the rest mesh" },
                s.len(),
                tris.len() / 3,
                if soft > 0.0 { "soft select on" } else { "soft radius 0: single vertex" }
            ),
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::ACCENT,
        );
    }

    pub(super) fn weights_prepare(&mut self) {
        if self.tool != Tool::Weights {
            return;
        }
        let Sel::Node(id) = self.sel else { return };
        let Some(doc) = &self.doc else { return };
        if doc.layer(id).is_none() || doc.bones.is_empty() {
            return;
        }
        let ids: Vec<u32> = doc.bones.iter().map(|b| b.id).collect();
        let last: Vec<u32> = self.qa.last_bones.iter().copied().filter(|b| ids.contains(b)).collect();
        if let Some(b) = last.first().filter(|b| doc.layer(id).is_some_and(|l| l.bind.is_none()) && self.wp_bone != Some(**b)) {
            self.wp_bone = Some(*b);
        }
        if self.wp_bone.map_or(true, |b| !ids.contains(&b)) {
            let c = self.layer_world.iter().find(|(i, _)| *i == id).map(|(_, v)| {
                let n = v.len().max(1) as f32;
                [v.iter().map(|p| p[0]).sum::<f32>() / n, v.iter().map(|p| p[1]).sum::<f32>() / n]
            });
            let near = c.and_then(|c| {
                ids.iter()
                    .copied()
                    .filter_map(|b| self.bone_ends(b).map(|(h, t, _)| (b, ((h[0] + t[0]) / 2.0 - c[0]).hypot((h[1] + t[1]) / 2.0 - c[1]))))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|x| x.0)
            });
            self.wp_bone = Some(near.unwrap_or(ids[0]));
        }
        if !doc.layer(id).is_some_and(|l| l.bind.is_some()) {
            let set = if last.is_empty() { &ids } else { &last };
            let sh = self.sharp;
            let tg = self.bind_targets(id);
            if let Some(d) = self.doc.as_mut() {
                for t in tg {
                    d.auto_bind(t, set, sh);
                }
            }
            bump_rev();
            self.status =
                format!("Weights: skinned the layer to {} bone(s) with automatic weights - paint to refine (Ctrl = remove)", set.len());
            self.commit();
        }
    }
    pub(super) fn weights_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        let clip = painter.clip_rect();
        let hint = |t: &str| {
            painter.text(
                clip.left_top() + vec2(12.0, 12.0),
                egui::Align2::LEFT_TOP,
                t,
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::ACCENT,
            )
        };
        let (Some(doc), Sel::Node(id)) = (&self.doc, self.sel) else {
            hint("Weights: click a layer to paint its skin weights");
            return;
        };
        if doc.bones.is_empty() {
            hint("Weights: draw bones first (B in Setup), then skin and paint");
            return;
        }
        let Some(l) = doc.layer(id) else {
            hint("Weights: select a layer (not a group)");
            return;
        };
        let (Some(bd), Some(bone)) = (&l.bind, self.wp_bone) else {
            hint("Weights: pick the paint bone in the tool bar above (or click a bone)");
            return;
        };
        let Some(slot) = bd.bones.iter().position(|b| *b == bone) else {
            hint("Weights: this bone does not influence the layer yet - paint with add to give it weight");
            return;
        };
        let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == id) else { return };
        let w_of = |k: usize| -> f32 {
            (0..4).filter(|m| bd.idx.get(k * 4 + m).copied().map(|x| x as usize) == Some(slot)).map(|m| bd.wt[k * 4 + m]).sum()
        };
        let mut m = egui::Mesh::default();
        let tris = l.tris();
        for (k, q) in v.iter().enumerate() {
            let w = w_of(k);
            let c = heat(w);
            m.vertices.push(egui::epaint::Vertex {
                pos: self.w2s(origin, *q),
                uv: egui::epaint::WHITE_UV,
                color: Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 120 + (w * 70.0) as u8),
            });
        }
        m.indices = tris.iter().copied().collect();
        painter.add(egui::Shape::mesh(m));
        let name = doc.bones.iter().find(|b| b.id == bone).map_or("?", |b| b.name.as_str());
        if let Some((h, t, _)) = self.bone_ends(bone) {
            let (a, b) = (self.w2s(origin, h), self.w2s(origin, t));
            painter.line_segment([a, b], Stroke::new(7.0, theme::a(theme::WARNING, 200)));
            painter.circle_filled(a, 5.0, theme::TEXT);
        }
        hint(&format!(
            "Weights · painting '{name}' (highlighted) · click another bone to paint it · {} · radius {:.0}px, strength {:.2} · blue = 0, red = 1",
            {
                let m = if (self.multi.mods.ctrl || self.multi.mods.command) && self.wp_mode < 2 { 1 - self.wp_mode } else { self.wp_mode };
                ["add", "subtract", "smooth"][m as usize % 3]
            },
            self.wp_radius,
            self.wp_strength
        ));
    }
    pub(super) fn paint_weights(&mut self, origin: Pos2, p: Pos2) {
        let (Sel::Node(id), Some(bone)) = (self.sel, self.wp_bone) else { return };
        let Some(verts) = self.layer_world.iter().find(|(i, _)| *i == id).map(|(_, v)| v.clone()) else { return };
        let screen: Vec<Pos2> = verts.iter().map(|q| self.w2s(origin, *q)).collect();
        let inv = (self.multi.mods.ctrl || self.multi.mods.command) && self.wp_mode < 2;
        let (r, strength, mode, curve, cap) = (
            self.wp_radius.max(2.0),
            self.wp_strength,
            if inv { 1 - self.wp_mode } else { self.wp_mode },
            self.x.soft_curve,
            self.qa.wp_cap.clamp(0.01, 1.0),
        );
        let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) else { return };
        let mut adj: Vec<Vec<usize>> = vec![vec![]; verts.len()];
        if mode == 2 {
            for t in l.tris().chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (a, b) = (a as usize, b as usize);
                    if a < adj.len() && b < adj.len() {
                        if !adj[a].contains(&b) {
                            adj[a].push(b);
                        }
                        if !adj[b].contains(&a) {
                            adj[b].push(a);
                        }
                    }
                }
            }
        }
        let Some(bind) = l.bind.as_mut() else { return };
        if bind.wt.len() != verts.len() * 4 || bind.idx.len() != verts.len() * 4 {
            return;
        }
        let slot = match bind.bones.iter().position(|b| *b == bone) {
            Some(s) => s,
            None => {
                if bind.bones.len() >= 250 {
                    return;
                }
                bind.bones.push(bone);
                bind.bones.len() - 1
            }
        };
        let nb = bind.bones.len();
        let orig = bind.clone();
        let dense = |v: usize| -> Vec<f32> {
            let mut d = vec![0.0f32; nb];
            for k in 0..4 {
                let w = orig.wt[v * 4 + k];
                if w > 0.0 {
                    d[orig.idx[v * 4 + k] as usize] += w;
                }
            }
            d
        };
        for v in 0..verts.len() {
            let dist = (screen[v] - p).length();
            if dist >= r {
                continue;
            }
            let f = falloff(curve, dist / r) * strength;
            let mut d = dense(v);
            let others: f32 = d.iter().enumerate().filter(|(k, _)| *k != slot).map(|(_, w)| *w).sum();
            match mode {
                0 => {
                    let new = (d[slot] + f).min(cap).max(d[slot]);
                    let room = 1.0 - new;
                    if others > room && others > 0.0 {
                        let k = room / others;
                        for (j, w) in d.iter_mut().enumerate() {
                            if j != slot {
                                *w *= k;
                            }
                        }
                    }
                    d[slot] = new;
                }
                1 => {
                    let new = (d[slot] - f).max(0.0);
                    let removed = d[slot] - new;
                    d[slot] = new;
                    if others > 1e-6 {
                        let k = (others + removed) / others;
                        for (j, w) in d.iter_mut().enumerate() {
                            if j != slot {
                                *w *= k;
                            }
                        }
                    }
                }
                _ => {
                    let nbs = &adj[v];
                    if nbs.is_empty() {
                        continue;
                    }
                    let mut avg = vec![0.0f32; nb];
                    for n in nbs {
                        for (a, b) in avg.iter_mut().zip(dense(*n)) {
                            *a += b / nbs.len() as f32;
                        }
                    }
                    let k = (f * 2.0).min(1.0);
                    for (x, a) in d.iter_mut().zip(avg) {
                        *x += (a - *x) * k;
                    }
                }
            }
            let mut order: Vec<usize> = (0..nb).collect();
            order.sort_by(|a, b| d[*b].partial_cmp(&d[*a]).unwrap_or(std::cmp::Ordering::Equal));
            order.truncate(4);
            let ts: f32 = order.iter().map(|k| d[*k]).sum::<f32>().max(1.0);
            for k in 0..4 {
                if k < order.len() && d[order[k]] > 0.0 {
                    bind.idx[v * 4 + k] = order[k] as u8;
                    bind.wt[v * 4 + k] = d[order[k]] / ts;
                } else {
                    bind.idx[v * 4 + k] = 0;
                    bind.wt[v * 4 + k] = 0.0;
                }
            }
        }
        bump_rev();
        self.dirty = true;
    }

    fn mesh_apply(&mut self, id: Id, tight: bool) {
        let g = self.gpu.clone();
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(l) = doc.layer(id) else { return };
        let (m, w, h) = (l.mesh.clone(), l.w, l.h);
        let bound: Option<Vec<u32>> = l.bind.as_ref().map(|b| b.bones.clone());
        if tight {
            match doc.set_contour(&g, id, m.detail, m.density, m.margin) {
                Ok((v, t)) => self.status = format!("Tight mesh: {v} vertices, {t} triangles"),
                Err(e) => self.status = format!("Tight mesh failed: {e}"),
            }
        } else {
            let cell = if m.density > 1.0 { m.density } else { 48.0 };
            let (c, r) = (((w as f32 / cell).round() as u32).clamp(1, 120), ((h as f32 / cell).round() as u32).clamp(1, 120));
            doc.set_grid(&g, id, c, r);
            if let Some(l) = doc.layer_mut(id) {
                l.mesh.density = m.density;
                l.mesh.detail = m.detail;
                l.mesh.margin = m.margin;
            }
            if let Some(b) = bound {
                doc.auto_bind(id, &b, 2.0);
            }
            self.status = format!("Grid mesh {c}x{r}");
        }
        bump_rev();
        self.dirty = true;
        self.commit();
    }
    pub(super) fn mesh_section(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(l) = self.doc.as_ref().and_then(|d| d.layer(id)) else { return };
        let (mut cols, mut rows_n, contour, nv, nt, mut detail, mut density, mut margin, lw, lh, shaped) = (
            l.mesh.cols,
            l.mesh.rows,
            l.mesh.is_contour(),
            l.mesh.n_verts(),
            l.tris().len() / 3,
            l.mesh.detail,
            l.mesh.density,
            l.mesh.margin,
            l.w,
            l.h,
            !l.mesh.off.is_empty(),
        );
        if !crate::theme::kit::fold(ui, "mesh", &format!("Mesh  ·  {nv} points"), false) {
            return;
        }
        ui.horizontal(|ui| {
            if crate::theme::kit::selectable_label(ui, !contour, "Grid")
                .on_hover_text("A regular grid of squares over the whole picture")
                .clicked()
                && contour
            {
                self.mesh_apply(id, false);
            }
            if crate::theme::kit::selectable_label(ui, contour, "Fitted")
                .on_hover_text("Triangles that hug the picture's visible outline (fewer wasted points, cleaner bends)")
                .clicked()
                && !contour
            {
                self.mesh_apply(id, true);
            }
            ui.label(egui::RichText::new(format!("{nt} triangles")).small().color(theme::TEXT_MUTED));
        });
        let set = |me: &mut Self, f: &dyn Fn(&mut Mesh)| {
            if let Some(l) = me.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                f(&mut l.mesh);
            }
        };
        if contour {
            let mut pct = ((24.0f32 / detail.clamp(0.5, 24.0)).ln() / 48.0f32.ln() * 100.0).clamp(0.0, 100.0);
            let r = ui
                .add(crate::theme::slider(&mut pct, 0.0..=100.0).text("Detail").suffix("%"))
                .on_hover_text("How closely the mesh follows the outline: more detail = more points, smoother bends");
            if r.changed() {
                detail = 24.0 / 48.0f32.powf(pct / 100.0);
                set(self, &|m| m.detail = detail);
            }
            if r.drag_stopped() || r.lost_focus() {
                self.mesh_apply(id, true);
            }
            crate::theme::kit::Fold::new("Advanced").id_salt(("mesh_adv", id)).show(ui, |ui| {
                let b = ui
                    .add(crate::theme::slider(&mut density, 0.0..=400.0).text("inner spacing px"))
                    .on_hover_text("Distance between the points inside the outline; 0 = automatic (smaller = more points)");
                let c = ui
                    .add(crate::theme::slider(&mut margin, -30.0..=80.0).text("outline margin px"))
                    .on_hover_text("Grow (+) or shrink (-) the outline");
                if b.changed() || c.changed() {
                    set(self, &|m| {
                        m.density = density;
                        m.margin = margin;
                    });
                }
                if b.drag_stopped() || c.drag_stopped() || b.lost_focus() || c.lost_focus() {
                    self.mesh_apply(id, true);
                }
            });
        } else {
            let cell = if density > 1.0 { density } else { (lw as f32 / cols.max(1) as f32).max(2.0) };
            let maxc = (lw.max(lh) as f32 / 2.0).max(16.0);
            let mut pct = ((maxc / cell.clamp(8.0, maxc)).ln() / (maxc / 8.0).ln().max(1e-3) * 100.0).clamp(0.0, 100.0);
            let r = ui
                .add(crate::theme::slider(&mut pct, 0.0..=100.0).text("Detail").suffix("%"))
                .on_hover_text("Size of the grid squares: more detail = smaller squares = smoother bends");
            if r.changed() {
                let dd = maxc / (maxc / 8.0).powf(pct / 100.0);
                set(self, &|m| m.density = dd);
            }
            if r.drag_stopped() || r.lost_focus() {
                self.mesh_apply(id, false);
            }
            crate::theme::kit::Fold::new("Advanced").id_salt(("mesh_adv", id)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let a = ui.add(crate::theme::drag_value(&mut cols).range(1..=120).prefix("columns "));
                    let b = ui.add(crate::theme::drag_value(&mut rows_n).range(1..=120).prefix("rows "));
                    if a.drag_stopped() || b.drag_stopped() || a.lost_focus() || b.lost_focus() {
                        let g = self.gpu.clone();
                        let bound = self.doc.as_ref().and_then(|d| d.layer(id)).and_then(|l| l.bind.as_ref().map(|b| b.bones.clone()));
                        if let Some(d) = self.doc.as_mut() {
                            if d.layer(id).is_some_and(|l| l.mesh.cols != cols || l.mesh.rows != rows_n) {
                                d.set_grid(&g, id, cols, rows_n);
                                if let Some(b) = bound {
                                    d.auto_bind(id, &b, 2.0);
                                }
                            }
                        }
                        bump_rev();
                        self.commit();
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            if theme::icon_text_button(
                ui,
                "mesh",
                "Edit points",
                self.tool == Tool::Mesh,
                "Mesh tool (M): drag the points on the canvas to bend the picture (soft radius in the tool bar)",
            )
            .clicked()
            {
                self.tool = Tool::Mesh;
            }
            if ui
                .add_enabled(shaped, crate::theme::kit::Button::new("Reset shape"))
                .on_disabled_hover_text("The shape has not been changed")
                .on_hover_text("Undo every point you dragged in Setup (keys in Animate stay)")
                .clicked()
            {
                if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                    l.mesh.off.clear();
                }
                bump_rev();
                self.dirty = true;
                self.commit();
            }
        });
        self.shade_ui(ui, id);
    }
    pub(super) fn mesh_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Mesh");
            ui.separator();
            ui.label("Soft radius").on_hover_text("Points within this many screen pixels follow the dragged one; 0 = move a single point");
            ui.add(crate::theme::slider(&mut self.soft, 0.0..=400.0).suffix(" px"));
            ui.label("Falloff");
            for (k, n) in CURVES.iter().enumerate() {
                crate::theme::kit::selectable_value(ui, &mut self.x.soft_curve, k as u8, *n);
            }
            let (rect, _) = ui.allocate_exact_size(vec2(60.0, 22.0), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, theme::BACKGROUND);
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let x = i as f32 / 24.0;
                    pos2(
                        rect.min.x + 3.0 + x * (rect.width() - 6.0),
                        rect.max.y - 3.0 - falloff(self.x.soft_curve, x) * (rect.height() - 6.0),
                    )
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.5, theme::ACCENT)));
            ui.separator();
            ui.weak(if self.mode == Mode::Animate { "Animate: drags record a deform key" } else { "Setup: drags reshape the rest mesh" });
        });
    }
    pub(super) fn weights_options(&mut self, ui: &mut egui::Ui) {
        let bones: Vec<(u32, String)> =
            self.doc.as_ref().map(|d| d.bones.iter().map(|b| (b.id, b.name.clone())).collect()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| { ui.strong("Weights"); ui.separator();
            if bones.is_empty() { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Draw bones first (B in Setup)."); return; }
            ui.label("Bone"); let cur = self.wp_bone.and_then(|b| bones.iter().find(|x| x.0 == b)).map_or("(click a bone)".to_string(), |x| x.1.clone());
            crate::theme::kit::ComboBox::from_id_salt("wp_bone").selected_text(cur).show_ui(ui, |ui| { for (bid, bn) in &bones { if crate::theme::kit::selectable_label(ui, self.wp_bone == Some(*bid), bn).clicked() { self.wp_bone = Some(*bid); } } }).response.on_hover_text("The bone you paint for (or click a bone on the canvas)");
            for (m, l, tip) in [(0u8, "Add", "More influence of this bone (hold Ctrl to remove)"), (1, "Remove", "Less influence of this bone (hold Ctrl to add)"), (2, "Smooth", "Even out the weights between neighbours")] { crate::theme::kit::selectable_value(ui, &mut self.wp_mode, m, l).on_hover_text(tip); }
            ui.label("Size"); ui.add(crate::theme::slider(&mut self.wp_radius, 5.0..=300.0).suffix(" px"));
            ui.label("Strength"); ui.add(crate::theme::slider(&mut self.wp_strength, 0.02..=1.0));
            if self.wp_mode == 0 { ui.label("Up to").on_hover_text("Add stops at this weight. 100% = this bone takes the area over; 50% = it shares the area half and half with the bones already there (paint each bone up to 50% for an even blend)");
                let mut pc = self.qa.wp_cap * 100.0; if ui.add(crate::theme::slider(&mut pc, 5.0..=100.0).suffix("%")).changed() { self.qa.wp_cap = pc / 100.0; }
                for v in [50.0f32, 100.0] { if crate::theme::small(ui, format!("{v:.0}%")).clicked() { self.qa.wp_cap = v / 100.0; } } }
            if self.mode == Mode::Setup { ui.label("Test bend").on_hover_text("Temporarily rotate the paint bone to see the deformation live while painting"); if ui.add(crate::theme::slider(&mut self.x.wp_bend, -90.0..=90.0).suffix("°")).changed() { self.dirty = true; } }
        });
    }
}
fn jacobians(doc: &Doc, pose: &Pose, id: Id, n: usize) -> Vec<[f32; 4]> {
    let lin = |m: &Aff| [m[0], m[1], m[2], m[3]];
    let mul2 = |a: [f32; 4], b: [f32; 4]| {
        [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3]]
    };
    if !doc.is_bound(id) {
        let j = inv2(lin(&pose.nodes[id].world));
        return vec![j; n];
    }
    let Some(l) = doc.layer(id) else { return vec![[1.0, 0.0, 0.0, 1.0]; n] };
    let Some(bind) = l.bind.as_ref() else { return vec![[1.0, 0.0, 0.0, 1.0]; n] };
    let rest = doc.eval_pose(None, 0.0);
    let m0 = lin(&rest.nodes[id].world);
    let sk: Vec<[f32; 4]> = bind.bones.iter().map(|b| lin(&mul(&pose.bones[b].world, &inv(&rest.bones[b].world)))).collect();
    (0..n)
        .map(|i| {
            let mut j = [0.0f32; 4];
            let mut tw = 0.0;
            for k in 0..4 {
                let w = bind.wt.get(i * 4 + k).copied().unwrap_or(0.0);
                if w <= 0.0 {
                    continue;
                }
                let s = sk[bind.idx[i * 4 + k] as usize];
                for c in 0..4 {
                    j[c] += w * s[c];
                }
                tw += w;
            }
            if tw < 1.0 {
                for (c, id) in [1.0, 0.0, 0.0, 1.0].iter().enumerate() {
                    j[c] += (1.0 - tw) * id;
                }
            }
            inv2(mul2(j, m0))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/meshui/tests.rs"]
mod tests;
