use super::*;
use egui::Align2;
use emesh::EMesh;

pub struct ClipTool {
    pub pts: Vec<Vec3>,
    pub keep: u8,
    pub wall: f32,
    pub roof: bool,
    pub carve: bool,
}
impl Default for ClipTool {
    fn default() -> Self {
        ClipTool { pts: vec![], keep: 0, wall: 0.25, roof: true, carve: true }
    }
}

fn half_space(p: Vec3, n: Vec3, size: f32) -> (EMesh, Mat4) {
    let l = size * 4.0 + 50.0;
    let m = emesh::make_box(l, l, l);
    let r = Quat::from_rotation_arc(Vec3::Y, n.normalize());
    (m, Mat4::from_rotation_translation(r, p - n.normalize() * (l * 0.5)))
}
pub fn clip_plane(pts: &[Vec3], view_dir: Vec3) -> Option<(Vec3, Vec3)> {
    match pts.len() {
        2 => {
            let n = (pts[1] - pts[0]).cross(view_dir).try_normalize()?;
            Some((pts[0], n))
        }
        3.. => {
            let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).try_normalize()?;
            Some((pts[0], n))
        }
        _ => None,
    }
}

impl BuildTab {
    fn clip_targets(&self, scene: &BuildScene) -> Vec<ObjId> {
        self.sel
            .objs
            .iter()
            .copied()
            .filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty() && !o.locked))
            .collect()
    }
    pub(super) fn clip_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        keys: (bool, bool, bool, bool),
    ) {
        let (enter, esc, back, tab) = keys;
        if esc && !self.lv.clip.pts.is_empty() {
            self.lv.clip.pts.clear();
        }
        if back {
            self.lv.clip.pts.pop();
        }
        if tab {
            self.lv.clip.keep = (self.lv.clip.keep + 1) % 3;
        }
        let g = self.gsnap(scene);
        let snap = |v: Vec3| if g > 0.0 { (v / g).round() * g } else { v };
        let hover_pt = ptr.and_then(|p| {
            let ray = self.ray(rect, p);
            let hit = self.point_under(scene, ray)?;
            Some(if self.cam.is_ortho() {
                let f = self.cam.forward();
                let h = snap(hit);
                h - f * f.dot(h - hit)
            } else {
                snap(hit)
            })
        });
        if pressed && hovered {
            if let Some(p) = hover_pt {
                if self.lv.clip.pts.len() >= 3 {
                    self.lv.clip.pts.clear();
                }
                self.lv.clip.pts.push(p);
            }
        }
        let targets = self.clip_targets(scene);
        let mut pts = self.lv.clip.pts.clone();
        if pts.len() < 3 {
            if let Some(h) = hover_pt {
                if pts.last() != Some(&h) {
                    pts.push(h);
                }
            }
        }
        for p in &pts {
            for a in [Vec3::X, Vec3::Y, Vec3::Z] {
                helpers::line(&mut self.transient.lines_top, *p - a * 0.12, *p + a * 0.12, [1.0, 0.85, 0.2, 1.0]);
            }
        }
        for w in pts.windows(2) {
            helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.85, 0.2, 0.9]);
        }
        if let Some((p, n)) = clip_plane(&pts, self.cam.forward()) {
            let (w, mut mn, mut mx) = (scene.world_matrices(), Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for id in &targets {
                if let Some(i) = scene.idx(*id) {
                    let (a, b) = scene.world_bounds(i, &w[i]);
                    mn = mn.min(a);
                    mx = mx.max(b);
                }
            }
            let r = if mn.x <= mx.x { (mx - mn).length() * 0.6 + 0.5 } else { 4.0 };
            let c = if mn.x <= mx.x {
                let cc = (mn + mx) * 0.5;
                cc - n * n.dot(cc - p)
            } else {
                p
            };
            let u = n.any_orthonormal_vector();
            let v = n.cross(u);
            let q = [c + (u + v) * r, c + (u - v) * r, c + (-u - v) * r, c + (-u + v) * r];
            for k in 0..4 {
                helpers::line(&mut self.transient.lines_top, q[k], q[(k + 1) % 4], [0.35, 0.8, 1.0, 1.0]);
            }
            for k in 1..6 {
                let t = k as f32 / 6.0 * 2.0 - 1.0;
                helpers::line(&mut self.transient.lines_top, c + u * r * t - v * r, c + u * r * t + v * r, [0.35, 0.8, 1.0, 0.35]);
            }
            let keep = self.lv.clip.keep;
            let col = [0.55, 1.0, 0.45, 1.0];
            for s in [1.0f32, -1.0] {
                if keep == 2 || (keep == 0) == (s > 0.0) {
                    helpers::line(&mut self.transient.lines_top, c, c + n * s * r * 0.4, col);
                    helpers::line(&mut self.transient.lines_top, c + n * s * r * 0.4, c + n * s * r * 0.3 + u * r * 0.06, col);
                }
            }
            self.hud = format!(
                "Clip: keep {} (Tab changes) · Enter cuts {} brush(es) · Backspace undoes a point",
                ["front (arrow)", "back (arrow)", "both"][keep as usize],
                targets.len()
            );
            if enter {
                if targets.is_empty() {
                    crate::modules::notify_brief("Select the brushes to clip first");
                } else {
                    let keep = self.lv.clip.keep;
                    self.run(scene, |sc, sel| clip_brushes(sc, sel, p, n, keep));
                    self.lv.clip.pts.clear();
                }
            }
        } else {
            self.hud = if targets.is_empty() {
                "Clip: select brushes first, then click 2 points (in a flat view) or 3 points on surfaces".into()
            } else {
                format!("Clip: click {} more point(s) on the grid or a surface", 2usize.saturating_sub(self.lv.clip.pts.len()).max(1))
            };
        }
    }
    pub(super) fn measure_input(
        &mut self,
        scene: &BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        painter: &egui::Painter,
    ) {
        let g = self.gsnap(scene);
        let snap = |v: Vec3| if g > 0.0 { (v / g).round() * g } else { v };
        let hp = ptr.and_then(|p| self.point_under(scene, self.ray(rect, p))).map(snap);
        if pressed && hovered {
            if let Some(p) = hp {
                if self.lv.measure.len() >= 2 {
                    self.lv.measure.clear();
                }
                self.lv.measure.push(p);
            }
        }
        let mut pts = self.lv.measure.clone();
        if pts.len() == 1 {
            if let Some(h) = hp {
                pts.push(h);
            }
        }
        if pts.len() == 2 {
            let (a, b) = (pts[0], pts[1]);
            let d = b - a;
            helpers::line(&mut self.transient.lines_top, a, b, [1.0, 0.9, 0.3, 1.0]);
            helpers::line(&mut self.transient.lines_top, a, Vec3::new(b.x, a.y, a.z), [1.0, 0.35, 0.3, 0.8]);
            helpers::line(&mut self.transient.lines_top, Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, b.y, a.z), [0.4, 1.0, 0.4, 0.8]);
            helpers::line(&mut self.transient.lines_top, Vec3::new(b.x, b.y, a.z), b, [0.4, 0.6, 1.0, 0.8]);
            let size = Vec2::new(rect.width(), rect.height());
            let (s, _, ok) = self.cam.project((a + b) * 0.5, size);
            let txt = format!("{:.3} m\nx {:.3}  y {:.3}  z {:.3}", d.length(), d.x.abs(), d.y.abs(), d.z.abs());
            if ok {
                let at = rect.min + vec2(s.x, s.y) + vec2(10.0, -10.0);
                let gal = painter.layout(txt, egui::FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT, 300.0);
                painter.rect_filled(Rect::from_min_size(at, gal.size()).expand(5.0), 4.0, crate::theme::a(crate::theme::SHADOW, 190));
                painter.galley(at, gal, crate::theme::TEXT);
            }
        } else if let Some(h) = hp {
            for a in [Vec3::X, Vec3::Z] {
                helpers::line(&mut self.transient.lines_top, h - a * 0.2, h + a * 0.2, [1.0, 0.9, 0.3, 1.0]);
            }
        }
        self.hud = "Measure: click two points (snaps to the grid); a third click starts again".into();
        let _ = Align2::LEFT_TOP;
    }

    pub(super) fn hollow(&mut self, scene: &mut BuildScene) {
        let t = self.lv.clip.wall.max(0.01);
        let ids = self.clip_targets(scene);
        if ids.is_empty() {
            crate::modules::notify_brief("Select solid brushes to hollow");
            return;
        }
        self.run(scene, |sc, sel| {
            let mut n = 0;
            for id in &ids {
                let o = sc.obj(*id).unwrap();
                let (mn, mx) = BuildScene::local_bounds(o);
                let s = Vec3::from(o.scl).abs().max(Vec3::splat(1e-4));
                let size = (mx - mn) * s;
                if size.min_element() <= t * 2.0 + 0.01 {
                    continue;
                }
                let c = (mn + mx) * 0.5;
                let k = (size - Vec3::splat(t * 2.0)) / size;
                let inner = Mat4::from_translation(c) * Mat4::from_scale(k) * Mat4::from_translation(-c);
                let m = csg::boolean(&o.mesh, &o.mesh, inner, csg::BoolOp::Subtract)?;
                let ob = sc.obj_mut(*id).unwrap();
                *ob.mesh_mut() = m;
                ob.fix_morphs();
                n += 1;
            }
            if n == 0 {
                return Err(anyhow::anyhow!("Too thin to hollow at this wall thickness"));
            }
            sc.touch();
            sel.touch();
            Ok("hollow")
        });
    }
}

pub fn clip_brushes(scene: &mut BuildScene, sel: &mut Sel, p: Vec3, n: Vec3, keep: u8) -> ops::R {
    let ids: Vec<ObjId> =
        sel.objs.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty() && !o.locked)).collect();
    let mut new_sel = vec![];
    for id in ids {
        let w = scene.world_of(id);
        let o = scene.obj(id).unwrap();
        let i = scene.idx(id).unwrap();
        let (a, b) = scene.world_bounds(i, &w);
        let size = (b - a).length();
        let side = |k: f32| -> anyhow::Result<EMesh> {
            let (cut, cw) = half_space(p, n * k, size);
            csg::boolean(&o.mesh, &cut, w.inverse() * cw, csg::BoolOp::Subtract)
        };
        let front = if keep != 1 { Some(side(1.0)?) } else { None };
        let back = if keep != 0 { Some(side(-1.0)?) } else { None };
        let base = o.clone();
        match (front, back) {
            (Some(f), Some(bk)) => {
                let empty_f = f.faces.is_empty();
                let ob = scene.obj_mut(id).unwrap();
                *ob.mesh_mut() = f;
                ob.fix_morphs();
                if !empty_f {
                    new_sel.push(id);
                }
                if !bk.faces.is_empty() {
                    let nid = scene.alloc_obj_id();
                    let mut c = base;
                    c.id = nid;
                    c.name = scene.unique_name(&c.name, None);
                    c.mesh = Arc::new(bk);
                    c.morphs.clear();
                    c.rev = next_gen();
                    scene.objects.push(c);
                    scene.reindex();
                    new_sel.push(nid);
                }
            }
            (Some(m), None) | (None, Some(m)) => {
                if m.faces.is_empty() {
                    let mut s = HashSet::new();
                    s.insert(id);
                    scene.delete_objects(&s);
                } else {
                    let ob = scene.obj_mut(id).unwrap();
                    *ob.mesh_mut() = m;
                    ob.fix_morphs();
                    new_sel.push(id);
                }
            }
            _ => {}
        }
    }
    sel.set_objs(new_sel, scene);
    scene.touch();
    Ok("clip")
}

impl BuildTab {
    pub(super) fn layers_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        crate::theme::section(ui, "Layers");
        let mut changed = None;
        let names: Vec<String> = std::iter::once("Default".to_string()).chain(scene.layers.iter().cloned()).collect();
        for (k, name) in names.iter().enumerate() {
            let k = k as u16;
            let members: Vec<usize> = scene.objects.iter().enumerate().filter(|(_, o)| o.layer == k).map(|(i, _)| i).collect();
            let vis = members.iter().any(|&i| scene.objects[i].visible);
            let locked = !members.is_empty() && members.iter().all(|&i| scene.objects[i].locked);
            ui.horizontal(|ui| {
                if crate::theme::kit::selectable_label(ui, vis, if vis { "Shown" } else { "Hidden" })
                    .on_hover_text("Hide or show everything on this layer")
                    .clicked()
                {
                    for &i in &members {
                        scene.objects[i].visible = !vis;
                    }
                    changed = Some("layer visibility");
                }
                if crate::theme::kit::selectable_label(ui, locked, if locked { "Locked" } else { "Lock" })
                    .on_hover_text("Locked objects cannot be picked or moved")
                    .clicked()
                {
                    for &i in &members {
                        scene.objects[i].locked = !locked;
                    }
                    changed = Some("lock layer");
                }
                ui.label(format!("{name} ({})", members.len()));
                crate::theme::kit::menu_button(ui, "...", |ui| {
                    if crate::theme::btn(ui, "Select its objects").clicked() {
                        let ids: Vec<ObjId> = members.iter().map(|&i| scene.objects[i].id).collect();
                        self.sel.set_objs(ids, scene);
                        ui.close();
                    }
                    if ui
                        .add_enabled(!self.sel.objs.is_empty(), crate::theme::kit::Button::new("Move selection here"))
                        .on_disabled_hover_text("Select something first")
                        .clicked()
                    {
                        for id in self.sel.objs.clone() {
                            if let Some(o) = scene.obj_mut(id) {
                                o.layer = k;
                            }
                        }
                        changed = Some("move to layer");
                        ui.close();
                    }
                    if k > 0 {
                        let mut nm = scene.layers[k as usize - 1].clone();
                        if crate::theme::kit::text_edit_singleline(ui, &mut nm).changed() {
                            scene.layers[k as usize - 1] = nm;
                            changed = Some("rename layer");
                        }
                        if crate::theme::btn_any(
                            ui,
                            eframe::egui::RichText::new("Delete layer (objects go to Default)").color(crate::theme::DANGER),
                        )
                        .clicked()
                        {
                            for o in scene.objects.iter_mut() {
                                if o.layer == k {
                                    o.layer = 0;
                                } else if o.layer > k {
                                    o.layer -= 1;
                                }
                            }
                            scene.layers.remove(k as usize - 1);
                            changed = Some("delete layer");
                            ui.close();
                        }
                    }
                });
            });
        }
        if crate::theme::btn(ui, "+ Layer from selection").on_hover_text("A new layer holding the selected objects").clicked() {
            scene.layers.push(format!("Layer {}", scene.layers.len() + 1));
            let k = scene.layers.len() as u16;
            for id in self.sel.objs.clone() {
                if let Some(o) = scene.obj_mut(id) {
                    o.layer = k;
                }
            }
            changed = Some("new layer");
        }
        if let Some(l) = changed {
            scene.touch();
            self.commit(scene, l);
        }
    }
}
