use super::*;
use egui::{Align2, Color32, Pos2, Rect, pos2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Overlays {
    pub orientation: bool,
    pub face_normals: bool,
    pub vert_normals: bool,
    pub normal_size: f32,
    pub edge_len: bool,
    pub face_area: bool,
    pub wire: bool,
    pub stats: bool,
}
impl Default for Overlays {
    fn default() -> Self {
        Overlays {
            orientation: false,
            face_normals: false,
            vert_normals: false,
            normal_size: 0.15,
            edge_len: false,
            face_area: false,
            wire: false,
            stats: false,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Note {
    pub points: Vec<[f32; 3]>,
    pub color: [f32; 3],
}

pub struct Walk {
    cam: camera::Cam,
    last: Option<Pos2>,
    speed: f32,
}

pub fn counts(scene: &BuildScene, sel: &Sel) -> Vec<String> {
    let shown = scene.effective_visible();
    let meshes: Vec<&Object> = scene.objects.iter().enumerate().filter(|(i, o)| shown[*i] && o.is_mesh()).map(|(_, o)| o).collect();
    let verts: usize = meshes.iter().map(|o| o.mesh.verts.len()).sum();
    let faces: usize = meshes.iter().map(|o| o.mesh.faces.len()).sum();
    let tris: usize = meshes.iter().map(|o| o.mesh.tri_count()).sum();
    let mut out = vec![
        format!("Objects {} of {}", sel.objs.len(), scene.objects.len()),
        format!("Vertices {verts}"),
        format!("Faces {faces}"),
        format!("Triangles {tris}"),
    ];
    if sel.mode != Mode::Object {
        if let Some(o) = sel.active().and_then(|i| scene.obj(i)) {
            out.push(format!(
                "Selected {} of {} {}",
                sel.sub_count(),
                match sel.mode {
                    Mode::Vertex => o.mesh.verts.len(),
                    Mode::Edge => o.mesh.all_edges().len(),
                    _ => o.mesh.faces.len(),
                },
                match sel.mode {
                    Mode::Vertex => "vertices",
                    Mode::Edge => "edges",
                    _ => "faces",
                }
            ));
        }
    }
    out
}

pub fn inside_lasso(path: &[Pos2], p: Pos2) -> bool {
    path.len() > 2 && crate::geom::inside_polygon([p.x, p.y], path.iter().map(|q| [q.x, q.y]))
}

impl BuildTab {
    pub(super) fn overlay_geometry(&mut self, scene: &BuildScene) {
        if !self.view.helpers {
            return;
        }
        for note in &scene.notes {
            let c = [note.color[0], note.color[1], note.color[2], 1.0];
            for w in note.points.windows(2) {
                helpers::line(&mut self.transient.lines_top, Vec3::from(w[0]), Vec3::from(w[1]), c);
            }
        }
        if self.kind != Kind::Model {
            return;
        }
        let o = self.mk.over;
        if !(o.orientation || o.face_normals || o.vert_normals || o.wire) {
            return;
        }
        let (world, shown) = (scene.world_matrices(), scene.effective_visible());
        let eye = self.cam.eye();
        let ahead = self.cam.forward();
        let flat = self.cam.is_ortho();
        let mut budget = 120_000usize;
        let edited = (self.sel.mode != Mode::Object).then(|| self.sel.active()).flatten();
        for (i, obj) in scene.objects.iter().enumerate() {
            if !shown[i] || !obj.is_mesh() || obj.mesh.faces.is_empty() || budget == 0 {
                continue;
            }
            let w = world[i];
            let m = &obj.mesh;
            if o.orientation {
                for (fi, a, b, c) in m.visible_triangles().into_iter().take(budget.min(40_000)) {
                    let p = [a, b, c].map(|v| w.transform_point3(Vec3::from(m.verts[v as usize])));
                    let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                    let toward = if flat { -ahead } else { (eye - p[0]).normalize_or_zero() };
                    let front = normal.dot(toward) >= 0.0;
                    let colour = if front { [0.2, 0.42, 0.95, 0.42] } else { [0.95, 0.2, 0.18, 0.55] };
                    let lift = toward * self.cam.pixel_scale(p[0], self.vp_rect.height()) * 0.6;
                    let _ = fi;
                    for q in p {
                        self.transient.tris.push(helpers::HVert { pos: (q + lift).to_array(), col: colour });
                    }
                    budget = budget.saturating_sub(1);
                }
            }
            if o.wire && edited != Some(obj.id) {
                for e in m.all_edges().into_iter().take(budget) {
                    helpers::line(
                        &mut self.transient.lines,
                        w.transform_point3(Vec3::from(m.verts[e.0 as usize])),
                        w.transform_point3(Vec3::from(m.verts[e.1 as usize])),
                        [0.05, 0.05, 0.05, 0.75],
                    );
                    budget = budget.saturating_sub(1);
                }
            }
            let chosen = edited == Some(obj.id) || (edited.is_none() && self.sel.objs.contains(&obj.id));
            if !chosen {
                continue;
            }
            let turn = w.inverse().transpose();
            if o.face_normals {
                for f in m.faces.iter().filter(|f| !f.hidden).take(8000) {
                    let at = w.transform_point3(m.face_center(f));
                    let n = turn.transform_vector3(m.face_normal(f)).normalize_or_zero();
                    helpers::line(&mut self.transient.lines_top, at, at + n * o.normal_size, [0.35, 0.85, 0.95, 1.0]);
                }
            }
            if o.vert_normals {
                for (v, n) in meshplus::vertex_normals(m).into_iter().enumerate().take(8000) {
                    let at = w.transform_point3(Vec3::from(m.verts[v]));
                    helpers::line(
                        &mut self.transient.lines_top,
                        at,
                        at + turn.transform_vector3(n).normalize_or_zero() * o.normal_size,
                        [0.55, 0.55, 1.0, 1.0],
                    );
                }
            }
        }
    }

    pub(super) fn overlay_labels(&mut self, scene: &BuildScene, rect: Rect, painter: &egui::Painter) {
        if self.kind != Kind::Model || !self.view.helpers {
            return;
        }
        let o = self.mk.over;
        let size = Vec2::new(rect.width(), rect.height());
        let label = |this: &BuildTab, at: Vec3, text: String, colour: Color32| {
            let (s, _, ok) = this.cam.project(at, size);
            if !ok {
                return;
            }
            let at = pos2(rect.min.x + s.x, rect.min.y + s.y);
            if !rect.contains(at) {
                return;
            }
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(crate::theme::text::SMALL), colour);
            let area = Align2::CENTER_CENTER.anchor_size(at, galley.size());
            painter.rect_filled(area.expand(2.0), 3.0, crate::theme::a(crate::theme::SHADOW, 170));
            painter.galley(area.min, galley, colour);
        };
        if (o.edge_len || o.face_area) && self.sel.mode != Mode::Object {
            if let Some(obj) = self.sel.active().and_then(|i| scene.obj(i)).filter(|x| x.is_mesh()) {
                let w = scene.world_of(obj.id);
                let m = &obj.mesh;
                let verts = self.sel.sel_verts(m);
                if o.edge_len {
                    let mut edges: Vec<emesh::Edge> = if self.sel.mode == Mode::Edge {
                        self.sel.edges.iter().copied().collect()
                    } else {
                        emesh::edges_of_verts(m, &verts).into_iter().collect()
                    };
                    edges.sort_unstable();
                    for e in edges.into_iter().take(200) {
                        let (a, b) =
                            (w.transform_point3(Vec3::from(m.verts[e.0 as usize])), w.transform_point3(Vec3::from(m.verts[e.1 as usize])));
                        label(self, (a + b) * 0.5, format!("{:.3} m", a.distance(b)), crate::theme::DECORATION);
                    }
                }
                if o.face_area {
                    let mut faces: Vec<usize> = if self.sel.mode == Mode::Face {
                        self.sel.faces.iter().copied().collect()
                    } else {
                        emesh::faces_of_verts(m, &verts, true).into_iter().collect()
                    };
                    faces.sort_unstable();
                    for fi in faces.into_iter().take(200) {
                        let Some(f) = m.faces.get(fi) else { continue };
                        let p: Vec<Vec3> = f.v.iter().map(|&v| w.transform_point3(Vec3::from(m.verts[v as usize]))).collect();
                        let area: Vec3 = (0..p.len()).map(|k| p[k].cross(p[(k + 1) % p.len()])).sum();
                        label(
                            self,
                            p.iter().sum::<Vec3>() / p.len() as f32,
                            format!("{:.3} m²", area.length() * 0.5),
                            crate::theme::TEXT_SECONDARY,
                        );
                    }
                }
            }
        }
        if o.stats {
            let lines = counts(scene, &self.sel);
            for (i, line) in lines.iter().enumerate() {
                let at = pos2(rect.min.x + 12.0, rect.min.y + 34.0 + i as f32 * 16.0);
                let galley = painter.layout_no_wrap(line.clone(), egui::FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT);
                painter.rect_filled(
                    Rect::from_min_size(at, galley.size()).expand2(egui::vec2(4.0, 1.0)),
                    3.0,
                    crate::theme::a(crate::theme::SHADOW, 140),
                );
                painter.galley(at, galley, crate::theme::TEXT);
            }
        }
    }

    pub(super) fn overlay_menu(&mut self, ui: &mut egui::Ui) {
        let o = &mut self.mk.over;
        crate::theme::section(ui, "Measurements and checks");
        crate::ui::menu::check(ui, &mut o.stats, "Statistics").on_hover_text("Counts in the corner of the view");
        crate::ui::menu::check(ui, &mut o.orientation, "Face orientation")
            .on_hover_text("Blue faces point at you, red ones point away and will look hollow in the game");
        crate::ui::menu::check(ui, &mut o.wire, "Wire over solid").on_hover_text("Every edge drawn over the shaded model");
        crate::ui::menu::check(ui, &mut o.face_normals, "Face normals").on_hover_text("A line out of each face of the selection");
        crate::ui::menu::check(ui, &mut o.vert_normals, "Vertex normals").on_hover_text("A line out of each vertex of the selection");
        if o.face_normals || o.vert_normals {
            ui.horizontal(|ui| {
                ui.label("Normal length");
                ui.add(crate::theme::drag_value(&mut o.normal_size).speed(0.005).range(0.01..=10.0).suffix(" m"));
            });
        }
        crate::ui::menu::check(ui, &mut o.edge_len, "Edge lengths").on_hover_text("In edit mode, on the selected edges");
        crate::ui::menu::check(ui, &mut o.face_area, "Face areas").on_hover_text("In edit mode, on the selected faces");
    }

    pub(super) fn annotate_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        self.hud = format!("Draw notes on the model. Ctrl drag rubs them out   ·   {} stroke(s)", scene.notes.len());
        if pressed && hovered {
            self.painting = true;
            self.mk.noting = true;
            if !(mods.ctrl || mods.command) {
                scene.notes.push(Note { points: vec![], color: self.mk.note_color.unwrap_or([0.25, 0.9, 0.55]) });
            }
        }
        if !self.mk.noting {
            return;
        }
        if down {
            if let Some(p) = ptr {
                if mods.ctrl || mods.command {
                    let size = Vec2::new(rect.width(), rect.height());
                    let camera = self.cam.clone();
                    let near = |q: &[f32; 3]| {
                        let (s, _, ok) = camera.project(Vec3::from(*q), size);
                        ok && pos2(s.x + rect.min.x, s.y + rect.min.y).distance(p) < 12.0
                    };
                    let before = scene.notes.len();
                    scene.notes.retain(|n| !n.points.iter().any(near));
                    if scene.notes.len() != before {
                        scene.touch();
                    }
                } else {
                    let ray = self.ray(rect, p);
                    let at = self.pick_obj(scene, ray).map(|h| h.point + h.normal.normalize_or_zero() * 0.005).or_else(|| {
                        let ahead = self.cam.forward();
                        let slope = ray.1.dot(ahead);
                        (slope.abs() > 1e-5).then(|| ray.0 + ray.1 * ((self.cam.target - ray.0).dot(ahead) / slope))
                    });
                    if let (Some(at), Some(note)) = (at, scene.notes.last_mut()) {
                        if note.points.last().is_none_or(|l| Vec3::from(*l).distance(at) > 0.001) {
                            note.points.push(at.to_array());
                            scene.touch();
                        }
                    }
                }
            }
        }
        if released || !down && !pressed {
            self.mk.noting = false;
            self.painting = false;
            scene.notes.retain(|n| n.points.len() > 1);
            scene.touch();
            self.commit(scene, "annotate");
        }
    }

    pub(super) fn annotate_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let mut colour = self.mk.note_color.unwrap_or([0.25, 0.9, 0.55]);
        ui.horizontal(|ui| {
            ui.label("Colour");
            if crate::theme::kit::color_edit_button_rgb(ui, &mut colour).changed() {
                self.mk.note_color = Some(colour);
            }
            if crate::theme::btn_if(ui, !scene.notes.is_empty(), crate::theme::danger("Clear all notes"))
                .on_disabled_hover_text("There are none")
                .clicked()
            {
                scene.notes.clear();
                scene.touch();
                self.commit(scene, "clear notes");
            }
        });
    }

    pub(super) fn lasso_select(&mut self, scene: &mut BuildScene, rect: Rect, path: &[Pos2], add: bool) {
        let size = Vec2::new(rect.width(), rect.height());
        let camera = self.cam.clone();
        let inside = |p: Vec3| {
            let (s, _, ok) = camera.project(p, size);
            ok && inside_lasso(path, pos2(s.x + rect.min.x, s.y + rect.min.y))
        };
        if self.sel.mode == Mode::Object {
            let w = scene.world_matrices();
            let shown = scene.effective_visible();
            let hit: Vec<ObjId> = scene
                .objects
                .iter()
                .enumerate()
                .filter(|(i, o)| {
                    shown[*i]
                        && !o.locked
                        && if o.is_mesh() && !o.mesh.verts.is_empty() {
                            o.mesh.verts.iter().any(|p| inside(w[*i].transform_point3(Vec3::from(*p))))
                        } else {
                            inside(w[*i].transform_point3(Vec3::ZERO))
                        }
                })
                .map(|(_, o)| o.id)
                .collect();
            let mut all = if add { self.sel.objs.clone() } else { vec![] };
            for id in hit {
                if !all.contains(&id) {
                    all.push(id);
                }
            }
            self.sel.set_objs(all, scene);
            return;
        }
        let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) else { return };
        let w = scene.world_of(o.id);
        let m = o.mesh.clone();
        let id = o.id;
        let through = self.view.xray;
        let mut seen = vec![false; m.verts.len()];
        let gone = model_ops::hidden_only(&m);
        for (v, p) in m.verts.iter().enumerate() {
            seen[v] = !gone.contains(&(v as u32)) && inside(w.transform_point3(Vec3::from(*p)));
        }
        if !through && m.faces.len() < 20_000 {
            let normals = meshplus::vertex_normals(&m);
            let turn = w.inverse().transpose();
            let eye = camera.eye();
            let ahead = camera.forward();
            let flat = camera.is_ortho();
            for v in 0..m.verts.len() {
                if seen[v] {
                    let at = w.transform_point3(Vec3::from(m.verts[v]));
                    let toward = if flat { -ahead } else { eye - at };
                    if turn.transform_vector3(normals[v]).dot(toward) < 0.0 {
                        seen[v] = false;
                    }
                }
            }
        }
        let _ = id;
        if !add {
            self.sel.clear_sub();
        }
        match self.sel.mode {
            Mode::Vertex => self.sel.verts.extend((0..m.verts.len() as u32).filter(|&v| seen[v as usize])),
            Mode::Edge => self.sel.edges.extend(m.all_edges().into_iter().filter(|e| seen[e.0 as usize] && seen[e.1 as usize])),
            Mode::Face => self
                .sel
                .faces
                .extend(m.faces.iter().enumerate().filter(|(_, f)| !f.hidden && f.v.iter().all(|&v| seen[v as usize])).map(|(i, _)| i)),
            Mode::Object => {}
        }
        self.sel.touch();
    }

    pub(super) fn start_walk(&mut self) {
        if self.cam.view != ViewName::Persp {
            self.cam.free();
        }
        self.cam.flat = false;
        self.cam.through = None;
        self.mk.walk = Some(Walk { cam: self.cam.clone(), last: None, speed: 4.0 });
        crate::modules::notify_brief(
            "Walk: move the mouse to look, W A S D to move, Q and E down and up, wheel for speed, click to stay, Esc to go back",
        );
    }

    pub(super) fn walk_step(&mut self, ctx: &egui::Context, dt: f32) -> bool {
        let Some(mut walk) = self.mk.walk.take() else { return false };
        let (at, wheel, pressed, cancel, fast, keys) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum::<f32>(),
                i.pointer.button_pressed(egui::PointerButton::Primary) || i.key_pressed(egui::Key::Enter),
                i.pointer.button_pressed(egui::PointerButton::Secondary) || i.key_pressed(egui::Key::Escape),
                i.modifiers.shift,
                [egui::Key::W, egui::Key::S, egui::Key::D, egui::Key::A, egui::Key::E, egui::Key::Q].map(|k| i.key_down(k)),
            )
        });
        if cancel {
            self.cam = walk.cam;
            return true;
        }
        if pressed {
            return true;
        }
        walk.speed = (walk.speed * 1.2f32.powf(wheel)).clamp(0.1, 200.0);
        if let (Some(p), Some(last)) = (at, walk.last) {
            let d = p - last;
            let eye = self.cam.eye();
            self.cam.yaw -= d.x * 0.004;
            self.cam.pitch = (self.cam.pitch + d.y * 0.004).clamp(-1.54, 1.54);
            let dir = Vec3::new(self.cam.pitch.cos() * self.cam.yaw.sin(), self.cam.pitch.sin(), self.cam.pitch.cos() * self.cam.yaw.cos());
            self.cam.target = eye - dir * self.cam.dist;
        }
        walk.last = at;
        let axis = |a: bool, b: bool| (a as i32 - b as i32) as f32;
        let motion = Vec3::new(axis(keys[2], keys[3]), axis(keys[4], keys[5]), axis(keys[0], keys[1]));
        if motion != Vec3::ZERO {
            self.cam.fly(motion.normalize() * walk.speed * if fast { 3.0 } else { 1.0 } * dt.clamp(0.001, 0.1));
        }
        self.hud = format!("Walking at {:.1} m/s   ·   click to stay here, Esc to go back", walk.speed);
        self.mk.walk = Some(walk);
        ctx.request_repaint();
        true
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/viewtools/tests.rs"]
mod tests;
