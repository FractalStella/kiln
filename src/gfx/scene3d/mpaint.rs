use super::*;
use modelpaint::{Dab, TexHit};

pub(super) struct Stroke {
    world: Vec<Mat4>,
    vis: Vec<bool>,
    last: Option<egui::Pos2>,
    before: HashMap<u32, Arc<Vec<u8>>>,
    pivot_x: f32,
}
pub(super) struct MPaint {
    pub size: f32,
    pub round: bool,
    pub strength: f32,
    pub erase: bool,
    pub mirror: bool,
    pub fill: bool,
    pub tex_size: u32,
    pub name: String,
    pub kids: bool,
    pub stroke: Option<Stroke>,
    pub undo: Vec<Vec<(u32, Arc<Vec<u8>>)>>,
    warned: Option<Instant>,
    pub strokes: u32,
}
impl Default for MPaint {
    fn default() -> Self {
        MPaint {
            size: 2.0,
            round: false,
            strength: 1.0,
            erase: false,
            mirror: false,
            fill: false,
            tex_size: 128,
            name: "skin".into(),
            kids: true,
            stroke: None,
            undo: vec![],
            warned: None,
            strokes: 0,
        }
    }
}

impl BuildTab {
    fn mp_finish_canvas(&mut self, cx: &mut TabCtx) {
        if let Some((id, w, h, px)) = self.r.paint_end() {
            cx.shared.update_texture(id, w, h, px);
        }
    }
    fn mp_flush(&mut self, batch: &mut Vec<Dab>) {
        if !batch.is_empty() {
            self.r.paint_apply(batch, self.paint_color, self.mp.erase);
            batch.clear();
        }
    }
    fn mp_hit(&mut self, scene: &BuildScene, shared: &Shared, st: &Stroke, ray: (Vec3, Vec3)) -> Option<(picker::PickHit, TexHit)> {
        let h = self.picker.pick(scene, &st.world, &st.vis, ray.0, ray.1, &|o| o.is_mesh())?;
        let th = modelpaint::uv_at(scene, shared, &h)?;
        Some((h, th))
    }
    fn mp_warn(&mut self) {
        if self.mp.warned.is_none_or(|t| t.elapsed().as_secs_f32() > 3.0) {
            self.mp.warned = Some(Instant::now());
            crate::modules::notify_brief("That part has no texture - use \"Make paintable\" in the Look tab");
        }
    }

    pub(super) fn mpaint_input(
        &mut self,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        let inr = ptr.filter(|p| rect.contains(*p));
        self.hud = format!(
            "paint {} {:.0}px{}{}{}",
            if self.mp.erase { "erase" } else { "brush" },
            self.mp.size,
            if self.mp.mirror { " mirror-X" } else { "" },
            if self.mp.fill { " fill-face" } else { "" },
            if self.mp.round { " round" } else { "" }
        );
        if pressed && hovered {
            if let Some(p) = inr {
                let world = scene.world_matrices();
                let vis = scene.effective_visible();
                if mods.alt {
                    let ray = self.ray(rect, p);
                    let st = Stroke { world, vis, last: None, before: HashMap::new(), pivot_x: 0.0 };
                    if let Some((_, th)) = self.mp_hit(scene, cx.shared, &st, ray) {
                        if let Some(t) = cx.shared.texture(th.tex) {
                            let (x, y) = ((th.x as u32).min(t.w - 1), (th.y as u32).min(t.h - 1));
                            let i = ((y * t.w + x) * 4) as usize;
                            self.paint_color = [t.rgba[i] as f32 / 255.0, t.rgba[i + 1] as f32 / 255.0, t.rgba[i + 2] as f32 / 255.0];
                        }
                    }
                    return;
                }
                let sel_ids: Vec<usize> = if self.sel.objs.is_empty() {
                    (0..scene.objects.len()).collect()
                } else {
                    self.sel.objs.iter().filter_map(|i| scene.idx(*i)).collect()
                };
                let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
                for i in sel_ids {
                    if scene.objects[i].is_mesh() {
                        let (a, b) = scene.world_bounds(i, &world[i]);
                        lo = lo.min(a.x);
                        hi = hi.max(b.x);
                    }
                }
                self.mp.stroke =
                    Some(Stroke { world, vis, last: None, before: HashMap::new(), pivot_x: if lo <= hi { (lo + hi) * 0.5 } else { 0.0 } });
            }
        }
        let Some(mut st) = self.mp.stroke.take() else { return };
        let mut batch: Vec<Dab> = vec![];
        if down || released {
            if let (Some(p), true) = (ptr, down) {
                let from = st.last.unwrap_or(p);
                let dv = p - from;
                let n = ((dv.length() / 3.0).ceil() as usize).max(1);
                let fill_once = self.mp.fill && st.last.is_some();
                for i in 1..=n {
                    if fill_once {
                        break;
                    }
                    let q = from + dv * (i as f32 / n as f32);
                    if !rect.contains(q) {
                        continue;
                    }
                    let ray = self.ray(rect, q);
                    let Some((h, th)) = self.mp_hit(scene, cx.shared, &st, ray) else { continue };
                    let mut hits = vec![(h, th)];
                    if self.mp.mirror {
                        let mr = modelpaint::mirror_ray(&h, st.pivot_x);
                        if let Some(m) = self.picker.pick(scene, &st.world, &st.vis, mr.0, mr.1, &|o| o.is_mesh()).filter(|m| m.t <= 0.4) {
                            if let Some(mt) = modelpaint::uv_at(scene, cx.shared, &m) {
                                hits.push((m, mt));
                            }
                        }
                    }
                    for (_, t) in hits {
                        if self.pm.mask.as_ref().is_some_and(|m| m.0 == t.obj && !m.1.contains(&t.face)) {
                            continue;
                        }
                        if self.r.painting_tex() != Some(t.tex) {
                            self.mp_flush(&mut batch);
                            self.mp_finish_canvas(cx);
                            if let Some(tx) = cx.shared.texture(t.tex).cloned() {
                                st.before.entry(t.tex).or_insert_with(|| tx.rgba.clone());
                                self.r.paint_begin(&tx);
                                self.r.paint_blend(if self.kind == Kind::Model { self.pm.blend as u32 } else { 0 });
                            }
                        }
                        if self.mp.fill {
                            if let Some(o) = scene.obj(t.obj) {
                                let uv = modelpaint::face_uvs(o, t.face, Some((t.w, t.h)), scene.texel);
                                let pt = |k: usize| [uv[k][0] * t.w as f32, (1.0 - uv[k][1]) * t.h as f32];
                                for k in 1..uv.len().saturating_sub(1) {
                                    batch.push(Dab::tri([pt(0), pt(k), pt(k + 1)], if self.mp.erase { self.mp.strength } else { 1.0 }));
                                }
                            }
                        } else {
                            batch.push(Dab::brush(t.x, t.y, self.mp.size, self.mp.strength, self.mp.round));
                        }
                    }
                }
                if n >= 1 && st.last.is_none() && batch.is_empty() && self.r.painting_tex().is_none() {
                    let ray = self.ray(rect, p);
                    if self.picker.pick(scene, &st.world, &st.vis, ray.0, ray.1, &|o| o.is_mesh()).is_some() {
                        self.mp_warn();
                    }
                }
                st.last = Some(p);
            }
            self.mp_flush(&mut batch);
        }
        if released || !down {
            self.mp_finish_canvas(cx);
            if !st.before.is_empty() {
                self.mp.undo.push(st.before.drain().collect());
                if self.mp.undo.len() > 40 {
                    self.mp.undo.remove(0);
                }
                self.mp.strokes += 1;
            }
        } else {
            self.mp.stroke = Some(st);
        }
    }

    pub(super) fn paint_undo(&mut self, cx: &mut TabCtx) -> bool {
        let Some(list) = self.mp.undo.pop() else { return false };
        for (id, px) in list {
            if let Some(t) = cx.shared.texture(id).cloned() {
                cx.shared.update_texture(id, t.w, t.h, (*px).clone());
            }
        }
        crate::modules::notify_brief("Undid paint stroke");
        true
    }

    pub(super) fn paint_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        ui.separator();
        crate::theme::kit::Fold::new("Paint on model (3D)").show(ui, |ui| {
            ui.small("1. Select parts  2. Make paintable (unique UVs, one texture)  3. press M and drag on the model.");
            ui.horizontal(|ui| {
                ui.label("Size");
                crate::theme::kit::ComboBox::from_id_salt("mp_size").selected_text(format!("{} px", self.mp.tex_size)).width(70.0).show_ui(
                    ui,
                    |ui| {
                        for v in [64u32, 128, 256, 512, 1024] {
                            crate::theme::kit::selectable_value(ui, &mut self.mp.tex_size, v, format!("{v} px"));
                        }
                    },
                );
                ui.label("Name");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.mp.name).desired_width(70.0));
            });
            crate::forge_ui::toggle(ui, &mut self.mp.kids, "Include child parts", "");
            if crate::theme::btn_any(ui, "Unwrap + create texture")
                .on_hover_text("Atlas-unwraps the selected meshes into ONE new texture so paint never bleeds between faces")
                .clicked()
            {
                let mut ids = self.sel.objs.clone();
                if self.mp.kids {
                    let mut grew = true;
                    while grew {
                        grew = false;
                        let set: HashSet<ObjId> = ids.iter().copied().collect();
                        for o in &scene.objects {
                            if o.parent.is_some_and(|p| set.contains(&p)) && !set.contains(&o.id) {
                                ids.push(o.id);
                                grew = true;
                            }
                        }
                    }
                }
                let (sz, nm) = (self.mp.tex_size, if self.mp.name.trim().is_empty() { "skin".to_string() } else { self.mp.name.clone() });
                match modelpaint::make_paintable(scene, cx.shared, &ids, sz, &nm) {
                    Ok((m, _)) => {
                        self.active_mat = Some(m);
                        self.commit(scene, "make paintable");
                        self.set_tool(Tool::ModelPaint);
                        crate::modules::notify_brief(crate::pl(format!("Unwrapped {} part(s) into \"{nm}\" ({sz}px)", ids.len())));
                    }
                    Err(e) => crate::modules::notify_brief(format!("{e:#}")),
                }
            }
            ui.horizontal(|ui| {
                if crate::theme::kit::selectable_label(ui, self.tool == Tool::ModelPaint, "Paint tool [M]").clicked() {
                    self.set_tool(Tool::ModelPaint);
                }
                crate::ui::colour::button(ui, &mut self.paint_color);
            });
            ui.horizontal(|ui| {
                ui.label("Brush px");
                ui.add(crate::theme::drag_value(&mut self.mp.size).range(1.0..=32.0).speed(0.1));
                ui.label("Strength");
                ui.add(crate::theme::slider(&mut self.mp.strength, 0.05..=1.0));
            });
            ui.horizontal_wrapped(|ui| {
                crate::forge_ui::toggle(ui, &mut self.mp.erase, "Erase", "");
                crate::forge_ui::toggle(ui, &mut self.mp.mirror, "Mirror X", "");
                crate::forge_ui::toggle(ui, &mut self.mp.round, "Round", "");
                crate::forge_ui::toggle(ui, &mut self.mp.fill, "Fill face", "");
            });
            ui.small("Alt+click picks a colour. [ ] change brush size. Ctrl+Z undoes a stroke.");
            let tex = self.active_mat.and_then(|m| scene.mat(m)).and_then(|m| m.tex);
            if let Some(t) = tex {
                if crate::theme::btn(ui, "Fill texture with colour").clicked() {
                    if let Some(st) = cx.shared.texture(t).cloned() {
                        let c = self.paint_color.map(|v| (v * 255.0).round() as u8);
                        let mut px = (*st.rgba).clone();
                        for p in px.chunks_exact_mut(4) {
                            p.copy_from_slice(&[c[0], c[1], c[2], 255]);
                        }
                        self.mp.undo.push(vec![(t, st.rgba.clone())]);
                        cx.shared.update_texture(t, st.w, st.h, px);
                    }
                }
                if let Some(tid) = self.thumb(ui.ctx(), cx.shared, t) {
                    let side = ui.available_width().min(220.0);
                    let (r, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
                    ui.painter().image(tid, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    let pr = ui.painter_at(r);
                    let stroke = egui::Stroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 150));
                    let mut budget = 6000usize;
                    for id in self.sel.objs.iter() {
                        if let Some(o) = scene.obj(*id).filter(|o| o.is_mesh()) {
                            for f in &o.mesh.faces {
                                if budget == 0 {
                                    break;
                                }
                                budget -= 1;
                                if f.m.and_then(|m| scene.mat(m)).and_then(|m| m.tex) != Some(t) || f.tx.auto {
                                    continue;
                                }
                                let pts: Vec<egui::Pos2> =
                                    f.uv.iter().map(|u| pos2(r.min.x + u[0] * side, r.min.y + (1.0 - u[1]) * side)).collect();
                                pr.add(egui::Shape::closed_line(pts, stroke));
                            }
                        }
                    }
                    ui.small("Yellow outlines = where the selected faces live on the texture.");
                }
            } else {
                crate::theme::note(ui, crate::theme::Tone::Teal, "The active material has no texture.");
            }
        });
    }
}
