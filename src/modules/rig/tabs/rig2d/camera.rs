use super::*;
use crate::{gfx::rig2d::rig::scene::*, theme};
use egui::{Painter, Shape};

impl Rig2d {
    pub(super) fn camera_view_active(&self) -> bool {
        self.sc.cam_view && self.doc.as_ref().is_some_and(|d| d.active_camera().is_some())
    }
    fn cam_frame(&self, id: Id) -> Option<CamView> {
        let (doc, pose) = (self.doc.as_ref()?, self.pose.as_ref()?);
        let cam = doc.ext.scene.cameras.get(&id)?;
        if id >= pose.nodes.len() {
            return None;
        }
        let d = decompose(&pose.nodes[id].world);
        let s = d.sx.abs().max(1e-4);
        Some(CamView { world: trs(d.x, d.y, d.rot, 1.0, 1.0), w: cam.w as f32 * s, h: cam.h as f32 * s, res: (cam.w, cam.h) })
    }
    fn live_cameras(&self) -> Vec<Id> {
        let Some(d) = &self.doc else { return vec![] };
        d.ext.scene.cameras.keys().copied().filter(|i| *i < d.nodes.len() && d.is_live(*i)).collect()
    }
    fn screen_corners(&self, origin: Pos2, v: &CamView) -> [Pos2; 4] {
        let c = v.corners();
        [self.w2s(origin, c[0]), self.w2s(origin, c[1]), self.w2s(origin, c[2]), self.w2s(origin, c[3])]
    }

    pub(super) fn add_camera(&mut self, w: u32, h: u32) {
        let Some(doc) = self.doc.as_mut() else { return };
        let s = (doc.width as f32 / w as f32).min(doc.height as f32 / h as f32).max(0.05);
        let id = doc.nodes.len();
        let n = doc.ext.scene.cameras.len() + 1;
        doc.nodes.push(Node {
            name: if n == 1 { "Camera".into() } else { format!("Camera {n}") },
            parent: None,
            hidden: false,
            xf: Xf { sx: s, sy: s, ..Default::default() },
            kind: Kind::Group { children: vec![] },
        });
        doc.roots.push(id);
        doc.ext.scene.cameras.insert(id, Cam { w, h, ..Default::default() });
        if doc.active_camera().is_none() || doc.ext.scene.active_cam.is_none() {
            doc.ext.scene.active_cam = Some(id);
        }
        self.sel_only(Sel::Node(id));
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.status = format!(
            "Camera added ({w}x{h}). Drag its frame to move, round handle rotates, square handle zooms. Exports and Camera view render through it."
        );
    }
    pub(super) fn camera_handles(&self, origin: Pos2, id: Id) -> Option<(Pos2, Pos2, Pos2)> {
        let v = self.cam_frame(id)?;
        let sc = self.screen_corners(origin, &v);
        let o = self.w2s(origin, [v.world[4], v.world[5]]);
        let top = pos2((sc[0].x + sc[1].x) / 2.0, (sc[0].y + sc[1].y) / 2.0);
        let dir = (top - o).normalized();
        let dir = if dir.x.is_finite() { dir } else { vec2(0.0, -1.0) };
        Some((o, top + dir * 26.0, sc[2]))
    }
    pub(super) fn camera_hit(&self, origin: Pos2, p: Pos2) -> Option<Id> {
        let mut best = (None, 8.0f32);
        for id in self.live_cameras() {
            if self.node_locked(id) || self.pose.as_ref().is_some_and(|ps| ps.nodes[id].hidden) {
                continue;
            }
            let Some(v) = self.cam_frame(id) else { continue };
            let c = self.screen_corners(origin, &v);
            let d = (0..4).map(|i| seg_dist(p, c[i], c[(i + 1) % 4])).fold(f32::MAX, f32::min);
            if d < best.1 {
                best = (Some(id), d);
            }
        }
        best.0
    }

    fn guides(&self, painter: &Painter, c: [Pos2; 4], col: Color32) {
        let mid = pos2((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
        let at = |k: f32| -> Vec<Pos2> { c.iter().map(|q| mid + (*q - mid) * k).collect() };
        for (k, a) in [(0.9, 150u8), (0.8, 110)] {
            let q = at(k);
            painter.add(Shape::closed_line(q, Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a))));
        }
        let lerp = |a: Pos2, b: Pos2, t: f32| a + (b - a) * t;
        let s = Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60));
        for t in [1.0 / 3.0, 2.0 / 3.0] {
            painter.line_segment([lerp(c[0], c[1], t), lerp(c[3], c[2], t)], s);
            painter.line_segment([lerp(c[0], c[3], t), lerp(c[1], c[2], t)], s);
        }
        let s2 = Stroke::new(1.0, col);
        painter.line_segment([mid - vec2(7.0, 0.0), mid + vec2(7.0, 0.0)], s2);
        painter.line_segment([mid - vec2(0.0, 7.0), mid + vec2(0.0, 7.0)], s2);
    }
    pub(super) fn camera_overlay(&self, painter: &Painter, origin: Pos2) {
        let Some(doc) = &self.doc else { return };
        let active = doc.active_camera();
        for id in self.live_cameras() {
            if self.pose.as_ref().is_some_and(|ps| ps.nodes[id].hidden) {
                continue;
            }
            let Some(v) = self.cam_frame(id) else { continue };
            let Some(cam) = doc.ext.scene.cameras.get(&id) else { continue };
            let c = self.screen_corners(origin, &v);
            let is_active = active == Some(id);
            let sel = self.is_node_sel(id);
            if is_active && doc.ext.scene.cam_export {
                let mid = pos2((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
                let o: Vec<Pos2> = c.iter().map(|q| mid + (*q - mid) * 60.0).collect();
                let mut m = egui::Mesh::default();
                let col = theme::a(theme::SHADOW, 120);
                for q in o.iter().chain(c.iter()) {
                    m.colored_vertex(*q, col);
                }
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    let (oi, oj, ci, cj) = (i as u32, j as u32, 4 + i as u32, 4 + j as u32);
                    m.add_triangle(oi, oj, cj);
                    m.add_triangle(oi, cj, ci);
                }
                painter.add(Shape::mesh(m));
            }
            let col = if sel {
                theme::ACCENT
            } else if is_active {
                theme::WARNING
            } else {
                theme::TEXT_MUTED
            };
            painter.add(Shape::closed_line(c.to_vec(), Stroke::new(if sel || is_active { 2.0 } else { 1.2 }, col)));
            if cam.safe && (is_active || sel) {
                self.guides(painter, c, col);
            }
            let label = format!("{}{}  {}x{}", doc.nodes[id].name, if is_active { "  (active)" } else { "" }, cam.w, cam.h);
            let up = (c[0] - c[3]).normalized();
            let up = if up.x.is_finite() { up } else { vec2(0.0, -1.0) };
            painter.text(c[0] + up * 4.0, egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(crate::theme::text::BODY), col);
            if cam.follow.target.is_some() {
                painter.text(
                    c[3] - up * 4.0,
                    egui::Align2::LEFT_TOP,
                    "follows target",
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    theme::TEXT_MUTED,
                );
            }
            let sh = cam.shake_at(self.t, None);
            let _ = sh;
        }
    }
    pub(super) fn camera_view_canvas(&mut self, ui: &mut egui::Ui, resp: &egui::Response, painter: &Painter) {
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, theme::BACKGROUND);
        let (tw, th) = self.comp.size;
        if tw == 0 || th == 0 {
            return;
        }
        let s = (rect.width() / tw as f32).min(rect.height() / th as f32) * 0.96;
        let fr = Rect::from_center_size(rect.center(), vec2(tw as f32, th as f32) * s);
        if let Some(id) = self.tex_id {
            painter.image(id, fr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        }
        painter.rect_stroke(fr, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
        let Some(doc) = &self.doc else { return };
        let Some(cid) = doc.active_camera() else { return };
        let Some(cam) = doc.ext.scene.cameras.get(&cid) else { return };
        if cam.safe {
            self.guides(painter, [fr.left_top(), fr.right_top(), fr.right_bottom(), fr.left_bottom()], theme::WARNING);
        }
        painter.text(
            fr.left_top() + vec2(6.0, 6.0),
            egui::Align2::LEFT_TOP,
            format!("Camera view  {}  {}x{}   (Esc or the camera-view button leaves)", doc.nodes[cid].name, cam.w, cam.h),
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::ACCENT,
        );
        let _ = ui;
    }

    fn cam_edit(&mut self, id: Id, f: impl FnOnce(&mut Cam)) {
        if let Some(c) = self.doc.as_mut().and_then(|d| d.ext.scene.cameras.get_mut(&id)) {
            f(c);
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    fn cam_preset(&mut self, id: Id, kind: &str) {
        match kind {
            "handheld" => self.cam_edit(id, |c| {
                c.shake = 6.0;
                c.shake_rot = 0.5;
                c.shake_freq = 0.9;
            }),
            "shake" => self.cam_edit(id, |c| {
                c.shake = 28.0;
                c.shake_rot = 1.6;
                c.shake_freq = 7.0;
            }),
            "steady" => self.cam_edit(id, |c| {
                c.shake = 0.0;
                c.shake_rot = 0.0;
            }),
            _ => {
                let Some(aid) = self.ensure_anim() else { return };
                let Some(doc) = self.doc.as_mut() else { return };
                let (w, x0, s0) = (doc.ext.scene.cameras.get(&id).map_or(1920.0, |c| c.w as f32), doc.nodes[id].xf.x, doc.nodes[id].xf.sx);
                let Some(a) = doc.anims.iter_mut().find(|a| a.id == aid) else { return };
                let len = a.length;
                let tr = a.nodes.entry(id).or_default();
                let put = |ks: &mut Vec<Key>, v0: f32, v1: f32| {
                    set_key(ks, 0.0, v0);
                    set_key(ks, len, v1);
                    for k in ks.iter_mut() {
                        if k.t <= 1e-4 || (k.t - len).abs() < 1e-4 {
                            k.e = Ease::Smooth;
                        }
                    }
                };
                match kind {
                    "push" => {
                        put(&mut tr.sx, s0, s0 * 0.78);
                        put(&mut tr.sy, s0, s0 * 0.78);
                    }
                    "pull" => {
                        put(&mut tr.sx, s0 * 0.78, s0);
                        put(&mut tr.sy, s0 * 0.78, s0);
                    }
                    "pan_r" => put(&mut tr.x, x0 - 0.12 * w * s0, x0 + 0.12 * w * s0),
                    _ => put(&mut tr.x, x0 + 0.12 * w * s0, x0 - 0.12 * w * s0),
                }
                self.status = format!("Camera keys added over the clip's {len:.1} s: edit them in the timeline");
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
            }
        }
        self.commit();
    }
    pub(super) fn camera_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(cam) = self.doc.as_ref().and_then(|d| d.ext.scene.cameras.get(&id)).cloned() else { return };
        if !crate::theme::kit::fold(ui, "camera", "Camera", true) {
            return;
        }
        let active = self.doc.as_ref().is_some_and(|d| d.active_camera() == Some(id));
        ui.horizontal(|ui| {
            if crate::theme::kit::selectable_label(ui, active, if active { "Active camera" } else { "Make active" })
                .on_hover_text(
                    "The active camera frames the Camera view and every export (sprite sheet, PNG frames, GIF, APNG, video, glTF camera)",
                )
                .clicked()
            {
                if let Some(d) = self.doc.as_mut() {
                    d.ext.scene.active_cam = Some(id);
                }
                bump_rev();
                self.dirty = true;
                self.commit();
            }
            if crate::theme::kit::selectable_label(ui, self.sc.cam_view, "Camera view")
                .on_hover_text("Render the viewport through the active camera: exact framing, nothing outside the frame")
                .clicked()
            {
                self.sc.cam_view = !self.sc.cam_view;
                self.dirty = true;
            }
            let mut safe = cam.safe;
            if crate::forge_ui::toggle(ui, &mut safe, "Guides", "Safe-area guides: action safe 90%, title safe 80%, thirds, centre") {
                self.cam_edit(id, |c| c.safe = safe);
                self.commit();
            }
        });
        let cur = ASPECTS.iter().find(|a| a.1 == cam.w && a.2 == cam.h).map_or("Custom".to_string(), |a| a.0.to_string());
        ui.horizontal(|ui| {
            ui.label("Output size").on_hover_text("Pixel size of every exported frame (the render-scale option in Export multiplies it)");
            crate::theme::kit::ComboBox::from_id_salt(("cam_aspect", id)).selected_text(cur).show_ui(ui, |ui| {
                for (n, w, h) in ASPECTS {
                    if crate::theme::kit::selectable_label(ui, cam.w == w && cam.h == h, n).clicked() {
                        self.cam_edit(id, |c| {
                            c.w = w;
                            c.h = h;
                        });
                        self.commit();
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            let (mut w, mut h) = (cam.w, cam.h);
            let a = ui.add(crate::theme::drag_value(&mut w).range(16..=8192).prefix("W "));
            let b = ui.add(crate::theme::drag_value(&mut h).range(16..=8192).prefix("H "));
            if a.changed() || b.changed() {
                self.cam_edit(id, |c| {
                    c.w = w;
                    c.h = h;
                });
            }
            if a.drag_stopped() || b.drag_stopped() || a.lost_focus() || b.lost_focus() {
                self.commit();
            }
        });
        let t = Target::Node(id);
        let zoom = 1.0 / self.cur_val(t, Chan::Sx).abs().max(1e-4);
        let mut z = zoom;
        let (mut ch, mut done) = (false, false);
        crate::theme::kit::prop_row(
            ui,
            "Zoom",
            "1 = the frame shows Output-size world pixels, 2 = half the area. Zoom is the camera node's scale inverted: it keys as the ScaleX / ScaleY rows.",
            |ui| {
                let r = ui.add(crate::theme::drag_value(&mut z).speed(0.01).range(0.05..=20.0).max_decimals(3).prefix("x "));
                ch = r.changed();
                done = r.drag_stopped() || r.lost_focus();
                if self.mode == Mode::Animate
                    && crate::theme::small(ui, "Key").on_hover_text("Record position, rotation and zoom at the playhead").clicked()
                {
                    ch = true;
                    done = true;
                    z = zoom;
                    self.key_selected();
                }
            },
        );
        if ch && (z - zoom).abs() > 1e-6 {
            let s = 1.0 / z.max(1e-4);
            if self.set_chan(t, Chan::Sx, s) {
                self.set_chan(t, Chan::Sy, s);
            }
        }
        if done {
            self.commit();
        }
        ui.separator();
        ui.label(egui::RichText::new("Shake / handheld").strong().small());
        let (mut sh, mut sr, mut sf, mut ss) = (cam.shake, cam.shake_rot, cam.shake_freq, cam.shake_seed);
        let mut ch = false;
        let mut done = false;
        macro_rules! sl {
            ($v:expr, $r:expr, $t:expr, $tip:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $v, $r).text($t)).on_hover_text($tip);
                ch |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        sl!(sh, 0.0..=80.0, "amount px", "Random-looking camera position wobble in world pixels (0 = steady)");
        sl!(sr, 0.0..=6.0, "roll °", "Rotation wobble in degrees");
        sl!(sf, 0.1..=12.0, "speed Hz", "How fast it wobbles (whole cycles per loop in looping clips)");
        sl!(ss, 0.0..=100.0, "seed", "Different pattern, same repeatable motion");
        if ch {
            self.cam_edit(id, |c| {
                c.shake = sh;
                c.shake_rot = sr;
                c.shake_freq = sf;
                c.shake_seed = ss;
            });
        }
        if done {
            self.commit();
        }
        ui.horizontal_wrapped(|ui| {
            for (k, l, tip) in [
                ("handheld", "Handheld", "Gentle hand-held wobble"),
                ("shake", "Shake", "Strong, fast shake (impact)"),
                ("steady", "Steady", "Remove the shake"),
            ] {
                if crate::theme::btn_any(ui, l).on_hover_text(tip).clicked() {
                    self.cam_preset(id, k);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (k, l, tip) in [
                ("push", "Slow push-in", "Keys: zoom in 28% over the whole clip (smooth)"),
                ("pull", "Pull-out", "Keys: zoom out over the clip"),
                ("pan_r", "Pan right", "Keys: slide right by ~24% of the frame over the clip"),
                ("pan_l", "Pan left", "Keys: slide left over the clip"),
            ] {
                if crate::theme::btn_any(ui, l).on_hover_text(tip).clicked() {
                    self.cam_preset(id, k);
                }
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("Follow").strong().small());
        let opts: Vec<(FTarget, String)> = {
            let d = self.doc.as_ref().unwrap();
            self.paint_order()
                .into_iter()
                .rev()
                .filter(|i| *i != id && !d.ext.scene.cameras.contains_key(i))
                .map(|i| (FTarget::Node(i), d.nodes[i].name.clone()))
                .chain(d.bones.iter().map(|b| (FTarget::Bone(b.id), format!("/{}", b.name))))
                .collect()
        };
        let curn = cam.follow.target.map_or("(none)".to_string(), |t| opts.iter().find(|o| o.0 == t).map_or("?".into(), |o| o.1.clone()));
        let mut pick: Option<Option<FTarget>> = None;
        ui.horizontal(|ui| { ui.label("Track").on_hover_text("The camera frame tracks this layer / group / bone (its position becomes an offset from the target, so you can still key it)");
            crate::theme::kit::ComboBox::from_id_salt(("cam_follow", id)).selected_text(curn).show_ui(ui, |ui| { if crate::theme::kit::selectable_label(ui, cam.follow.target.is_none(), "(none)").clicked() { pick = Some(None); } for (t, n) in &opts { if crate::theme::kit::selectable_label(ui, cam.follow.target == Some(*t), n).clicked() { pick = Some(Some(*t)); } } }); });
        if let Some(p) = pick {
            self.cam_edit(id, |c| c.follow.target = p);
            self.commit();
        }
        if cam.follow.target.is_some() {
            let mut dmp = cam.follow.damping;
            let r = ui
                .add(crate::theme::slider(&mut dmp, 0.0..=2.0).text("damping s"))
                .on_hover_text("0 = locked to the target, higher = the camera lags behind and eases into position");
            if r.changed() {
                self.cam_edit(id, |c| c.follow.damping = dmp);
            }
            if r.drag_stopped() || r.lost_focus() {
                self.commit();
            }
        }
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Pin it to a bone below, or drag it into a group.");
    }

    pub(super) fn camera_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() {
            ui.weak("Open a file first.");
            return;
        }
        ui.set_min_width(300.0);
        ui.label(egui::RichText::new("Camera").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Exports and Camera view use this framing.");
        ui.horizontal_wrapped(|ui| {
            for (n, w, h) in ASPECTS {
                if crate::theme::btn_any(ui, format!("+ {}", n.split_whitespace().next().unwrap_or(n)))
                    .on_hover_text(format!("Add a camera, {w}x{h} px"))
                    .clicked()
                {
                    self.add_camera(w, h);
                }
            }
        });
        let cams = self.live_cameras();
        if cams.is_empty() {
            crate::forge_ui::empty(
                ui,
                "plus",
                "No camera yet",
                "add one above. Without a camera, exports use the auto bounds of the animation.",
            );
            return;
        }
        let act = self.doc.as_ref().and_then(|d| d.active_camera());
        ui.separator();
        ui.label("Active camera").on_hover_text("Used by Camera view and by every export");
        for id in &cams {
            let (name, res) = {
                let d = self.doc.as_ref().unwrap();
                (d.nodes[*id].name.clone(), d.ext.scene.cameras.get(id).map_or((0, 0), |c| (c.w, c.h)))
            };
            ui.horizontal(|ui| {
                if crate::theme::kit::radio(ui, act == Some(*id), format!("{name}  {}x{}", res.0, res.1)).clicked() {
                    if let Some(d) = self.doc.as_mut() {
                        d.ext.scene.active_cam = Some(*id);
                    }
                    bump_rev();
                    self.dirty = true;
                    self.commit();
                }
                if crate::theme::small(ui, "Select").clicked() {
                    self.sel_only(Sel::Node(*id));
                }
            });
        }
        ui.separator();
        let mut view = self.sc.cam_view;
        if crate::forge_ui::toggle(ui, &mut view, "Camera view", "Show the viewport exactly as the active camera sees it (Esc leaves)") {
            self.sc.cam_view = view;
            self.dirty = true;
        }
        let mut ex = self.doc.as_ref().is_some_and(|d| d.ext.scene.cam_export);
        if crate::forge_ui::toggle(
            ui,
            &mut ex,
            "Exports use the camera",
            "Sprite sheet, PNG frames, GIF, APNG and video render through the active camera at its resolution. Off: auto bounds like before. The .glb always includes the camera node.",
        ) {
            if let Some(d) = self.doc.as_mut() {
                d.ext.scene.cam_export = ex;
            }
            bump_rev();
            self.dirty = true;
            self.commit();
        }
    }

    pub(super) fn scenario_scene(&mut self, bones: &[u32], layers: &[Id]) {
        self.add_camera(1280, 720);
        let Sel::Node(cam) = self.sel else { return };
        self.cam_preset(cam, "push");
        self.cam_preset(cam, "handheld");
        if layers.len() > 2 && bones.len() > 1 {
            self.attach_nodes(&[layers[2]], Some(crate::gfx::rig2d::rig::scene::Attach { bone: bones[1], ..Default::default() }));
        }
        if layers.len() > 3 {
            self.set_opacity(&[layers[3]], 50.0);
        }
        if let Some(d) = self.doc.as_mut() {
            d.ext.scene.env.strength = 120.0;
            for b in d.bones.iter_mut() {
                b.phys.on = true;
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        println!(
            "scene scenario: camera {cam}, attached {:?}, wind {}",
            self.doc.as_ref().map(|d| d.ext.scene.attach.len()),
            self.doc.as_ref().map_or(0.0, |d| d.ext.scene.env.strength)
        );
    }
}
