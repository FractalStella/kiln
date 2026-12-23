use super::sculptmesh::{self as sm, Kind as BK};
use super::*;
use eframe::egui::Rect;
use glam::Vec3;

pub struct Dragging {
    pub id: ObjId,
    pub drag: sm::Drag,
    pub start: Vec3,
    pub local: Vec3,
    pub plane_n: Vec3,
}

pub const SCULPT_LAYER: &str = "Sculpt layer ";

pub fn keep_layer(o: &mut Object, before: Vec<[f32; 3]>) -> bool {
    if before.len() != o.mesh.verts.len() {
        return false;
    }
    let sculpted = o.mesh.verts.clone();
    let name = (1..)
        .map(|k| format!("{SCULPT_LAYER}{k}"))
        .find(|n| !o.morphs.iter().any(|m| m.name == *n))
        .unwrap_or_else(|| SCULPT_LAYER.to_string());
    o.mesh_mut().verts = before;
    o.morphs.push(Morph { name, weight: 1.0, verts: sculpted });
    true
}

#[derive(Default)]
pub struct SculptState {
    pub pen: Option<f32>,
    pub airbrush: bool,
    drag: Option<Dragging>,
    memory: Option<sm::Stroke>,
    last: Option<(ObjId, Vec3)>,
    filter_strength: Option<f32>,
    seed: u32,
    boxing: Option<egui::Pos2>,
    layer_from: Option<(ObjId, Vec<[f32; 3]>)>,
    retopo_faces: Option<usize>,
}

impl BuildTab {
    pub(super) fn brush_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
        dt: f32,
    ) {
        let inr = ptr.filter(|p| rect.contains(*p));
        let hit = inr.and_then(|p| {
            let ray = self.ray(rect, p);
            self.tool_mesh(scene, ray)
        });
        if self.sculpt.boxing.is_none() && pressed && hovered && mods.shift && (mods.ctrl || mods.command) {
            self.sculpt.boxing = inr;
            self.painting = true;
            return;
        }
        if let Some(from) = self.sculpt.boxing {
            let to = ptr.unwrap_or(from);
            let area = Rect::from_two_pos(from, to);
            self.hud = "Release to hide what is inside the box. Alt+H shows everything".into();
            let corner = |x: f32, y: f32| {
                let (o, d) = self.ray(rect, egui::pos2(x, y));
                o + d.normalize_or_zero() * self.cam.dist * 0.5
            };
            let ring = [
                corner(area.min.x, area.min.y),
                corner(area.max.x, area.min.y),
                corner(area.max.x, area.max.y),
                corner(area.min.x, area.max.y),
            ];
            for k in 0..4 {
                helpers::line(&mut self.transient.lines_top, ring[k], ring[(k + 1) % 4], [1.0, 0.8, 0.3, 1.0]);
            }
            if released || !down {
                self.sculpt.boxing = None;
                self.painting = false;
                self.sculpt_hide_box(scene, rect, area);
            }
            return;
        }
        let b = self.brush.clone();
        let smoothing = mods.shift && b.kind != BK::Mask;
        let invert = mods.ctrl || mods.command || (mods.shift && b.kind == BK::Mask);
        let kind = if smoothing { BK::Smooth } else { b.kind };
        let marked = [("X", b.sym[0]), ("Y", b.sym[1]), ("Z", b.sym[2])].iter().filter(|a| a.1).map(|a| a.0).collect::<String>();
        self.hud = format!(
            "{} brush, size {:.2} m, strength {:.0}%{}   Ctrl reverses, Shift smooths, [ ] size",
            sm::KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.1),
            b.radius,
            b.strength * 100.0,
            if marked.is_empty() { String::new() } else { format!(", mirrored {marked}") }
        );
        if let (Some(h), None) = (&hit, &self.sculpt.drag) {
            let n = h.normal.normalize_or_zero();
            let t = n.cross(if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize_or_zero();
            let bt = n.cross(t);
            let r = b.radius;
            let pts: Vec<Vec3> = (0..=40)
                .map(|k| {
                    let a = k as f32 / 40.0 * std::f32::consts::TAU;
                    h.point + n * 0.004 + (t * a.cos() + bt * a.sin()) * r
                })
                .collect();
            for w in pts.windows(2) {
                helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.8, 0.3, 0.95]);
            }
            let world = scene.world_of(h.id);
            let back = world.inverse();
            for image in sm::images(&b).into_iter().skip(1) {
                let mirrored: Vec<Vec3> = pts.iter().map(|p| world.transform_point3(image.point(back.transform_point3(*p)))).collect();
                for w in mirrored.windows(2) {
                    helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.8, 0.3, 0.4]);
                }
            }
        }
        if let Some(id) = self.sel.active().or(hit.as_ref().map(|h| h.id)) {
            self.draw_mask(scene, id);
        }
        if pressed && hovered {
            if let Some(h) = &hit {
                if scene.obj(h.id).is_some() {
                    self.painting = true;
                    self.sculpt.last = None;
                    let w = scene.world_of(h.id);
                    let local = w.inverse().transform_point3(h.point);
                    let rl = b.radius / avg_scale(scene, h.id);
                    if let Some(o) = scene.obj(h.id) {
                        self.sculpt.memory = Some(sm::Stroke::start(&o.mesh));
                        if kind.drags() {
                            self.sculpt.drag = Some(Dragging {
                                id: h.id,
                                drag: sm::grab_start(&o.mesh, &b, kind, local, rl),
                                start: h.point,
                                local,
                                plane_n: self.cam.forward(),
                            });
                        }
                    }
                }
            }
        }
        if self.painting && down {
            if let Some(g) = &self.sculpt.drag {
                if let Some(p) = inr {
                    let (o, d) = self.ray(rect, p);
                    let den = d.dot(g.plane_n);
                    if den.abs() > 1e-5 {
                        let t = (g.start - o).dot(g.plane_n) / den;
                        let at = o + d * t;
                        let delta = scene.world_of(g.id).inverse().transform_vector3(at - g.start);
                        if let Some(ob) = scene.obj_mut(g.id) {
                            sm::grab_apply(ob.mesh_mut(), &g.drag, g.local, delta);
                        }
                        scene.touch();
                    }
                }
            } else {
                let spot = match (&hit, kind == BK::SnakeHook, self.sculpt.last, inr) {
                    (_, true, Some((id, last)), Some(p)) => {
                        let at = scene.world_of(id).transform_point3(last);
                        let (o, d) = self.ray(rect, p);
                        let ahead = self.cam.forward();
                        let den = d.dot(ahead);
                        (den.abs() > 1e-5).then(|| (id, o + d * ((at - o).dot(ahead) / den)))
                    }
                    (Some(h), _, _, _) => Some((h.id, h.point)),
                    _ => None,
                };
                if let Some((id, point)) = spot {
                    let local = scene.world_of(id).inverse().transform_point3(point);
                    let rl = b.radius / avg_scale(scene, id);
                    let pressure = if b.pressure { self.sculpt.pen.unwrap_or(1.0).clamp(0.02, 1.0) } else { 1.0 };
                    let previous = self.sculpt.last.filter(|l| l.0 == id).map(|l| l.1);
                    let moved = previous.map_or(f32::MAX, |p| p.distance(local));
                    let due = previous.is_none()
                        || (!kind.follows() && self.sculpt.airbrush)
                        || moved >= rl * b.spacing.clamp(0.02, 2.0)
                        || (kind.follows() && moved > rl * 0.01);
                    if due {
                        let travel = previous.map_or(Vec3::ZERO, |p| local - p);
                        let amount =
                            b.strength * pressure * rl.max(0.05) * if self.sculpt.airbrush { dt.clamp(0.0, 0.05) * 2.0 } else { 0.07 };
                        let stamp = sm::Stamp {
                            center: if kind == BK::SnakeHook { previous.unwrap_or(local) } else { local },
                            radius: rl,
                            amount,
                            invert,
                            travel: travel * pressure,
                        };
                        if let (Some(o), Some(memory)) = (scene.obj_mut(id), self.sculpt.memory.as_mut()) {
                            let m = o.mesh_mut();
                            if b.dynamic && !matches!(kind, BK::Mask | BK::Smooth) {
                                if sm::refine(m, stamp.center, rl, b.detail / 1.0) > 0 {
                                    memory.base = m.verts.iter().map(|p| Vec3::from(*p)).collect();
                                    o.morphs.clear();
                                }
                            }
                            sm::stroke(o.mesh_mut(), &b, kind, stamp, memory);
                        }
                        self.sculpt.last = Some((id, local));
                        scene.touch();
                    }
                }
            }
        }
        if released && self.painting {
            self.painting = false;
            self.sculpt.drag = None;
            self.sculpt.memory = None;
            self.sculpt.last = None;
            if let Some(id) = self.sel.active() {
                if let Some(o) = scene.obj_mut(id) {
                    o.fix_morphs();
                }
            }
            self.commit(scene, "sculpt mesh");
        }
        if hit.is_none() && !self.painting {
            if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                if !o.is_mesh() {
                    self.hud = "Pick a mesh object first (Select tool), then sculpt it".into();
                }
            }
        }
    }

    fn sculpt_hide_box(&mut self, scene: &mut BuildScene, rect: Rect, area: Rect) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            crate::modules::notify_brief("Select the mesh to hide parts of");
            return;
        };
        if area.width() < 3.0 || area.height() < 3.0 {
            return;
        }
        let w = scene.world_of(id);
        let size = glam::Vec2::new(rect.width(), rect.height());
        let local = area.translate(-rect.min.to_vec2());
        let camera = self.cam.clone();
        let Some(o) = scene.obj_mut(id) else { return };
        let inside: Vec<bool> = o
            .mesh
            .verts
            .iter()
            .map(|p| {
                let (s, _, ok) = camera.project(w.transform_point3(Vec3::from(*p)), size);
                ok && local.contains(egui::pos2(s.x, s.y))
            })
            .collect();
        let hide: Vec<usize> =
            o.mesh.faces.iter().enumerate().filter(|(_, f)| !f.hidden && f.v.iter().all(|&v| inside[v as usize])).map(|(i, _)| i).collect();
        if hide.is_empty() {
            crate::modules::notify_brief("No whole face is inside that box");
            return;
        }
        let m = o.mesh_mut();
        for i in &hide {
            m.faces[*i].hidden = true;
        }
        self.mk.hidden_on = Some(id);
        scene.touch();
        self.key = (scene.sgen, scene.xgen);
        self.picker.invalidate();
    }

    fn draw_mask(&mut self, scene: &BuildScene, id: ObjId) {
        let Some(o) = scene.obj(id).filter(|o| o.is_mesh()) else { return };
        if o.mesh.group(sm::MASK).is_none() {
            return;
        }
        let mask = sm::mask_of(&o.mesh);
        let w = scene.world_of(id);
        let normals = sm::vertex_normals(&o.mesh);
        let lift = (o.mesh.bounds().max - o.mesh.bounds().min).length() * 0.0015;
        for (_, a, b, c) in o.mesh.visible_triangles().into_iter().take(60_000) {
            let corners = [a, b, c];
            if corners.iter().all(|&v| mask[v as usize] < 0.01) {
                continue;
            }
            for v in corners {
                let p = Vec3::from(o.mesh.verts[v as usize]) + normals[v as usize] * lift;
                self.transient
                    .tris
                    .push(helpers::HVert { pos: w.transform_point3(p).to_array(), col: [0.02, 0.02, 0.03, mask[v as usize] * 0.72] });
            }
        }
    }

    pub(super) fn brush_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, l, tip) in sm::KINDS {
                    if crate::theme::kit::selectable_label(ui, self.brush.kind == k, l).on_hover_text(tip).clicked() {
                        self.brush.kind = k;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Size");
                ui.add(crate::theme::drag_value(&mut self.brush.radius).speed(0.005).range(0.01..=50.0).suffix(" m"));
                ui.label("Strength");
                ui.add(crate::theme::slider(&mut self.brush.strength, 0.02..=1.0).show_value(false));
                ui.label("Falloff");
                let now = sm::Falloff::ALL.iter().find(|f| f.0 == self.brush.falloff).map_or("", |f| f.1);
                crate::theme::kit::ComboBox::from_id_salt("sculpt_falloff").selected_text(now).width(80.0).show_ui(ui, |ui| {
                    for (f, l) in sm::Falloff::ALL {
                        crate::theme::kit::selectable_value(ui, &mut self.brush.falloff, f, l);
                    }
                });
                ui.label("Spacing");
                ui.add(crate::theme::drag_value(&mut self.brush.spacing).speed(0.005).range(0.02..=2.0))
                    .on_hover_text("How far the brush travels between dabs, in brush sizes");
                crate::forge_ui::toggle(ui, &mut self.sculpt.airbrush, "Airbrush", "Keeps building while you hold still");
                crate::forge_ui::toggle(ui, &mut self.brush.pressure, "Pen pressure", "Pressing harder on a pen makes a stronger stroke");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Mirror");
                for (k, l) in gizmo::AXIS_NAMES.into_iter().enumerate() {
                    if crate::theme::kit::selectable_label(ui, self.brush.sym[k], l).clicked() {
                        self.brush.sym[k] = !self.brush.sym[k];
                    }
                }
                ui.label("Radial");
                ui.add(crate::theme::drag_value(&mut self.brush.radial).range(1..=64).speed(0.05))
                    .on_hover_text("Repeats the stroke round an axis. 1 is off");
                if self.brush.radial > 1 {
                    for (k, l) in gizmo::AXIS_NAMES.into_iter().enumerate() {
                        if crate::theme::kit::selectable_label(ui, self.brush.radial_axis == k, l).clicked() {
                            self.brush.radial_axis = k;
                        }
                    }
                }
                ui.separator();
                crate::forge_ui::toggle(ui, &mut self.brush.dynamic, "Dynamic detail", "Adds triangles under the brush as you sculpt");
                if self.brush.dynamic {
                    ui.add(crate::theme::drag_value(&mut self.brush.detail).speed(0.001).range(0.002..=5.0).suffix(" m"))
                        .on_hover_text("Edge length to aim for");
                }
                ui.separator();
                ui.label("Voxel");
                ui.add(crate::theme::drag_value(&mut self.brush.voxel).speed(0.001).range(0.005..=5.0).suffix(" m"));
                if crate::theme::btn_any(ui, "Remesh")
                    .on_hover_text("Rebuilds the selected mesh into even quads at this size. Shape keys and UVs are lost")
                    .clicked()
                {
                    self.sculpt_remesh(scene);
                }
                ui.separator();
                let mut target = self.sculpt.retopo_faces.unwrap_or(2000);
                ui.add(crate::theme::drag_value(&mut target).speed(20.0).range(24..=200_000).suffix(" faces"));
                self.sculpt.retopo_faces = Some(target);
                if crate::theme::btn_any(ui, "Retopologise")
                    .on_hover_text("Adds a new even-quad copy with about this many faces, laid on the original. The original stays, hidden")
                    .clicked()
                {
                    self.sculpt_retopo(scene, target);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Mask");
                let mut act = None;
                for (k, l) in [(0u8, "Clear"), (1, "Fill"), (2, "Invert"), (3, "Soften")] {
                    if crate::theme::btn_any(ui, l).clicked() {
                        act = Some(k);
                    }
                }
                if let Some(k) = act {
                    self.sculpt_edit(scene, "mask", |m| match k {
                        0 => sm::mask_all(m, 0.0),
                        1 => sm::mask_all(m, 1.0),
                        2 => sm::mask_invert(m),
                        _ => sm::mask_blur(m),
                    });
                }
                ui.separator();
                ui.label("Whole mesh");
                let mut strength = self.sculpt.filter_strength.unwrap_or(0.5);
                ui.add(crate::theme::drag_value(&mut strength).speed(0.01).range(0.01..=1.0)).on_hover_text("How strong each press is");
                self.sculpt.filter_strength = Some(strength);
                let mut picked = None;
                for (f, l) in sm::FILTERS {
                    if crate::theme::btn_any(ui, l).clicked() {
                        picked = Some(f);
                    }
                }
                if let Some(f) = picked {
                    self.sculpt.seed += 1;
                    let seed = self.sculpt.seed;
                    self.sculpt_edit(scene, "mesh filter", |m| sm::filter(m, f, strength, seed));
                }
            });
            self.layer_rows(ui, scene);
            self.multires_rows(ui, scene);
        });
    }

    fn layer_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else { return };
        let open = self.sculpt.layer_from.as_ref().is_some_and(|l| l.0 == id);
        let mut act = 0;
        ui.horizontal_wrapped(|ui| {
            ui.label("Layers");
            if open {
                if crate::theme::btn(ui, "Keep as layer")
                    .on_hover_text("What you sculpted since Start becomes a layer with its own strength")
                    .clicked()
                {
                    act = 2;
                }
                if crate::theme::btn(ui, "Drop it").on_hover_text("Keeps the strokes in the mesh without making a layer").clicked() {
                    act = 3;
                }
            } else if crate::theme::btn(ui, "Start layer")
                .on_hover_text("Sculpt, then keep the change as a layer you can fade or delete")
                .clicked()
            {
                act = 1;
            }
        });
        let layers: Vec<usize> = scene
            .obj(id)
            .map(|o| (0..o.morphs.len()).filter(|i| o.morphs[*i].name.starts_with(SCULPT_LAYER)).collect())
            .unwrap_or_default();
        let (mut changed, mut gone) = (false, None);
        for i in layers {
            let Some(o) = scene.obj_mut(id) else { break };
            let m = &mut o.morphs[i];
            ui.horizontal(|ui| {
                ui.label(&m.name);
                let slider = ui.add(crate::theme::slider(&mut m.weight, 0.0..=1.0));
                changed |= slider.drag_stopped() || (slider.changed() && !slider.dragged());
                if crate::theme::icon_btn(ui, "delete", "Delete this layer").clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone
            && let Some(o) = scene.obj_mut(id)
        {
            o.morphs.remove(i);
            changed = true;
        }
        match act {
            1 => self.sculpt.layer_from = scene.obj(id).map(|o| (id, o.mesh.verts.clone())),
            2 => {
                if let (Some((_, before)), Some(o)) = (self.sculpt.layer_from.take(), scene.obj_mut(id)) {
                    if keep_layer(o, before) {
                        changed = true;
                    } else {
                        crate::modules::notify_brief(
                            "The mesh gained or lost points (dynamic detail or remesh), so no layer could be made",
                        );
                    }
                }
            }
            3 => self.sculpt.layer_from = None,
            _ => {}
        }
        if changed {
            scene.touch();
            self.commit(scene, "sculpt layer");
        }
    }

    fn sculpt_edit(&mut self, scene: &mut BuildScene, what: &'static str, change: impl FnOnce(&mut emesh::EMesh)) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh())) else {
            crate::modules::notify_brief("Select a mesh first");
            return;
        };
        if let Some(o) = scene.obj_mut(id) {
            change(o.mesh_mut());
            o.fix_morphs();
        }
        scene.touch();
        self.commit(scene, what);
    }

    pub(super) fn sculpt_retopo(&mut self, scene: &mut BuildScene, faces: usize) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())) else {
            crate::modules::notify_brief("Select a mesh with faces first");
            return;
        };
        let Some(original) = scene.obj(id).cloned() else { return };
        match voxel::retopology(&original.mesh, faces) {
            Err(why) => crate::modules::notify_brief(format!("{why:#}")),
            Ok(mut made) => {
                let material = original.mesh.faces.first().and_then(|f| f.m);
                for f in &mut made.faces {
                    f.m = material;
                }
                let count = made.faces.len();
                let new_id = scene.add_mesh_object(&format!("{} retopo", original.name), made);
                if let Some(copy) = scene.obj_mut(new_id) {
                    (copy.pos, copy.rot, copy.scl, copy.parent) = (original.pos, original.rot, original.scl, original.parent);
                }
                if let Some(o) = scene.obj_mut(id) {
                    o.visible = false;
                }
                self.sel.clear_sub();
                self.sel.set_objs(vec![new_id], scene);
                self.sel.touch();
                scene.touch();
                self.commit(scene, "retopologise");
                crate::modules::notify_brief(format!("Made a {count} face copy; the original is hidden"));
            }
        }
    }

    pub(super) fn sculpt_remesh(&mut self, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())) else {
            crate::modules::notify_brief("Select a mesh with faces first");
            return;
        };
        let Some(o) = scene.obj(id) else { return };
        match voxel::Field::of_mesh(&o.mesh, self.brush.voxel) {
            Err(why) => crate::modules::notify_brief(format!("{why:#}")),
            Ok(field) => {
                let mut made = field.surface();
                let material = o.mesh.faces.first().and_then(|f| f.m);
                if made.faces.is_empty() {
                    crate::modules::notify_brief("Nothing came out: is the mesh closed, and the voxel size smaller than it?");
                    return;
                }
                meshtools::smooth(&mut made, None, 0.4);
                for f in &mut made.faces {
                    f.m = material;
                }
                let faces = made.faces.len();
                if let Some(o) = scene.obj_mut(id) {
                    *o.mesh_mut() = made;
                    o.morphs.clear();
                    o.skin = None;
                }
                self.sel.clear_sub();
                self.sel.touch();
                scene.touch();
                self.commit(scene, "remesh");
                crate::modules::notify_brief(crate::util::text::pl(format!("Remeshed into {faces} face(s)")));
            }
        }
    }
}
fn avg_scale(scene: &BuildScene, id: ObjId) -> f32 {
    scene.obj(id).map_or(1.0, |o| (o.scl[0] * o.scl[1] * o.scl[2]).abs().cbrt().max(1e-3))
}
