use super::*;
use egui::{Pos2, Rect};
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OpenKind {
    Door,
    Window,
    Passage,
}
#[derive(Clone, Debug)]
pub struct Opening {
    pub kind: OpenKind,
    pub w: f32,
    pub h: f32,
    pub sill: f32,
    pub fill: bool,
}
impl Default for Opening {
    fn default() -> Self {
        Opening { kind: OpenKind::Door, w: 0.9, h: 2.1, sill: 0.0, fill: true }
    }
}
impl Opening {
    pub fn set_kind(&mut self, k: OpenKind) {
        self.kind = k;
        match k {
            OpenKind::Door => {
                self.w = 0.9;
                self.h = 2.1;
                self.sill = 0.0;
            }
            OpenKind::Window => {
                self.w = 1.2;
                self.h = 1.1;
                self.sill = 0.9;
            }
            OpenKind::Passage => {
                self.w = 1.6;
                self.h = 2.4;
                self.sill = 0.0;
            }
        }
    }
}
#[derive(Clone)]
pub struct BrushDrag {
    id: ObjId,
    axis: usize,
    side: f32,
    mesh: Arc<emesh::EMesh>,
    w: Mat4,
    from: f32,
    mn: Vec3,
    mx: Vec3,
}

pub(super) fn unit_box() -> emesh::EMesh {
    let mut m = emesh::make_box(1.0, 1.0, 1.0);
    let b = m.bounds();
    let c = (b.min + b.max) * 0.5;
    let s = (b.max - b.min).max(Vec3::splat(1e-4));
    for p in m.verts.iter_mut() {
        *p = ((emesh::v3(*p) - c) / s).to_array();
    }
    m
}
fn box_lines(out: &mut Vec<HVert>, m: Mat4, c: [f32; 4]) {
    let k = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z) * 0.5);
    let p = [
        k(-1., -1., -1.),
        k(1., -1., -1.),
        k(1., 1., -1.),
        k(-1., 1., -1.),
        k(-1., -1., 1.),
        k(1., -1., 1.),
        k(1., 1., 1.),
        k(-1., 1., 1.),
    ];
    for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7)] {
        helpers::line(out, p[a], p[b], c);
    }
}
fn line_ray(o: Vec3, d: Vec3, ray: (Vec3, Vec3)) -> Option<f32> {
    let (p, r) = ray;
    let w = o - p;
    let (a, b, c, dd, e) = (d.dot(d), d.dot(r), r.dot(r), d.dot(w), r.dot(w));
    let den = a * c - b * b;
    if den.abs() < 1e-8 {
        return None;
    }
    Some((b * e - c * dd) / den)
}

impl BuildTab {
    fn opening_at(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<(ObjId, Mat4, Vec3, Vec3)> {
        let h = self.tool_mesh(scene, ray)?;
        let n = Vec3::new(h.normal.x, 0.0, h.normal.z);
        if n.length() < 0.5 {
            return None;
        }
        let n = n.normalize();
        if scene.obj(h.id).is_some_and(|o| o.cutter) {
            return None;
        }
        let t = Vec3::Y.cross(n).normalize();
        let floor = scene.obj(h.id).map_or(0.0, |o| ops::world_box(o, scene.world_of(h.id)).0.y);
        let g = (scene.grid * 0.5).max(0.05);
        let along = h.point.dot(t);
        let snapped = if self.snap { (along / g).round() * g } else { along };
        let o = &self.opening;
        let c = h.point + t * (snapped - along);
        let c = Vec3::new(c.x, floor + o.sill + o.h * 0.5, c.z);
        let m = Mat4::from_cols((t * o.w).extend(0.0), (Vec3::Y * o.h).extend(0.0), (n * 1.0).extend(0.0), c.extend(1.0));
        Some((h.id, m, t, n))
    }
    pub(super) fn opening_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object);
        let Some(p) = ptr else { return };
        let Some((target, m, t, n)) = self.opening_at(scene, self.ray(rect, p)) else {
            self.hud = "Point at a wall".into();
            return;
        };
        box_lines(&mut self.transient.lines_top, m, [1.0, 0.45, 0.2, 1.0]);
        let o = self.opening.clone();
        self.hud = format!(
            "{} {:.2} x {:.2} m{}",
            match o.kind {
                OpenKind::Door => "Door",
                OpenKind::Window => "Window",
                OpenKind::Passage => "Opening",
            },
            o.w,
            o.h,
            if o.sill > 0.0 { format!(", {:.2} m up", o.sill) } else { String::new() }
        );
        if !(pressed && hovered) {
            return;
        }
        let id = scene.add_mesh_object("Opening", unit_box());
        if let Some(c) = scene.obj_mut(id) {
            c.set_local(m);
            c.cutter = true;
            c.cutter_target = Some(target);
        }
        self.sel.mode = Mode::Object;
        self.sel.clear_sub();
        self.sel.set_objs(vec![id], scene);
        // One click is one undo step: the hole and the door or glass in it. A hole that cuts nothing leaves nothing.
        let shown = self.in_view(scene);
        if let Err(e) = ops::apply_cutters(scene, &shown, &mut self.sel) {
            scene.delete_objects(&HashSet::from([id]));
            self.sel.set_objs(vec![], scene);
            crate::modules::notify_brief(format!("{e:#}"));
            return;
        }
        let mut label = "cut hole";
        if o.fill && o.kind != OpenKind::Passage {
            let c = m.w_axis.truncate();
            let (name, thick, step) =
                if o.kind == OpenKind::Door { ("Door", 0.05, "add door") } else { ("Window glass", 0.02, "add window") };
            let leaf = Mat4::from_cols(
                (t * (o.w - 0.01)).extend(0.0),
                (Vec3::Y * (o.h - 0.01)).extend(0.0),
                (n * thick).extend(0.0),
                c.extend(1.0),
            );
            let id = scene.add_mesh_object(name, unit_box());
            if let Some(ob) = scene.obj_mut(id) {
                ob.set_local(leaf);
            }
            self.sel.set_objs(vec![id], scene);
            label = step;
        }
        scene.touch();
        self.picker.invalidate();
        self.commit(scene, label);
    }
    pub(super) fn opening_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Door / window").strong());
            for (k, l, tip) in [
                (OpenKind::Door, "Door", "0.9 x 2.1 m from the floor"),
                (OpenKind::Window, "Window", "1.2 x 1.1 m, 0.9 m above the floor"),
                (OpenKind::Passage, "Opening", "An empty doorway / arch-free gap"),
            ] {
                if crate::theme::kit::selectable_label(ui, self.opening.kind == k, l).on_hover_text(tip).clicked() {
                    self.opening.set_kind(k);
                }
            }
            ui.separator();
            ui.label("Width");
            ui.add(crate::theme::drag_value(&mut self.opening.w).speed(0.01).range(0.1..=20.0).suffix(" m"));
            ui.label("Height");
            ui.add(crate::theme::drag_value(&mut self.opening.h).speed(0.01).range(0.1..=20.0).suffix(" m"));
            ui.label("From floor");
            ui.add(crate::theme::drag_value(&mut self.opening.sill).speed(0.01).range(0.0..=20.0).suffix(" m"));
            if self.opening.kind != OpenKind::Passage {
                crate::theme::kit::checkbox(
                    ui,
                    &mut self.opening.fill,
                    if self.opening.kind == OpenKind::Door { "Add a door" } else { "Add glass" },
                )
                .on_hover_text("A separate object in the opening (export it as a door you can animate)");
            }
            ui.small("Click a wall to cut it");
        });
    }

    pub(super) fn brush_handles(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        painter: &egui::Painter,
    ) -> bool {
        // A move asked for with the pointer on a handle (G) goes first, or it would wait until the pointer leaves it.
        let grabbing = self.grab || self.grab_req;
        if self.kind != Kind::Level || self.tool != Tool::Select || self.sel.mode != Mode::Object || self.sel.objs.len() != 1 || grabbing {
            self.bdrag = None;
            return false;
        }
        let id = self.sel.objs[0];
        let Some(o) = scene.obj(id).filter(|o| o.is_mesh() && !o.locked && !o.mesh.verts.is_empty()) else {
            self.bdrag = None;
            return false;
        };
        let (mn, mx) = ops::world_box(o, scene.world_of(id));
        let c = (mn + mx) * 0.5;
        let size = rect.size();
        let fwd = self.cam.forward();
        let mut handles: Vec<(usize, f32, Pos2)> = vec![];
        for axis in 0..3 {
            let mut ax = Vec3::ZERO;
            ax[axis] = 1.0;
            if self.cam.is_ortho() && fwd.dot(ax).abs() > 0.9 {
                continue;
            }
            for side in [-1.0f32, 1.0] {
                let mut q = c;
                q[axis] = if side > 0.0 { mx[axis] } else { mn[axis] };
                let (s, _, vis) = self.cam.project(q, Vec2::new(size.x, size.y));
                if vis {
                    handles.push((axis, side, rect.min + egui::vec2(s.x, s.y)));
                }
            }
        }
        let hot = ptr.and_then(|p| handles.iter().find(|h| h.2.distance(p) < 9.0).copied());
        for (axis, side, at) in &handles {
            let on = self.bdrag.as_ref().is_some_and(|d| d.axis == *axis && d.side == *side)
                || hot.is_some_and(|h| h.0 == *axis && h.1 == *side);
            let col = [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z][*axis];
            painter.rect_filled(
                Rect::from_center_size(*at, egui::vec2(if on { 12.0 } else { 9.0 }, if on { 12.0 } else { 9.0 })),
                2.0,
                if on { crate::theme::ACCENT } else { col },
            );
        }
        if let Some(d) = self.bdrag.clone() {
            if !down {
                scene.touch();
                self.picker.invalidate();
                self.commit(scene, "resize brush");
                self.bdrag = None;
                return true;
            }
            if let Some(p) = ptr {
                let mut dir = Vec3::ZERO;
                dir[d.axis] = 1.0;
                let mut o0 = (d.mn + d.mx) * 0.5;
                o0[d.axis] = 0.0;
                if let Some(at) = line_ray(o0, dir, self.ray(rect, p)) {
                    let g = scene.grid.max(0.01);
                    let mut delta = at - d.from;
                    if self.snap {
                        delta = (delta / g).round() * g;
                    }
                    let ext = d.mx[d.axis] - d.mn[d.axis];
                    delta = if d.side > 0.0 { delta.max(-(ext - g)) } else { delta.min(ext - g) };
                    let mid = (d.mn[d.axis] + d.mx[d.axis]) * 0.5;
                    let half = ext * 0.5;
                    let inv = d.w.inverse();
                    let mut m = (*d.mesh).clone();
                    for v in m.verts.iter_mut() {
                        let mut wp = d.w.transform_point3(emesh::v3(*v));
                        let off = (wp[d.axis] - mid) * d.side;
                        if off > half * 0.5 {
                            wp[d.axis] += delta;
                        }
                        *v = inv.transform_point3(wp).to_array();
                    }
                    if let Some(o) = scene.obj_mut(d.id) {
                        *o.mesh_mut() = m;
                    }
                    scene.touch();
                    self.hud =
                        format!("{} {:+.2} m  ·  size {:.2} m", ["Width", "Height", "Depth"][d.axis], delta * d.side, ext + delta * d.side);
                }
            }
            return true;
        }
        if let Some((axis, side, _)) = hot {
            if hovered {
                ui_cursor(painter, axis);
            }
            if pressed && hovered {
                let p = ptr.unwrap_or_default();
                let mut dir = Vec3::ZERO;
                dir[axis] = 1.0;
                let mut o0 = c;
                o0[axis] = 0.0;
                let from = line_ray(o0, dir, self.ray(rect, p)).unwrap_or(if side > 0.0 { mx[axis] } else { mn[axis] });
                let o = scene.obj(id).unwrap();
                self.bdrag = Some(BrushDrag { id, axis, side, mesh: o.mesh.clone(), w: scene.world_of(id), from, mn, mx });
            }
            return true;
        }
        false
    }
}
fn ui_cursor(p: &egui::Painter, axis: usize) {
    p.ctx().set_cursor_icon(if axis == 1 { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal });
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathKind {
    Corridor,
    Wall,
    Stairs,
}
#[derive(Clone, Debug)]
pub struct PathTool {
    pub kind: PathKind,
    pub pts: Vec<Vec3>,
    pub w: f32,
    pub h: f32,
    pub t: f32,
    pub ceiling: bool,
    pub rise: f32,
    pub step: f32,
    pub free: bool,
}
impl Default for PathTool {
    fn default() -> Self {
        PathTool { kind: PathKind::Corridor, pts: vec![], w: 2.0, h: 3.0, t: 0.2, ceiling: true, rise: 3.0, step: 0.2, free: false }
    }
}

pub fn path_pieces(p: &PathTool, pts: &[Vec3]) -> Vec<Mat4> {
    let mut out = vec![];
    if pts.len() < 2 {
        return out;
    }
    let bx = |a: Vec3, b: Vec3, width: f32, y0: f32, y1: f32| -> Option<Mat4> {
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        let l = d.length();
        if l < 1e-4 {
            return None;
        }
        let d = d / l;
        let s = d.cross(Vec3::Y);
        let c = (a + b) * 0.5;
        Some(Mat4::from_cols(
            (d * l).extend(0.0),
            (Vec3::Y * (y1 - y0)).extend(0.0),
            (s * width).extend(0.0),
            Vec3::new(c.x, (y0 + y1) * 0.5, c.z).extend(1.0),
        ))
    };
    let n = pts.len();
    let y0 = pts[0].y;
    let dir = |i: usize| {
        let d = pts[i + 1] - pts[i];
        Vec3::new(d.x, 0.0, d.z).normalize_or_zero()
    };
    let offset = |off: f32| -> Vec<Vec3> {
        (0..n)
            .map(|i| {
                let (a, b) = (if i > 0 { dir(i - 1) } else { dir(0) }, if i + 1 < n { dir(i) } else { dir(n - 2) });
                let na = Vec3::Y.cross(a);
                let nb = Vec3::Y.cross(b);
                let m = (na + nb).normalize_or_zero();
                let k = m.dot(nb).max(0.3);
                pts[i] + m * (off / k)
            })
            .collect()
    };
    let ext = |a: Vec3, b: Vec3, s0: f32, s1: f32| {
        let d = (b - a).normalize_or_zero();
        (a - d * s0, b + d * s1)
    };
    match p.kind {
        PathKind::Stairs => {
            let (a, b) = (pts[0], pts[n - 1]);
            let steps = ((p.rise / p.step.max(0.05)).round() as usize).clamp(1, 200);
            let run = b - a;
            let run = Vec3::new(run.x, 0.0, run.z);
            for i in 0..steps {
                let f0 = a + run * (i as f32 / steps as f32);
                let f1 = a + run * ((i + 1) as f32 / steps as f32);
                if let Some(m) = bx(f0, f1, p.w, y0, y0 + p.rise * (i + 1) as f32 / steps as f32) {
                    out.push(m);
                }
            }
        }
        PathKind::Wall => {
            for i in 0..n - 1 {
                let (a, b) = ext(pts[i], pts[i + 1], if i > 0 { p.t * 0.5 } else { 0.0 }, if i + 2 < n { p.t * 0.5 } else { 0.0 });
                if let Some(m) = bx(a, b, p.t, y0, y0 + p.h) {
                    out.push(m);
                }
            }
        }
        PathKind::Corridor => {
            let off = p.w * 0.5 + p.t * 0.5;
            for side in [off, -off] {
                let o = offset(side);
                for i in 0..n - 1 {
                    let (a, b) = ext(o[i], o[i + 1], if i > 0 { p.t * 0.5 } else { 0.0 }, if i + 2 < n { p.t * 0.5 } else { 0.0 });
                    if let Some(m) = bx(a, b, p.t, y0, y0 + p.h) {
                        out.push(m);
                    }
                }
            }
            for i in 0..n - 1 {
                let e = p.w * 0.5 + p.t;
                let (a, b) = ext(pts[i], pts[i + 1], if i > 0 { e } else { 0.0 }, if i + 2 < n { e } else { 0.0 });
                if let Some(m) = bx(a, b, p.w + 2.0 * p.t, y0 - p.t, y0) {
                    out.push(m);
                }
                if p.ceiling {
                    if let Some(m) = bx(a, b, p.w + 2.0 * p.t, y0 + p.h, y0 + p.h + p.t) {
                        out.push(m);
                    }
                }
            }
        }
    }
    out
}

impl BuildTab {
    fn path_point(&mut self, scene: &BuildScene, rect: Rect, p: Pos2, lock: bool) -> Option<Vec3> {
        let ray = self.ray(rect, p);
        let y = match self.path.pts.first() {
            Some(f) => f.y,
            None => {
                if self.cam.view == ViewName::Persp {
                    self.pick_obj(scene, ray).filter(|h| h.normal.y > 0.7).map_or(self.work_y, |h| h.point.y)
                } else {
                    self.work_y
                }
            }
        };
        let den = ray.1.y;
        let q = if den.abs() < 1e-6 {
            if self.cam.is_ortho() { Vec3::new(ray.0.x, y, ray.0.z) } else { return None }
        } else {
            let t = (y - ray.0.y) / den;
            if t < 0.0 && !self.cam.is_ortho() {
                return None;
            }
            ray.0 + ray.1 * t
        };
        let g = scene.grid.max(0.01);
        let s = |v: f32| if self.snap { (v / g).round() * g } else { v };
        let mut q = Vec3::new(s(q.x), y, s(q.z));
        if lock && let Some(l) = self.path.pts.last() {
            if (q.x - l.x).abs() > (q.z - l.z).abs() {
                q.z = l.z;
            } else {
                q.x = l.x;
            }
        }
        Some(q)
    }
    pub(super) fn path_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        keys: (bool, bool, bool),
    ) {
        self.want_mode(scene, Mode::Object);
        let (enter, esc, back) = keys;
        if esc {
            self.path.pts.clear();
        }
        if back {
            self.path.pts.pop();
        }
        let lock = !self.path.free && !self.vp_alt;
        let cur = ptr.and_then(|p| self.path_point(scene, rect, p, lock));
        let mut pts = self.path.pts.clone();
        if let Some(c) = cur {
            if pts.last() != Some(&c) {
                pts.push(c);
            }
        }
        if self.path.kind == PathKind::Stairs && pts.len() > 2 {
            pts.truncate(2);
        }
        for w in pts.windows(2) {
            helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.75, 0.3, 1.0]);
        }
        for m in path_pieces(&self.path, &pts) {
            box_lines(&mut self.transient.lines_top, m, [1.0, 0.45, 0.2, 0.8]);
        }
        let len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        self.hud = format!(
            "{} · {} point(s) · {:.1} m  —  click to add, Enter (or click the last point) builds, Backspace undoes a point, Alt = any angle",
            match self.path.kind {
                PathKind::Corridor => "Corridor",
                PathKind::Wall => "Wall",
                PathKind::Stairs => "Stairs",
            },
            self.path.pts.len(),
            len
        );
        let finish_click =
            pressed && hovered && cur.is_some() && self.path.pts.last().is_some_and(|l| Some(*l) == cur) && self.path.pts.len() >= 2;
        let stairs_done = self.path.kind == PathKind::Stairs && self.path.pts.len() >= 2;
        if pressed && hovered && !finish_click {
            if let Some(c) = cur {
                self.path.pts.push(c);
            }
        }
        if (enter || finish_click || stairs_done) && self.path.pts.len() >= 2 {
            let pieces = path_pieces(&self.path, &self.path.pts);
            let unit = unit_box();
            let mut mesh = emesh::EMesh::default();
            for m in &pieces {
                emesh::append_mesh(&mut mesh, &unit, &|v: emesh::P3| m.transform_point3(Vec3::from(v)).to_array(), false);
            }
            let name = match self.path.kind {
                PathKind::Corridor => "Corridor",
                PathKind::Wall => "Wall",
                PathKind::Stairs => "Stairs",
            };
            let id = scene.add_mesh_object(name, mesh);
            self.sel.set_objs(vec![id], scene);
            scene.touch();
            self.picker.invalidate();
            self.commit(scene, &format!("add {}", name.to_lowercase()));
            self.path.pts.clear();
        }
    }
    pub(super) fn path_options(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.path;
        ui.horizontal_wrapped(|ui| {
            for (k, l, tip) in [
                (PathKind::Corridor, "Corridor", "Floor, two walls and a ceiling along the line; open ends join rooms"),
                (PathKind::Wall, "Wall", "A wall along the line (split rooms, fences, mazes)"),
                (PathKind::Stairs, "Stairs", "Two clicks: bottom, then where it ends; climbs the rise below"),
            ] {
                if crate::theme::kit::selectable_label(ui, p.kind == k, l).on_hover_text(tip).clicked() {
                    p.kind = k;
                    p.pts.clear();
                }
            }
            ui.separator();
            let dv = |ui: &mut egui::Ui, l: &str, v: &mut f32, lo: f32, hi: f32| {
                ui.label(l);
                ui.add(crate::theme::drag_value(v).speed(0.01).range(lo..=hi).suffix(" m"));
            };
            match p.kind {
                PathKind::Corridor => {
                    dv(ui, "Width", &mut p.w, 0.3, 50.0);
                    dv(ui, "Height", &mut p.h, 0.5, 50.0);
                    dv(ui, "Walls", &mut p.t, 0.02, 5.0);
                    crate::forge_ui::toggle(ui, &mut p.ceiling, "Ceiling", "");
                }
                PathKind::Wall => {
                    dv(ui, "Height", &mut p.h, 0.1, 50.0);
                    dv(ui, "Thickness", &mut p.t, 0.02, 5.0);
                }
                PathKind::Stairs => {
                    dv(ui, "Width", &mut p.w, 0.3, 50.0);
                    dv(ui, "Rise", &mut p.rise, 0.1, 50.0);
                    dv(ui, "Step", &mut p.step, 0.05, 2.0);
                    ui.label(crate::util::text::pl(format!("{} step(s)", ((p.rise / p.step.max(0.05)).round() as usize).clamp(1, 200))));
                }
            }
            ui.separator();
            crate::forge_ui::toggle(ui, &mut p.free, "Any angle", "Off: segments go straight along the grid (hold Alt to bend freely)");
            if p.pts.len() >= 2 && crate::theme::btn(ui, "Build").clicked() {
                self.path_go = true;
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/level/tests.rs"]
mod tests;
