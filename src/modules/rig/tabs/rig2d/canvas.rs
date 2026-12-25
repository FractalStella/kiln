// The work area: showing the rig, picking in it, and what a drag does with each tool.
use super::*;
use crate::ui::egui_util::seg_dist;

pub(super) fn wrap_deg(a: f32) -> f32 {
    ((a + 540.0).rem_euclid(360.0)) - 180.0
}
/// The angle that looks like `to` and is nearest to `from`, so turning past half a circle keeps counting.
pub(super) fn turn_from(from: f32, to: f32) -> f32 {
    from + wrap_deg(to - from)
}

impl Rig2d {
    pub(super) fn w2s(&self, origin: Pos2, p: V2) -> Pos2 {
        let d = self.doc.as_ref().unwrap();
        origin + vec2(p[0] + d.width as f32 / 2.0, d.height as f32 / 2.0 - p[1]) * self.view.zoom
    }
    pub(super) fn s2w(&self, origin: Pos2, p: Pos2) -> V2 {
        let d = self.doc.as_ref().unwrap();
        let q = (p - origin) / self.view.zoom;
        [q.x - d.width as f32 / 2.0, d.height as f32 / 2.0 - q.y]
    }
    pub(super) fn pick(&self, w: V2) -> Option<Id> {
        self.pick_stack(w).first().copied()
    }
    pub(super) fn bone_ends(&self, id: u32) -> Option<(V2, V2, Aff)> {
        let pose = self.pose.as_ref()?;
        let b = self.doc.as_ref()?.bones.iter().find(|b| b.id == id)?;
        let w = pose.bones.get(&id)?.world;
        Some((apply(&w, 0.0, 0.0), apply(&w, b.len, 0.0), w))
    }
    pub(super) fn node_handles(&self, origin: Pos2, id: Id) -> Option<(Pos2, Pos2, Pos2)> {
        if self.doc.as_ref().is_some_and(|d| d.ext.scene.cameras.contains_key(&id)) {
            return self.camera_handles(origin, id);
        }
        let p = self.pose.as_ref()?.nodes.get(id)?;
        let o = self.w2s(origin, [p.world[4], p.world[5]]);
        let r = p.world[1].atan2(p.world[0]);
        Some((o, o + vec2(-r.sin(), -r.cos()) * 64.0, o + vec2(r.cos(), -r.sin()) * 64.0))
    }
    pub(super) fn create_bone(&mut self, head: V2, tail: V2, parent: Option<u32>) {
        let (Some(doc), Some(pose)) = (self.doc.as_mut(), self.pose.as_ref()) else { return };
        let id = doc.add_bone(head, tail, parent, pose);
        if !self.bind_set.is_empty() {
            self.bind_set.insert(id);
        }
        self.sel = Sel::Bone(id);
        bump_rev();
        let g = self.refresh_deform_groups(Some(id));
        if g > 0 {
            self.status = crate::pl(format!("New bone joined {g} deform group(s): re-skinned"));
        }
        self.changed();
    }
    pub(super) fn pivot_at_world(&mut self, id: Id, w: V2) {
        let (Some(doc), Some(pose)) = (&self.doc, &self.pose) else { return };
        let Some(l) = doc.layer(id) else { return };
        if id >= pose.nodes.len() {
            return;
        }
        let loc = apply(&inv(&pose.nodes[id].world), w[0], w[1]);
        let (px, py, lw, lh) = (l.pivot[0], l.pivot[1], l.w as f32, l.h as f32);
        self.set_pivot(id, loc[0] / lw + px, loc[1] / lh + py);
    }
    pub(super) fn set_pivot(&mut self, id: Id, nx: f32, ny: f32) {
        match self.doc.as_mut().map(|d| d.set_pivot(id, [nx, ny])) {
            Some(Err(why)) => self.status = why.into(),
            _ => self.changed(),
        }
    }
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() {
            self.empty_state(ui);
            return;
        }
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(resp.rect);
        let rect = resp.rect;
        if resp.hovered() {
            self.multi.scene_hover = true;
        }
        if self.camera_view_active() {
            self.camera_view_canvas(ui, &resp, &painter);
            return;
        }
        let Some(doc) = &self.doc else { return };
        let dsz = vec2(doc.width as f32, doc.height as f32);
        if self.view.fit_pending {
            self.view.fit_frac(rect, dsz, 0.0, 0.95);
        }
        let view_pan = self.view.input(ui, &resp, rect);
        let origin = rect.min + self.view.pan;
        let vm = self.s2w(origin, rect.center());
        self.multi.view_mid = vm;
        let dr = Rect::from_min_size(origin, dsz * self.view.zoom);
        if let Some(id) = self.tex_id {
            painter.image(id, dr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
            // Its see-through parts have the colour around it, so a line says where the picture ends.
            painter.rect_stroke(dr, 0.0, Stroke::new(theme::BORDER_WIDTH, theme::SEPARATOR), egui::StrokeKind::Outside);
        }

        let fx_took = fx_layers::light_interact(self, ui, &resp, origin)
            || self.drive_canvas_interact(ui, &resp, origin)
            || self.x2_interact(ui, &resp, origin)
            || self.text_interact(ui, &resp, origin);
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        if fx_took {
        } else if resp.drag_started() {
            let panning = ui.input(|i| i.pointer.secondary_down());
            if view_pan {
            } else if let (false, Some(p)) = (panning, ptr) {
                let p = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or(p);
                self.drag_begin(origin, p);
            } else {
                self.drag = Some(Drag::Pan);
            }
        } else if resp.double_clicked() && self.is_ext_tool() {
            self.ext_double_click();
        } else if resp.clicked() && self.tool != Tool::Bone {
            if let Some(p) = resp.interact_pointer_pos() {
                self.click(origin, p);
            }
        } else if resp.clicked() && self.tool == Tool::Bone {
            if let Some(p) = resp.interact_pointer_pos() {
                if self.reparent_click(origin, p) {
                } else {
                    match self.hit_bone(origin, p) {
                        Some(b) => self.sel_only(Sel::Bone(b)),
                        None => self.sel_only(Sel::None),
                    }
                }
            }
        }
        if resp.dragged() && !fx_took {
            if let Some(p) = resp.interact_pointer_pos() {
                let d = resp.drag_delta();
                self.drag_move(origin, p, d);
            }
        }
        if resp.drag_stopped() && !fx_took {
            self.drag_end();
        }

        if self.clean {
            if let Some(a) = resp.dnd_release_payload::<assets::AssetDrag>() {
                if let Some(p) = ui.ctx().pointer_interact_pos().or(resp.hover_pos()) {
                    let w = self.s2w(origin, p);
                    if let Some(t) = self.ext_ui.shared.iter().find(|t| t.id == a.0).cloned() {
                        self.asset_add_layer(&t, Some(w));
                    }
                }
            }
            return;
        }
        if self.doc.is_none() {
            return;
        }
        let Some(pose) = &self.pose else { return };
        let hov = resp.hover_pos();
        self.mesh_overlay(&painter, origin, hov);
        if self.tool == Tool::Weights {
            self.weights_overlay(&painter, origin);
        }
        if self.doc.is_none() {
            return;
        }
        let bsel = self.sel_items().1;
        if self.show_bones {
            let related = self.bones_of_selection();
            if self.tool != Tool::Weights && self.drag.is_none() {
                for &b in &bsel {
                    let c = images::bone_color(b);
                    for id in self.layers_of_bone(b) {
                        if let Some(bb) = self.node_screen_bounds(origin, id) {
                            painter.rect_filled(bb, 0.0, c.gamma_multiply(0.06));
                            painter.rect_stroke(bb, 0.0, Stroke::new(1.4, c.gamma_multiply(0.9)), egui::StrokeKind::Outside);
                        }
                    }
                }
            }
            let rig_tool = matches!(self.tool, Tool::Bone | Tool::Weights);
            let hb = resp.hover_pos().and_then(|p| self.hit_bone(origin, p));
            let Some(doc) = &self.doc else { return };
            for b in &doc.bones {
                let Some((h, t, _)) = self.bone_ends(b.id) else { continue };
                let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t));
                let l = (ts - hs).length().max(1.0);
                let wd = (l * 0.14).clamp(3.0, 11.0);
                let dir = (ts - hs) / l;
                let nrm = vec2(-dir.y, dir.x);
                let m = hs + (ts - hs) * 0.18;
                let sel = bsel.contains(&b.id);
                let rel = related.contains(&b.id);
                // Light, so orange is left for the picked bone. The joint has the colour that marks the bone's layers in the list.
                let ink = if sel { theme::ACCENT } else { theme::TEXT };
                let quiet = !rig_tool && !sel && !rel && hb != Some(b.id);
                let strength = if sel || rel || hb == Some(b.id) {
                    1.0
                } else if !related.is_empty() {
                    0.35
                } else if quiet {
                    0.6
                } else {
                    0.85
                };
                let points = vec![hs, m + nrm * wd, ts, m - nrm * wd];
                let width = if sel { 2.0 } else { 1.2 };
                // A dark edge keeps the outline readable over light pictures.
                let edge = Stroke::new(width + 2.0, theme::BACKGROUND.gamma_multiply(0.5 * strength));
                painter.add(egui::Shape::closed_line(points.clone(), edge));
                let fill = ink.gamma_multiply(if sel { 0.7 } else { 0.3 * strength });
                painter.add(egui::Shape::convex_polygon(points, fill, Stroke::new(width, ink.gamma_multiply(strength))));
                let ring = Stroke::new(1.5, ink.gamma_multiply(strength));
                let joint = images::bone_color(b.id).gamma_multiply(strength);
                if sel {
                    painter.circle(ts, 4.0, theme::BACKGROUND, ring);
                }
                painter.circle(hs, if sel { 5.0 } else { 3.5 }, joint, ring);
            }
        }
        let Some(doc) = &self.doc else { return };
        if let (Sel::Node(id), true) = (self.sel, self.sel_count() < 2) {
            if let Some((o, r, s)) = self.node_handles(origin, id) {
                let col = accent();
                painter.line_segment([o - vec2(10.0, 0.0), o + vec2(10.0, 0.0)], Stroke::new(1.5, col));
                painter.line_segment([o - vec2(0.0, 10.0), o + vec2(0.0, 10.0)], Stroke::new(1.5, col));
                if self.tool == Tool::Select {
                    painter.line_segment([o, r], Stroke::new(1.0, col));
                    painter.line_segment([o, s], Stroke::new(1.0, col));
                    painter.circle_filled(r, 6.0, col);
                    painter.rect_filled(Rect::from_center_size(s, vec2(10.0, 10.0)), 0.0, col);
                }
            }
        }
        if self.tool == Tool::Weights {
            if let Some(p) = resp.hover_pos().or(ptr) {
                painter.circle_stroke(p, self.wp_radius, Stroke::new(1.5, accent()));
            }
        }
        if let Some(Drag::BoneDraw { head, tail, parent }) = &self.drag {
            painter.line_segment([self.w2s(origin, *head), self.w2s(origin, *tail)], Stroke::new(2.0, accent()));
            self.chain_anchor_overlay(&painter, origin, *parent, Some(self.w2s(origin, *head)));
        } else if self.tool == Tool::Bone && self.drag.is_none() {
            if let Sel::Bone(b) = self.sel {
                if !self.multi.mods.alt {
                    self.chain_anchor_overlay(&painter, origin, Some(b), resp.hover_pos());
                }
            }
        }
        self.bone_labels(&painter, origin);
        fx_layers::light_overlay(self, &painter, origin);
        self.drive_canvas_overlay(&painter, origin);
        self.selection_overlay(&painter, origin);
        let _ = pose;
        self.ext_overlay(&painter, origin, resp.hover_pos().or(ptr));
        self.x2_overlay(&painter, origin);
        self.camera_overlay(&painter, origin);
        self.text_overlay(ui, &painter, origin);
        if let Some(Drag::Pivot { w, .. }) = &self.drag {
            let p = self.w2s(origin, *w);
            painter.circle_stroke(p, 6.0, Stroke::new(2.0, theme::ACCENT));
            painter.line_segment([p - vec2(12.0, 0.0), p + vec2(12.0, 0.0)], Stroke::new(1.5, theme::ACCENT));
            painter.line_segment([p - vec2(0.0, 12.0), p + vec2(0.0, 12.0)], Stroke::new(1.5, theme::ACCENT));
        }
        self.smart_overlay(&painter, origin, resp.hover_pos().or(ptr));
        if let Some(a) = resp.dnd_release_payload::<assets::AssetDrag>() {
            if let Some(p) = ui.ctx().pointer_interact_pos().or(resp.hover_pos()) {
                let w = self.s2w(origin, p);
                if let Some(t) = self.ext_ui.shared.iter().find(|t| t.id == a.0).cloned() {
                    self.asset_add_layer(&t, Some(w));
                }
            }
        }
    }
    pub(super) fn click(&mut self, origin: Pos2, p: Pos2) {
        if self.reparent_click(origin, p) {
            return;
        }
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask | Tool::Hole | Tool::Text => self.ext_click(origin, p),
            Tool::Pivot => {
                if let Sel::Node(id) = self.sel {
                    self.pivot_at_world(id, w);
                }
            }
            Tool::Weights => {
                if let Some(b) = self.hit_bone(origin, p) {
                    self.wp_bone = Some(b);
                    return;
                }
                if let Sel::Node(id) = self.sel {
                    if self.wp_bone.is_some()
                        && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some()))
                        && self.pick(w) == Some(id)
                    {
                        self.paint_weights(origin, p);
                        self.commit();
                        return;
                    }
                }
                self.canvas_select(self.pick(w).map(Sel::Node));
            }
            _ => {
                let hit = self.hit_item(origin, p, w);
                self.canvas_select(hit);
            }
        }
    }
    pub(super) fn hit_bone(&self, origin: Pos2, p: Pos2) -> Option<u32> {
        let doc = self.doc.as_ref()?;
        let (mut best, mut bd) = (None, 9.0f32);
        for b in &doc.bones {
            if self.bone_locked(b.id) {
                continue;
            }
            if let Some((h, t, _)) = self.bone_ends(b.id) {
                let (a, c) = (self.w2s(origin, h), self.w2s(origin, t));
                let d = seg_dist(p, a, c);
                if d < bd {
                    bd = d;
                    best = Some(b.id);
                }
            }
        }
        best
    }
    pub(super) fn drag_begin(&mut self, origin: Pos2, p: Pos2) {
        if self.reparent_click(origin, p) {
            return;
        }
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask | Tool::Hole | Tool::Text => self.ext_drag_begin(origin, p),
            Tool::Bone => {
                if self.mode == Mode::Animate {
                    self.nudge("Bones are drawn in Setup");
                    return;
                }
                let (mut head, mut parent) = (w, None);
                if !self.multi.mods.alt {
                    if let Sel::Bone(b) = self.sel {
                        if self.bone_ends(b).is_some() {
                            parent = Some(b);
                        }
                        if let Some((_, t, _)) = self.bone_ends(b) {
                            if (self.w2s(origin, t) - p).length() < 24.0 {
                                head = t;
                            }
                        }
                    }
                }
                self.drag = Some(Drag::BoneDraw { head, tail: head, parent });
            }
            Tool::Weights => {
                if let Sel::Node(id) = self.sel {
                    if self.wp_bone.is_some() && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some())) {
                        self.drag = Some(Drag::Paint);
                        self.paint_weights(origin, p);
                        return;
                    }
                }
                self.drag = Some(Drag::Pan);
            }
            Tool::Mesh => self.mesh_drag_begin(origin, p),
            _ => {
                if self.multi_drag_begin(origin, p, w) {
                    return;
                }
                match if self.sel_count() < 2 { self.sel } else { Sel::None } {
                    Sel::Node(id) => {
                        if let Some((o, r, s)) = self.node_handles(origin, id) {
                            let t = Target::Node(id);
                            let locked =
                                self.node_locked(id) || (self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id)));
                            if !locked {
                                if (p - r).length() < 10.0 {
                                    self.drag = Some(Drag::Rot { t, rot0: self.cur_val(t, Chan::Rot), a0: (o.y - p.y).atan2(p.x - o.x) });
                                    return;
                                }
                                if (p - s).length() < 10.0 {
                                    self.drag = Some(Drag::Scale {
                                        t,
                                        sx0: self.cur_val(t, Chan::Sx),
                                        sy0: self.cur_val(t, Chan::Sy),
                                        d0: (p - o).length().max(1.0),
                                    });
                                    return;
                                }
                                if (p - o).length() < 12.0 {
                                    if self.multi.mods.alt && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some()) {
                                        self.drag = Some(Drag::Pivot { id, w });
                                        return;
                                    }
                                    self.begin_move(t, w);
                                    return;
                                }
                            }
                        }
                    }
                    Sel::Bone(id) => {
                        if let (false, Some((h, t, _))) = (self.bone_locked(id), self.bone_ends(id)) {
                            let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t));
                            if (p - ts).length() < 10.0 && self.qa.ik && self.mode == Mode::Animate {
                                self.drag = Some(Drag::Ik { id });
                                return;
                            }
                            if (p - ts).length() < 10.0 {
                                self.drag = Some(Drag::BoneTail {
                                    id,
                                    rot0: self.cur_val(Target::Bone(id), Chan::Rot),
                                    a0: (w[1] - h[1]).atan2(w[0] - h[0]),
                                });
                                return;
                            }
                            if (p - hs).length() < 10.0 {
                                self.drag = Some(Drag::BoneHead { id });
                                return;
                            }
                        }
                    }
                    Sel::None => {}
                }
                if self.show_bones {
                    if let Some(b) = self.hit_bone(origin, p) {
                        self.sel_only(Sel::Bone(b));
                        if let Some((h, _, _)) = self.bone_ends(b) {
                            self.drag = Some(if self.multi.mods.alt {
                                Drag::BoneHead { id: b }
                            } else if self.qa.ik && self.mode == Mode::Animate {
                                Drag::Ik { id: b }
                            } else {
                                Drag::BoneSpin {
                                    id: b,
                                    rot0: self.cur_val(Target::Bone(b), Chan::Rot),
                                    a0: (w[1] - h[1]).atan2(w[0] - h[0]),
                                }
                            });
                        }
                        return;
                    }
                }
                if let Some(cid) = self.camera_hit(origin, p) {
                    self.sel = Sel::Node(cid);
                    self.begin_move(Target::Node(cid), w);
                    return;
                }
                if let Some(id) = self.pick(w) {
                    self.sel = Sel::Node(id);
                    if self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id)) {
                        self.nudge(
                            "This layer is skinned to bones: in Animate, drag its bones to pose it (move the layer itself in Setup)",
                        );
                        return;
                    }
                    self.begin_move(Target::Node(id), w);
                } else if self.tool == Tool::Select {
                    self.band_begin(origin, p);
                } else {
                    self.sel = Sel::None;
                    self.drag = Some(Drag::Pan);
                }
            }
        }
    }
    pub(super) fn begin_move(&mut self, t: Target, w: V2) {
        let (x0, y0) = (self.cur_val(t, Chan::X), self.cur_val(t, Chan::Y));
        let pw = match t {
            Target::Node(i) => self.pose.as_ref().map_or(IDENT, |p| p.nodes[i].parent_world),
            Target::Bone(_) => IDENT,
        };
        self.drag = Some(Drag::Move { t, w0: w, x0, y0, pw });
    }
    pub(super) fn drag_move(&mut self, origin: Pos2, p: Pos2, delta: egui::Vec2) {
        let w = self.s2w(origin, p);
        let Some(d) = self.drag.take() else { return };
        match &d {
            Drag::Pan => {
                self.view.pan += delta;
            }
            Drag::Move { t, w0, x0, y0, pw } => {
                let s0 = apply(pw, *x0, *y0);
                let l = apply(&inv(pw), s0[0] + w[0] - w0[0], s0[1] + w[1] - w0[1]);
                if self.set_chan(*t, Chan::X, l[0]) {
                    self.set_chan(*t, Chan::Y, l[1]);
                }
            }
            Drag::Rot { t, rot0, a0 } => {
                if let Target::Node(id) = t {
                    if let Some((o, _, _)) = self.node_handles(origin, *id) {
                        let a = (o.y - p.y).atan2(p.x - o.x);
                        let to = rot0 + wrap_deg((a - a0).to_degrees());
                        self.set_chan(*t, Chan::Rot, turn_from(self.cur_val(*t, Chan::Rot), to));
                    }
                }
            }
            Drag::Scale { t, sx0, sy0, d0 } => {
                if let Target::Node(id) = t {
                    if let Some((o, _, _)) = self.node_handles(origin, *id) {
                        let k = ((p - o).length() / d0).max(0.01);
                        self.set_chan(*t, Chan::Sx, sx0 * k);
                        self.set_chan(*t, Chan::Sy, sy0 * k);
                    }
                }
            }
            Drag::BoneHead { id } => {
                let par = self.doc.as_ref().and_then(|d| d.bones.iter().find(|b| b.id == *id)).and_then(|b| b.parent);
                let pw = par.and_then(|p| self.pose.as_ref()?.bones.get(&p)).map_or(IDENT, |b| b.world);
                let l = apply(&inv(&pw), w[0], w[1]);
                if self.set_chan(Target::Bone(*id), Chan::X, l[0]) {
                    self.set_chan(Target::Bone(*id), Chan::Y, l[1]);
                }
            }
            Drag::BoneTail { id, rot0, a0 } => {
                if let Some((h, _, wm)) = self.bone_ends(*id) {
                    let a = (w[1] - h[1]).atan2(w[0] - h[0]);
                    let to = rot0 + wrap_deg((a - a0).to_degrees());
                    self.set_chan(Target::Bone(*id), Chan::Rot, turn_from(self.cur_val(Target::Bone(*id), Chan::Rot), to));
                    if self.mode == Mode::Setup {
                        let len = (w[0] - h[0]).hypot(w[1] - h[1]) / wm[0].hypot(wm[1]).max(1e-6);
                        if let Some(b) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|b| b.id == *id)) {
                            b.len = len.max(2.0);
                        }
                        self.dirty = true;
                        self.refresh_pose();
                    }
                }
            }
            Drag::BoneSpin { id, rot0, a0 } => {
                if let Some((h, _, _)) = self.bone_ends(*id) {
                    let a = (w[1] - h[1]).atan2(w[0] - h[0]);
                    let to = rot0 + wrap_deg((a - a0).to_degrees());
                    self.set_chan(Target::Bone(*id), Chan::Rot, turn_from(self.cur_val(Target::Bone(*id), Chan::Rot), to));
                }
            }
            Drag::Ik { id } => self.ik_drag(*id, w),
            Drag::BoneDraw { .. } => {}
            Drag::Mesh(m) => self.mesh_drag_move(m, w),
            Drag::Paint => self.paint_weights(origin, p),
            Drag::Ext => self.ext_drag_move(origin, p),
            Drag::Group(g) => self.group_drag_update(g, origin, p),
            Drag::Band => self.band_update(p),
            Drag::Pivot { .. } => {}
        }
        match &d {
            Drag::BoneDraw { head, parent, .. } => self.drag = Some(Drag::BoneDraw { head: *head, tail: w, parent: *parent }),
            Drag::Pivot { id, .. } => self.drag = Some(Drag::Pivot { id: *id, w }),
            _ => self.drag = Some(d),
        }
    }
    pub(super) fn drag_end(&mut self) {
        let Some(d) = self.drag.take() else { return };
        match d {
            Drag::BoneDraw { head, tail, parent } => {
                if (head[0] - tail[0]).hypot(head[1] - tail[1]) * self.view.zoom > 8.0 {
                    self.create_bone(head, tail, parent);
                }
            }
            Drag::Pan => {}
            Drag::Ext => self.ext_drag_end(),
            Drag::Band => self.band_end(),
            Drag::Pivot { id, w } => self.pivot_at_world(id, w),
            _ => self.commit(),
        }
        self.dirty = true;
    }
}
