use super::*;
use egui::Pos2;

#[derive(Clone, Copy, PartialEq)]
pub enum DragKind {
    Extrude,
    Inset,
    Bevel,
    LoopCut,
    ExtrudeEdge,
    Fatten,
    VertexBevel,
    Slide,
}
pub struct Modal {
    kind: DragKind,
    base: Object,
    faces: HashSet<usize>,
    edges: HashSet<emesh::Edge>,
    start: Pos2,
    axis: Vec2,
    ppm: f32,
    amount: f32,
    cuts: u32,
    loop_edge: emesh::Edge,
    delta: Vec3,
    plane: Vec3,
    normal: Vec3,
    inv: Mat4,
    after: u64,
    slide: Vec<(u32, Vec3, Vec3)>,
    each: bool,
    outset: bool,
    even: bool,
    flip: bool,
}
impl Modal {
    fn new(kind: DragKind, base: Object, start: Pos2) -> Modal {
        Modal {
            kind,
            base,
            faces: HashSet::new(),
            edges: HashSet::new(),
            start,
            axis: Vec2::ZERO,
            ppm: 1.0,
            amount: 0.0,
            cuts: 1,
            loop_edge: (0, 0),
            delta: Vec3::ZERO,
            plane: Vec3::ZERO,
            normal: Vec3::Z,
            inv: Mat4::IDENTITY,
            after: 0,
            slide: vec![],
            each: false,
            outset: false,
            even: false,
            flip: false,
        }
    }
}

pub struct HoleDrag {
    target: ObjId,
    p: Vec3,
    n: Vec3,
    t: Vec3,
    size: [f32; 2],
    start: Pos2,
}
pub struct HoleTool {
    pub shape: &'static str,
    pub through: bool,
    pub depth: f32,
    pub size: [f32; 2],
    pub drag: Option<HoleDrag>,
    unit: Option<(&'static str, emesh::EMesh)>,
}
impl Default for HoleTool {
    fn default() -> Self {
        HoleTool { shape: "cylinder", through: true, depth: 0.5, size: [1.0, 1.0], drag: None, unit: None }
    }
}
pub const HOLE_SHAPES: [(&str, &str); 7] = [
    ("box", "Box"),
    ("cylinder", "Cylinder"),
    ("sphere", "Sphere"),
    ("cone", "Cone"),
    ("prism", "Triangle"),
    ("pyramid", "Pyramid"),
    ("wedge", "Wedge"),
];
fn unit_shape(key: &str) -> emesh::EMesh {
    let mut m = match key {
        "cylinder" => emesh::make_cylinder(0.5, 1.0, 24, true, true, None),
        "sphere" => emesh::make_sphere(0.5, 24, 16),
        k => emesh::make_prim(k).unwrap_or_else(|| emesh::make_box(1.0, 1.0, 1.0)),
    };
    let b = m.bounds();
    let (c, s) = ((b.min + b.max) * 0.5, (b.max - b.min).max(Vec3::splat(1e-4)));
    for p in m.verts.iter_mut() {
        *p = ((emesh::v3(*p) - c) / s).to_array();
    }
    m
}
fn on_plane(ray: (Vec3, Vec3), p: Vec3, n: Vec3) -> Option<Vec3> {
    let den = ray.1.dot(n);
    if den.abs() < 1e-7 {
        return None;
    }
    Some(ray.0 + ray.1 * ((p - ray.0).dot(n) / den))
}

impl BuildTab {
    pub(super) fn tool_mesh(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<picker::PickHit> {
        self.pick_obj(scene, ray).filter(|h| scene.obj(h.id).is_some_and(|o| o.is_mesh() && !o.cutter && o.fog.is_none() && !o.locked))
    }
    fn active_mesh(&self, scene: &BuildScene) -> Option<ObjId> {
        self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()))
    }
    pub(super) fn want_mode(&mut self, scene: &BuildScene, m: Mode) {
        if self.active_mesh(scene).is_some() && self.sel.mode != m {
            self.set_mode(scene, m);
        }
    }
    fn screen(&self, rect: Rect, p: Vec3) -> Vec2 {
        self.cam.project(p, Vec2::new(rect.width(), rect.height())).0
    }

    pub(super) fn modal_cancel(&mut self, scene: &mut BuildScene) {
        if let Some(md) = self.modal.take() {
            if let Some(o) = scene.obj_mut(md.base.id) {
                *o = md.base;
            }
            scene.touch();
            self.key = (scene.sgen, scene.xgen);
        }
        self.painting = false;
    }
    fn modal_apply(md: &mut Modal, scene: &mut BuildScene) {
        let mut m = (*md.base.mesh).clone();
        let a = md.amount;
        let sym = md.base.sym_x;
        match md.kind {
            DragKind::Extrude => {
                let other = if sym { meshtools::mirror_faces(&m, &md.faces) } else { HashSet::new() };
                emesh::extrude_faces(&mut m, &md.faces, a);
                if !other.is_empty() {
                    emesh::extrude_faces(&mut m, &other, a);
                }
            }
            DragKind::Inset => {
                let mut f = md.faces.clone();
                if sym {
                    f.extend(meshtools::mirror_faces(&m, &md.faces));
                }
                let thickness = a.clamp(0.01, 0.95) * super::meshcut::inradius(&m, &f);
                super::meshcut::inset(&mut m, &f, thickness, 0.0, md.outset, md.each);
            }
            DragKind::Bevel => {
                let mut e = md.edges.clone();
                if sym {
                    e.extend(meshtools::mirror_edges(&m, &md.edges));
                }
                if bevel::bevel_round(&mut m, &e, a.max(0.001), md.cuts).is_err() {
                    return;
                }
            }
            DragKind::LoopCut => {
                let other = if sym { meshtools::mirror_edge(&m, md.loop_edge) } else { None };
                emesh::loop_cut_even(&mut m, md.loop_edge, md.cuts, a, md.even, md.flip);
                if let Some((k, same)) = other {
                    emesh::loop_cut_even(&mut m, k, md.cuts, if same { a } else { -a }, md.even, md.flip);
                }
            }
            DragKind::Fatten => {
                let normals = super::model_keys::vertex_normals(&md.base.mesh);
                let mut vs = emesh::verts_of_faces(&md.base.mesh, &md.faces);
                if sym {
                    vs.extend(emesh::verts_of_faces(&md.base.mesh, &meshtools::mirror_faces(&md.base.mesh, &md.faces)));
                }
                vs.extend(md.edges.iter().flat_map(|e| [e.0, e.1]));
                for v in vs {
                    m.verts[v as usize] = (emesh::v3(m.verts[v as usize]) + normals[v as usize] * a).to_array();
                }
            }
            DragKind::VertexBevel => {
                let vs: HashSet<u32> = md.edges.iter().map(|e| e.0).collect();
                if super::model_ops::bevel_verts(&mut m, &vs, a.max(0.0001)) == 0 {
                    return;
                }
            }
            DragKind::Slide => {
                for (v, ahead, back) in &md.slide {
                    let step = if a >= 0.0 { *ahead * a } else { *back * -a };
                    m.verts[*v as usize] = (emesh::v3(md.base.mesh.verts[*v as usize]) + step).to_array();
                }
            }
            DragKind::ExtrudeEdge => {
                let mut e = md.edges.clone();
                let d = md.delta;
                if sym {
                    let o = meshtools::mirror_edges(&m, &md.edges);
                    meshtools::extrude_edges(&mut m, &o, Vec3::new(-d.x, d.y, d.z));
                }
                e.retain(|_| true);
                meshtools::extrude_edges(&mut m, &e, d);
            }
        }
        if let Some(o) = scene.obj_mut(md.base.id) {
            o.mesh = Arc::new(m);
            o.rev = model::next_gen();
            o.morphs.clear();
            md.after = o.rev;
        }
        scene.touch();
    }
    fn modal_step(&mut self, scene: &mut BuildScene, ptr: Option<Pos2>, down: bool) -> bool {
        let Some(mut md) = self.modal.take() else { return false };
        if !down {
            let nothing = match md.kind {
                DragKind::LoopCut => false,
                DragKind::ExtrudeEdge => md.delta.length() < 1e-3,
                _ => md.amount.abs() < 1e-3,
            };
            if nothing {
                self.modal = Some(md);
                self.modal_cancel(scene);
                return true;
            }
            if md.kind == DragKind::LoopCut && md.after == 0 {
                Self::modal_apply(&mut md, scene);
            }
            self.painting = false;
            if matches!(md.kind, DragKind::Bevel | DragKind::LoopCut | DragKind::ExtrudeEdge) {
                self.sel.clear_sub();
            }
            self.sel.touch();
            let label = match md.kind {
                DragKind::Extrude | DragKind::ExtrudeEdge => "extrude",
                DragKind::Inset => "inset",
                DragKind::Bevel => "bevel",
                DragKind::LoopCut => "loop cut",
                DragKind::Fatten => "shrink / fatten",
                DragKind::VertexBevel => "bevel vertices",
                DragKind::Slide => "edge slide",
            };
            self.commit(scene, label);
            self.sel.validate(scene);
            match md.kind {
                DragKind::Inset => self.remember_adjust(
                    super::model_ops::Adjust::Inset {
                        amount: md.amount.clamp(0.01, 0.95),
                        depth: 0.0,
                        outset: md.outset,
                        individual: md.each,
                    },
                    md.base.id,
                    md.base.clone(),
                    {
                        let mut f = md.faces.clone();
                        if md.base.sym_x {
                            f.extend(meshtools::mirror_faces(&md.base.mesh, &md.faces));
                        }
                        f
                    },
                    HashSet::new(),
                    HashSet::new(),
                    Mode::Face,
                ),
                DragKind::LoopCut if !md.base.sym_x => self.remember_adjust(
                    super::model_ops::Adjust::LoopCut { edge: md.loop_edge, cuts: md.cuts, slide: md.amount, even: md.even, flip: md.flip },
                    md.base.id,
                    md.base.clone(),
                    HashSet::new(),
                    HashSet::new(),
                    HashSet::new(),
                    Mode::Vertex,
                ),
                DragKind::Bevel => self.remember_adjust(
                    super::model_ops::Adjust::Bevel { width: md.amount.max(0.001), segments: md.cuts, shape: 0.5, clamp: true, mitre: 0.0 },
                    md.base.id,
                    md.base.clone(),
                    HashSet::new(),
                    {
                        let mut e = md.edges.clone();
                        if md.base.sym_x {
                            e.extend(meshtools::mirror_edges(&md.base.mesh, &md.edges));
                        }
                        e
                    },
                    HashSet::new(),
                    Mode::Edge,
                ),
                _ => {}
            }
            self.last_op = if matches!(md.kind, DragKind::ExtrudeEdge | DragKind::VertexBevel | DragKind::Slide) || self.mk.keyed {
                None
            } else {
                Some(md)
            };
            return true;
        }
        if let Some(p) = ptr {
            let d = Vec2::new(p.x - md.start.x, p.y - md.start.y);
            if md.kind == DragKind::ExtrudeEdge {
                let ray = self.ray(self.vp_rect, p);
                if let Some(q) = on_plane(ray, md.plane, md.normal) {
                    let g = scene.grid;
                    let snap = self.snap;
                    let r = |v: f32| ops::snap(v, g, snap);
                    let w = q - md.plane;
                    let l = md.inv.transform_vector3(Vec3::new(r(w.x), r(w.y), r(w.z)));
                    if l != md.delta {
                        md.delta = l;
                        Self::modal_apply(&mut md, scene);
                    }
                }
                self.hud = format!("Extrude {:.3} m", md.delta.length());
                self.modal = Some(md);
                return true;
            }
            let a = match md.kind {
                DragKind::Extrude => {
                    let v = d.dot(md.axis) / md.axis.length_squared().max(1e-6);
                    ops::snap(v, scene.grid, self.snap)
                }
                DragKind::Inset => {
                    if d.length() < 4.0 {
                        0.0
                    } else {
                        (d.length() / 240.0).min(0.95)
                    }
                }
                DragKind::Bevel => {
                    if d.length() < 4.0 {
                        0.0
                    } else {
                        d.length() / md.ppm
                    }
                }
                DragKind::Fatten => d.x / md.ppm,
                DragKind::VertexBevel => {
                    if d.length() < 4.0 {
                        0.0
                    } else {
                        d.length() / md.ppm
                    }
                }
                DragKind::Slide => (d.dot(md.axis) / md.axis.length_squared().max(1e-6)).clamp(-1.0, 1.0),
                _ => {
                    let lim = 0.95 / (md.cuts + 1) as f32;
                    (d.dot(md.axis) / md.axis.length_squared().max(1e-6)).clamp(-lim, lim)
                }
            };
            let a = match self.mk.keyed.then(|| xform::typed_value(&self.modal_num)).flatten() {
                Some(typed) => match md.kind {
                    DragKind::LoopCut => a,
                    _ => typed,
                },
                None => a,
            };
            if a != md.amount || (md.kind == DragKind::LoopCut && md.after == 0) {
                md.amount = a;
                if a.abs() >= 1e-3 || md.kind == DragKind::LoopCut {
                    Self::modal_apply(&mut md, scene);
                } else if let Some(o) = scene.obj_mut(md.base.id) {
                    o.mesh = md.base.mesh.clone();
                    o.rev = model::next_gen();
                    scene.touch();
                }
            }
        }
        self.hud = match md.kind {
            DragKind::Extrude => format!("Extrude {:.3} m", md.amount),
            DragKind::Inset => format!("Inset {:.0}%", md.amount * 100.0),
            DragKind::Bevel => format!("Bevel {:.3} m, {} segment{} (wheel)", md.amount, md.cuts, if md.cuts == 1 { "" } else { "s" }),
            DragKind::Fatten => format!("Shrink / Fatten {:.3} m", md.amount),
            DragKind::VertexBevel => format!("Bevel vertices {:.3} m", md.amount),
            DragKind::Slide => format!("Edge slide {:+.2}", md.amount),
            _ => format!("Slide {:+.0}%", md.amount * 100.0),
        };
        if self.mk.keyed {
            self.hud.push_str(if md.kind == DragKind::LoopCut {
                "   ·   click to place, right-click for the middle, E even, F other side, Esc cancels"
            } else if md.kind == DragKind::Inset {
                "   ·   I each face, O outwards, click or Enter confirms, Esc cancels, type a value"
            } else {
                "   ·   click or Enter confirms, right-click or Esc cancels, type a value"
            });
        }
        self.modal = Some(md);
        true
    }
    pub(super) fn start_keyed(&mut self, scene: &mut BuildScene, ctx: &egui::Context, kind: DragKind) {
        let Some(id) = self.active_mesh(scene) else {
            crate::modules::notify_brief("Select a mesh object first");
            return;
        };
        let Some(base) = scene.obj(id).cloned() else { return };
        let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(self.vp_rect.center());
        let rect = self.vp_rect;
        let faces = if self.sel.mode == Mode::Face {
            self.sel.faces.clone()
        } else {
            emesh::faces_of_verts(&base.mesh, &self.sel.sel_verts(&base.mesh), true)
        };
        let edges = match self.sel.mode {
            Mode::Edge => self.sel.edges.clone(),
            Mode::Face => emesh::edges_of_faces(&base.mesh, &self.sel.faces),
            _ => emesh::edges_of_verts(&base.mesh, &self.sel.verts)
                .into_iter()
                .filter(|e| self.sel.verts.contains(&e.0) && self.sel.verts.contains(&e.1))
                .collect(),
        };
        if kind == DragKind::VertexBevel && self.sel.sel_verts(&base.mesh).is_empty() {
            crate::modules::notify_brief("Select the vertices to bevel");
            return;
        }
        let slide = if kind == DragKind::Slide {
            let verts = self.sel.sel_verts(&base.mesh);
            let chosen = match self.sel.mode {
                Mode::Edge => self.sel.edges.clone(),
                _ => {
                    emesh::edges_of_verts(&base.mesh, &verts).into_iter().filter(|e| verts.contains(&e.0) && verts.contains(&e.1)).collect()
                }
            };
            super::model_ops::slide_targets(&base.mesh, &verts, &chosen)
        } else {
            vec![]
        };
        if kind == DragKind::Slide && slide.is_empty() {
            crate::modules::notify_brief("Nothing to slide along. Select an edge loop or vertices inside the mesh");
            return;
        }
        let tool = match kind {
            DragKind::Inset => {
                if faces.is_empty() {
                    crate::modules::notify_brief("Inset needs selected faces (press 3)");
                    return;
                }
                Tool::Inset
            }
            DragKind::Bevel => {
                if edges.is_empty() {
                    crate::modules::notify_brief("Bevel needs selected edges (press 2)");
                    return;
                }
                Tool::Bevel
            }
            _ => Tool::Extrude,
        };
        let w = scene.world_of(id);
        let picked: Vec<u32> = self.sel.sel_verts(&base.mesh).into_iter().collect();
        let middle = w.transform_point3(base.mesh.centroid(picked.iter()));
        let right = self.cam.right();
        let ppm = (self.screen(rect, middle + right) - self.screen(rect, middle)).length().max(1.0);
        self.set_tool(tool);
        if kind == DragKind::Bevel {
            self.sel.mode = Mode::Edge;
            self.sel.clear_sub();
            self.sel.edges = edges.clone();
            self.sel.touch();
        }
        if kind == DragKind::Inset {
            self.sel.mode = Mode::Face;
            self.sel.clear_sub();
            self.sel.faces = faces.clone();
            self.sel.touch();
        }
        let mut md = Modal::new(kind, base, at);
        md.ppm = ppm;
        match kind {
            DragKind::Inset => md.faces = faces,
            DragKind::Bevel => md.edges = edges,
            _ => {
                md.faces = if self.sel.mode == Mode::Face { faces } else { HashSet::new() };
                if self.sel.mode != Mode::Face {
                    md.edges = picked.iter().map(|v| (*v, *v)).collect();
                }
            }
        }
        if kind == DragKind::Bevel {
            md.cuts = self.mk.segments.max(1);
        }
        if kind == DragKind::VertexBevel {
            md.faces.clear();
            md.edges = picked.iter().map(|v| (*v, *v)).collect();
        }
        if kind == DragKind::Slide {
            if let Some((v, ahead, _)) = slide.iter().find(|s| s.1 != Vec3::ZERO) {
                let from = emesh::v3(md.base.mesh.verts[*v as usize]);
                md.axis = self.screen(rect, w.transform_point3(from + *ahead)) - self.screen(rect, w.transform_point3(from));
            }
            md.faces.clear();
            md.edges.clear();
            md.slide = slide;
        }
        self.painting = true;
        self.modal = Some(md);
        self.modal_num.clear();
        self.mk.keyed = true;
        self.mk.keyed_had_modal = true;
    }
    pub(super) fn drag_option(&mut self, scene: &mut BuildScene, k: egui::Key) {
        let Some(md) = self.modal.as_mut() else { return };
        match (md.kind, k) {
            (DragKind::Inset, egui::Key::I) => md.each = !md.each,
            (DragKind::Inset, egui::Key::O) => md.outset = !md.outset,
            (DragKind::LoopCut, egui::Key::E) => md.even = !md.even,
            (DragKind::LoopCut, egui::Key::F) => md.flip = !md.flip,
            _ => return,
        }
        Self::modal_apply(md, scene);
        let said = match md.kind {
            DragKind::Inset => format!(
                "Inset: {}{}",
                if md.each { "each face on its own" } else { "as one region" },
                if md.outset { ", outwards" } else { "" }
            ),
            _ => format!(
                "Loop cut: {}",
                if !md.even {
                    "by percent"
                } else if md.flip {
                    "even, from the other side"
                } else {
                    "even"
                }
            ),
        };
        crate::modules::notify_brief(said);
    }
    pub(super) fn keyed_bevel(&self) -> bool {
        self.mk.keyed && self.modal.as_ref().is_some_and(|md| md.kind == DragKind::Bevel)
    }
    pub(super) fn bevel_segments(&mut self, scene: &mut BuildScene, steps: i32) {
        let Some(md) = self.modal.as_mut().filter(|md| md.kind == DragKind::Bevel) else { return };
        md.cuts = (md.cuts as i32 + steps).clamp(1, 32) as u32;
        self.mk.segments = md.cuts;
        if md.amount.abs() >= 1e-3 {
            Self::modal_apply(md, scene);
        }
    }
    pub(super) fn keyed_right_click(&mut self, scene: &mut BuildScene) {
        if let Some(md) = self.modal.as_mut().filter(|md| md.kind == DragKind::LoopCut) {
            md.amount = 0.0;
            Self::modal_apply(md, scene);
            self.modal_step(scene, None, false);
        } else {
            self.modal_cancel(scene);
        }
    }
    pub(super) fn face_drag_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        kind: DragKind,
    ) {
        if self.modal_step(scene, ptr, down) {
            return;
        }
        let Some(p) = ptr else { return };
        if kind == DragKind::Extrude && self.sel.mode == Mode::Edge && self.active_mesh(scene).is_some() {
            let ppp = self.vp_ppp;
            let e = self.edge_under(scene, rect, ppp, p);
            self.hover = Default::default();
            self.hover.edge = e;
            if pressed && hovered {
                if let (Some(e), Some(id)) = (e, self.active_mesh(scene)) {
                    if !self.sel.edges.contains(&e) {
                        self.sel.clear_sub();
                        self.sel.edges.insert(e);
                    }
                    self.sel.touch();
                    let Some(base) = scene.obj(id).cloned() else { return };
                    let w = scene.world_of(id);
                    let mid = w.transform_point3(emesh::v3(base.mesh.verts[e.0 as usize]));
                    let mut md = Modal::new(DragKind::ExtrudeEdge, base, p);
                    md.edges = self.sel.edges.clone();
                    md.normal = self.cam.forward();
                    md.plane = on_plane(self.ray(rect, p), mid, md.normal).unwrap_or(mid);
                    md.inv = w.inverse();
                    self.painting = true;
                    self.modal = Some(md);
                }
            }
            return;
        }
        let hit = self.tool_mesh(scene, self.ray(rect, p));
        self.hover = Default::default();
        let active = self.active_mesh(scene);
        if let Some(h) = &hit {
            if Some(h.id) == active && self.sel.mode == Mode::Face {
                self.hover.face = h.face;
            }
        }
        if !(pressed && hovered) {
            return;
        }
        let Some(h) = hit else { return };
        let Some(f) = h.face else { return };
        if Some(h.id) != active {
            self.sel.set_objs(vec![h.id], scene);
            self.set_mode(scene, Mode::Face);
        }
        let f = f as usize;
        if !self.sel.faces.contains(&f) {
            self.sel.clear_sub();
            self.sel.faces.insert(f);
        }
        self.sel.touch();
        let Some(base) = scene.obj(h.id).cloned() else { return };
        let (a, b) = (self.screen(rect, h.point), self.screen(rect, h.point + h.normal));
        let mut md = Modal::new(kind, base, p);
        md.faces = self.sel.faces.clone();
        md.axis = b - a;
        self.painting = true;
        self.modal = Some(md);
    }
    fn edge_under(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: Pos2) -> Option<emesh::Edge> {
        let id = self.active_mesh(scene)?;
        if self.sel.mode != Mode::Edge {
            return None;
        }
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        self.pick_edge(scene, id, px, cur, 9.0 * ppp).map(|e| emesh::edge_key(e.0, e.1))
    }
    fn click_picks_mesh(&mut self, scene: &BuildScene, rect: Rect, p: Pos2, pressed: bool, mode: Mode) -> bool {
        if self.active_mesh(scene).is_some() {
            return false;
        }
        if pressed {
            if let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) {
                self.sel.set_objs(vec![h.id], scene);
                self.set_mode(scene, mode);
            }
        }
        true
    }
    pub(super) fn bevel_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ppp: f32,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
    ) {
        if self.modal_step(scene, ptr, down) {
            return;
        }
        self.want_mode(scene, Mode::Edge);
        let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Edge) {
            return;
        }
        let e = self.edge_under(scene, rect, ppp, p);
        self.hover = Default::default();
        self.hover.edge = e;
        if !(pressed && hovered) {
            return;
        }
        let (Some(e), Some(id)) = (e, self.active_mesh(scene)) else { return };
        if !self.sel.edges.contains(&e) {
            self.sel.clear_sub();
            self.sel.edges.insert(e);
        }
        self.sel.touch();
        let Some(base) = scene.obj(id).cloned() else { return };
        let w = scene.world_of(id);
        let mid = w.transform_point3((emesh::v3(base.mesh.verts[e.0 as usize]) + emesh::v3(base.mesh.verts[e.1 as usize])) * 0.5);
        let right = self.cam.forward().cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let ppm = (self.screen(rect, mid + right) - self.screen(rect, mid)).length().max(1.0);
        let mut md = Modal::new(DragKind::Bevel, base, p);
        md.edges = self.sel.edges.clone();
        md.ppm = ppm;
        md.cuts = if self.kind == Kind::Model { self.mk.segments.max(1) } else { 1 };
        self.painting = true;
        self.modal = Some(md);
    }
    pub(super) fn loop_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ppp: f32,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
    ) {
        if self.modal_step(scene, ptr, down) {
            return;
        }
        let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Edge) {
            return;
        }
        let e = self.edge_under(scene, rect, ppp, p);
        self.hover = Default::default();
        self.hover.edge = e;
        let (Some(e), Some(id)) = (e, self.active_mesh(scene)) else { return };
        let Some(o) = scene.obj(id) else { return };
        let key = (e, o.rev, self.cut_n);
        if self.loop_prev.as_ref().is_none_or(|l| l.0 != key) {
            let mut m = (*o.mesh).clone();
            let new = emesh::loop_cut(&mut m, e, self.cut_n);
            let mut seg = vec![];
            for f in &m.faces {
                let l = f.v.len();
                for i in 0..l {
                    let (a, b) = (f.v[i], f.v[(i + 1) % l]);
                    if a < b && new.contains(&a) && new.contains(&b) {
                        seg.push((emesh::v3(m.verts[a as usize]), emesh::v3(m.verts[b as usize])));
                    }
                }
            }
            self.loop_prev = Some((key, seg));
        }
        let w = scene.world_of(id);
        if let Some((_, seg)) = &self.loop_prev {
            for (a, b) in seg {
                helpers::line(&mut self.transient.lines_top, w.transform_point3(*a), w.transform_point3(*b), [1.0, 0.78, 0.3, 1.0]);
            }
        }
        if pressed && hovered {
            let (ea, eb) =
                (w.transform_point3(emesh::v3(o.mesh.verts[e.0 as usize])), w.transform_point3(emesh::v3(o.mesh.verts[e.1 as usize])));
            let axis = self.screen(rect, eb) - self.screen(rect, ea);
            let Some(base) = scene.obj(id).cloned() else { return };
            let mut md = Modal::new(DragKind::LoopCut, base, p);
            md.axis = axis;
            md.loop_edge = e;
            md.cuts = self.cut_n;
            self.painting = true;
            self.loop_prev = None;
            self.modal = Some(md);
        }
    }
    pub(super) fn subdivide_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        mods: egui::Modifiers,
    ) {
        self.want_mode(scene, Mode::Face);
        let Some(p) = ptr else { return };
        let hit = self.tool_mesh(scene, self.ray(rect, p));
        self.hover = Default::default();
        let active = self.active_mesh(scene);
        if let Some(h) = &hit {
            if Some(h.id) == active && !self.subdiv_smooth && !mods.shift {
                self.hover.face = h.face;
            }
        }
        if !(pressed && hovered) {
            return;
        }
        let Some(h) = hit else { return };
        if Some(h.id) != active {
            self.sel.set_objs(vec![h.id], scene);
            self.set_mode(scene, Mode::Face);
        }
        self.sel.clear_sub();
        if !mods.shift && !self.subdiv_smooth {
            if let Some(f) = h.face {
                self.sel.faces.insert(f as usize);
            }
        }
        let sm = self.subdiv_smooth;
        self.run(scene, |s, sel| ops::subdivide(s, sel, sm));
        self.picker.invalidate();
    }
    pub(super) fn collider_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object);
        let Some(p) = ptr else { return };
        if !(pressed && hovered) {
            return;
        }
        if let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) {
            self.sel.set_objs(vec![h.id], scene);
            let (r, c) = self.col_pick;
            self.set_collision(scene, &[h.id], Some(r), Some(c));
        }
    }
    pub(super) fn merge_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ppp: f32,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        released: bool,
    ) {
        self.want_mode(scene, Mode::Vertex);
        let Some(p) = ptr else { return };
        if self.click_picks_mesh(scene, rect, p, pressed && hovered, Mode::Vertex) {
            return;
        }
        let Some(id) = self.active_mesh(scene) else { return };
        if self.sel.mode != Mode::Vertex {
            return;
        }
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        let v = self.pick_vert(scene, id, px, cur, 12.0 * ppp);
        self.hover = Default::default();
        self.hover.vert = v;
        let onto = v.filter(|b| self.merge_from.is_some_and(|a| a != *b));
        if pressed && hovered && onto.is_none() {
            self.merge_from = v;
            return;
        }
        if (pressed && hovered) || released {
            if let (Some(a), Some(b)) = (self.merge_from, onto) {
                let mut from: HashSet<u32> = if self.sel.verts.contains(&a) { self.sel.verts.clone() } else { [a].into() };
                from.remove(&b);
                self.merge_from = None;
                self.hover = Default::default();
                self.run(scene, |s, sel| ops::merge_into(s, sel, &from, b));
            }
        }
    }
    pub(super) fn merge_draw(&self, scene: &BuildScene, painter: &egui::Painter, rect: Rect, ptr: Option<Pos2>) {
        let (Some(a), Some(p), Some(id)) = (self.merge_from, ptr, self.active_mesh(scene)) else { return };
        let Some(o) = scene.obj(id) else { return };
        let Some(v) = o.mesh.verts.get(a as usize) else { return };
        let s = self.screen(rect, scene.world_of(id).transform_point3(emesh::v3(*v)));
        let q = egui::pos2(rect.min.x + s.x, rect.min.y + s.y);
        let col = crate::theme::DECORATION;
        painter.line_segment([q, p], egui::Stroke::new(1.5, col));
        painter.circle_filled(q, 4.0, col);
    }
    pub(super) fn separate_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Face);
        let Some(p) = ptr else { return };
        let hit = self.tool_mesh(scene, self.ray(rect, p));
        self.hover = Default::default();
        let active = self.active_mesh(scene);
        if let Some(h) = &hit {
            if Some(h.id) == active && self.sel.mode == Mode::Face {
                self.hover.face = h.face;
            }
        }
        if !(pressed && hovered) {
            return;
        }
        let Some(h) = hit else { return };
        let Some(f) = h.face else { return };
        let f = f as usize;
        if Some(h.id) != active {
            self.sel.set_objs(vec![h.id], scene);
            self.set_mode(scene, Mode::Face);
        }
        let Some(o) = scene.obj(h.id) else { return };
        let faces = if self.sel.faces.contains(&f) { self.sel.faces.clone() } else { emesh::connected_faces(&o.mesh, f) };
        if faces.len() >= o.mesh.faces.len() {
            crate::modules::notify_brief(
                "This mesh is one connected piece: select the faces to split off with the Select tool, then click one of them",
            );
            return;
        }
        self.sel.faces = faces;
        self.run(scene, |s, sel| ops::separate(s, sel));
    }
    pub(super) fn mirror_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool) {
        self.want_mode(scene, Mode::Object);
        let Some(p) = ptr else { return };
        let Some(h) = self.tool_mesh(scene, self.ray(rect, p)) else { return };
        let axis = self.mirror_axis;
        let w = scene.world_of(h.id);
        if let Some(o) = scene.obj(h.id) {
            let (a, b) = BuildScene::local_bounds(o);
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let c = |x: f32, y: f32| {
                let mut q = Vec3::ZERO;
                q[u] = x;
                q[v] = y;
                w.transform_point3(q)
            };
            let r = [c(a[u], a[v]), c(b[u], a[v]), c(b[u], b[v]), c(a[u], b[v])];
            for i in 0..4 {
                helpers::line(&mut self.transient.lines_top, r[i], r[(i + 1) % 4], [0.45, 0.75, 1.0, 1.0]);
            }
        }
        if !(pressed && hovered) {
            return;
        }
        self.sel.set_objs(vec![h.id], scene);
        if self.mirror_sym {
            let d = w.inverse().transform_point3(h.point)[axis];
            let dir = if d >= 0.0 { 1.0 } else { -1.0 };
            self.run(scene, |s, sel| ops::symmetrize_axis(s, sel, axis, dir));
        } else {
            let s = self.sel.clone();
            self.run(scene, |sc, _| ops::mirror(sc, &s, axis));
        }
    }
    pub(super) fn linked_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        mods: egui::Modifiers,
    ) {
        if self.sel.mode == Mode::Object {
            self.want_mode(scene, Mode::Face);
        }
        let Some(p) = ptr else { return };
        let hit = self.tool_mesh(scene, self.ray(rect, p));
        self.hover = Default::default();
        let active = self.active_mesh(scene);
        if let Some(h) = &hit {
            if Some(h.id) == active && self.sel.mode == Mode::Face {
                self.hover.face = h.face;
            }
        }
        if !(pressed && hovered) {
            return;
        }
        let Some(h) = hit else { return };
        let Some(f) = h.face else { return };
        if Some(h.id) != active {
            self.sel.set_objs(vec![h.id], scene);
            if self.sel.mode == Mode::Object {
                self.set_mode(scene, Mode::Face);
            }
        }
        let Some(o) = scene.obj(h.id) else { return };
        let fs = emesh::connected_faces(&o.mesh, f as usize);
        if !mods.shift {
            self.sel.clear_sub();
        }
        match self.sel.mode {
            Mode::Vertex => self.sel.verts.extend(emesh::verts_of_faces(&o.mesh, &fs)),
            Mode::Edge => self.sel.edges.extend(emesh::edges_of_faces(&o.mesh, &fs)),
            _ => self.sel.faces.extend(fs),
        }
        self.sel.touch();
        self.set_tool(Tool::Select);
    }
    fn hole_matrix(&self, scene: &BuildScene, target: ObjId, p: Vec3, n: Vec3, t: Vec3, size: [f32; 2]) -> Mat4 {
        let o = &self.hole;
        let b = t.cross(n);
        let (mut sx, mut sz) = (size[0], size[1]);
        if !matches!(o.shape, "box" | "wedge") {
            let u = sx.max(sz);
            sx = u;
            sz = u;
        }
        let diag = scene.obj(target).map_or(10.0, |ob| {
            let (a, c) = ops::world_box(ob, scene.world_of(target));
            a.distance(c)
        });
        let lift = diag * 0.01 + 0.01;
        let (sy, at) = if o.shape == "sphere" {
            (sx.max(sz), p)
        } else if o.through {
            (diag * 2.2, p)
        } else {
            (o.depth + lift, p - n * (o.depth - lift) * 0.5)
        };
        Mat4::from_cols((t * sx).extend(0.0), (n * sy).extend(0.0), (b * sz).extend(0.0), at.extend(1.0))
    }
    pub(super) fn hole_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<Pos2>, hovered: bool, pressed: bool, down: bool) {
        if self.hole.unit.as_ref().is_none_or(|u| u.0 != self.hole.shape) {
            self.hole.unit = Some((self.hole.shape, unit_shape(self.hole.shape)));
        }
        self.want_mode(scene, Mode::Object);
        let Some(p) = ptr else { return };
        let ray = self.ray(rect, p);
        if let Some(mut d) = self.hole.drag.take() {
            if let Some(q) = on_plane(ray, d.p, d.n) {
                let v = q - d.p;
                let b = d.t.cross(d.n);
                if p.distance(d.start) > 4.0 {
                    d.size = if matches!(self.hole.shape, "box" | "wedge") {
                        [(v.dot(d.t).abs() * 2.0).max(0.02), (v.dot(b).abs() * 2.0).max(0.02)]
                    } else {
                        [(v.length() * 2.0).max(0.02); 2]
                    };
                }
            }
            let m = self.hole_matrix(scene, d.target, d.p, d.n, d.t, d.size);
            self.hud = format!("Hole {:.2} x {:.2} m", d.size[0], d.size[1]);
            if down {
                self.draw_hole(m);
                self.hole.drag = Some(d);
                return;
            }
            self.hole.size = d.size;
            let Some((_, unit)) = &self.hole.unit else { return };
            let id = scene.add_mesh_object("Hole", unit.clone());
            if let Some(o) = scene.obj_mut(id) {
                o.set_local(m);
                o.cutter = true;
                o.cutter_target = Some(d.target);
            }
            scene.touch();
            self.sel.mode = Mode::Object;
            self.sel.clear_sub();
            self.sel.set_objs(vec![id], scene);
            self.set_tool(Tool::Select);
            self.gizmo_mode = GizmoMode::Translate;
            self.hole_return = true;
            self.commit(scene, "place hole");
            return;
        }
        let Some(h) = self.tool_mesh(scene, ray) else { return };
        let right = self.cam.forward().cross(Vec3::Y);
        let t = (right - h.normal * right.dot(h.normal)).try_normalize().unwrap_or_else(|| h.normal.any_orthonormal_vector());
        self.draw_hole(self.hole_matrix(scene, h.id, h.point, h.normal, t, self.hole.size));
        if pressed && hovered {
            self.hole.drag = Some(HoleDrag { target: h.id, p: h.point, n: h.normal, t, size: self.hole.size, start: p });
        }
    }
    fn draw_hole(&mut self, m: Mat4) {
        let Some((_, u)) = &self.hole.unit else { return };
        let c = [1.0, 0.28, 0.22, 1.0];
        for f in &u.faces {
            let l = f.v.len();
            for i in 0..l {
                let (a, b) = (emesh::v3(u.verts[f.v[i] as usize]), emesh::v3(u.verts[f.v[(i + 1) % l] as usize]));
                helpers::line(&mut self.transient.lines_top, m.transform_point3(a), m.transform_point3(b), c);
            }
        }
    }
    pub(super) fn has_options(&self, scene: &BuildScene) -> bool {
        (self.kind == Kind::Model && matches!(self.tool, Tool::VPaint | Tool::ModelPaint | Tool::Annotate | Tool::Brush))
            || self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.cutter)
            || self.last_op.is_some()
            || (self.tool == Tool::Select && self.sel.mode != Mode::Object)
            || matches!(
                self.tool,
                Tool::Bone
                    | Tool::Pose
                    | Tool::Hole
                    | Tool::Opening
                    | Tool::Path
                    | Tool::Subdivide
                    | Tool::LoopCut
                    | Tool::Collider
                    | Tool::Fog
                    | Tool::Merge
                    | Tool::Mirror
                    | Tool::Clip
                    | Tool::Poly
                    | Tool::Sculpt
                    | Tool::Scatter
                    | Tool::Brush
            )
    }
    pub(super) fn tool_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let cutter = self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| o.cutter);
        if cutter {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Hole").strong());
                if crate::theme::btn(ui, "Cut hole (Enter)").clicked() {
                    self.cut_hole(scene);
                }
                if crate::theme::btn(ui, "Cancel (Esc)").clicked() {
                    self.cancel_hole(scene);
                }
                ui.small("Move (W), rotate (E) or scale (R) the red shape first if you need to");
            });
            return;
        }
        if self.last_op.as_ref().is_some_and(|md| {
            scene.obj(md.base.id).is_none_or(|o| o.rev != md.after)
                || !matches!(self.tool, Tool::Extrude | Tool::Inset | Tool::Bevel | Tool::LoopCut)
        }) {
            self.last_op = None;
        }
        if let Some(mut md) = self.last_op.take() {
            let (mut ch, mut done) = (false, false);
            ui.horizontal_wrapped(|ui| {
                let (l, suffix, speed) = match md.kind {
                    DragKind::Extrude => ("Extrude", " m", 0.01),
                    DragKind::Inset => ("Inset", "", 0.005),
                    DragKind::Bevel => ("Bevel", " m", 0.005),
                    _ => ("Slide", "", 0.005),
                };
                ui.label(egui::RichText::new(l).strong());
                let r = ui.add(crate::theme::drag_value(&mut md.amount).speed(speed).suffix(suffix).max_decimals(3));
                ch = r.changed();
                done = r.drag_stopped() || r.lost_focus();
                if md.kind == DragKind::LoopCut {
                    ui.label("cuts");
                    let c = ui.add(crate::theme::drag_value(&mut md.cuts).range(1..=16));
                    ch |= c.changed();
                    done |= c.drag_stopped() || c.lost_focus();
                }
            });
            if ch {
                Self::modal_apply(&mut md, scene);
            }
            if done {
                self.key = (0, 0);
                self.commit(scene, "adjust");
                if let Some(o) = scene.obj(md.base.id) {
                    md.after = o.rev;
                }
            }
            self.last_op = Some(md);
            return;
        }
        if self.tool == Tool::Select && (self.sel.mode != Mode::Object || self.kind == Kind::Model && self.soft_on) {
            ui.horizontal_wrapped(|ui| {
                crate::forge_ui::toggle(
                    ui,
                    &mut self.soft_on,
                    "Soft move",
                    "Moving also pulls what is nearby, fading out over this distance. O",
                );
                if self.soft_on {
                    ui.add(crate::theme::drag_value(&mut self.soft_radius).speed(0.02).range(0.02..=100.0).suffix(" m"))
                        .on_hover_text("The mouse wheel changes this while you move");
                    if self.kind == Kind::Model {
                        crate::theme::kit::ComboBox::from_id_salt("prop_shape")
                            .selected_text(self.mk.prop_shape.label())
                            .width(96.0)
                            .show_ui(ui, |ui| {
                                for (s, l) in xform::PropShape::ALL {
                                    crate::theme::kit::selectable_value(ui, &mut self.mk.prop_shape, s, l);
                                }
                            });
                        if self.sel.mode != Mode::Object {
                            crate::forge_ui::toggle(
                                ui,
                                &mut self.mk.prop_connected,
                                "Connected only",
                                "Only pulls vertices joined to the selection along edges",
                            );
                        }
                    }
                }
                if let Some(id) = self.active_mesh(scene) {
                    let mut on = scene.obj(id).is_some_and(|o| o.sym_x);
                    if crate::forge_ui::toggle(ui, &mut on, "Mirror X", "Edit both sides at once. Tools apply to the mirrored part too") {
                        if let Some(o) = scene.obj_mut(id) {
                            o.sym_x = on;
                        }
                        self.commit(scene, "mirror editing");
                    }
                }
            });
        }
        if matches!(self.tool, Tool::Bone | Tool::Pose) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(self.tool.name()).strong());
                let has = scene.objects.iter().any(|o| o.kind == ObjKind::Bone);
                let mesh = self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()));
                if ui
                    .add_enabled(has && mesh, crate::theme::kit::Button::new("Skin selected mesh to bones"))
                    .on_hover_text("Each vertex follows the nearest bones, then test it with Pose (P). Replaces any earlier skin")
                    .on_disabled_hover_text("Needs bones in the scene and a selected mesh")
                    .clicked()
                {
                    let s = self.sel.clone();
                    self.run(scene, |sc, _| ops::auto_skin(sc, &s));
                }
            });
            return;
        }
        match self.tool {
            Tool::Opening => self.opening_options(ui),
            Tool::Path => self.path_options(ui),
            Tool::Clip => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Clip").strong());
                    for (k, l) in [(0u8, "Keep front"), (1, "Keep back"), (2, "Keep both")] {
                        if crate::theme::kit::selectable_label(ui, self.lv.clip.keep == k, l).on_hover_text("Tab cycles").clicked() {
                            self.lv.clip.keep = k;
                        }
                    }
                    ui.separator();
                    ui.label("Hollow walls");
                    ui.add(crate::theme::drag_value(&mut self.lv.clip.wall).speed(0.01).range(0.01..=10.0).suffix(" m"));
                    if crate::theme::btn(ui, "Hollow selection").clicked() {
                        self.hollow(scene);
                    }
                });
            }
            Tool::Room => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Room").strong());
                    ui.label("Wall thickness");
                    ui.add(crate::theme::drag_value(&mut self.lv.clip.wall).speed(0.01).range(0.02..=4.0).suffix(" m"));
                    crate::forge_ui::toggle(ui, &mut self.lv.clip.roof, "Ceiling", "Off leaves the top open");
                    crate::forge_ui::toggle(
                        ui,
                        &mut self.lv.clip.carve,
                        "Join rooms",
                        "A room drawn over another one opens the walls between them",
                    );
                });
            }
            Tool::Poly => self.poly_options(ui, scene),
            Tool::Brush => self.brush_options(ui, scene),
            Tool::Annotate => self.annotate_options(ui, scene),
            Tool::VPaint if self.kind == Kind::Model => self.vpaint_options(ui, scene),
            Tool::ModelPaint if self.kind == Kind::Model => self.texture_tool_options(ui),
            Tool::Sculpt => self.sculpt_options(ui, scene),
            Tool::Scatter => self.scatter_options(ui, scene),
            Tool::Hole => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Hole").strong());
                    for (k, l) in HOLE_SHAPES {
                        if crate::theme::kit::selectable_label(ui, self.hole.shape == k, l).clicked() {
                            self.hole.shape = k;
                        }
                    }
                    ui.separator();
                    for (k, l, tip) in [
                        (true, "Through", "Goes all the way through the mesh you drew on"),
                        (false, "Pocket", "Stops at this depth and leaves a floor"),
                    ] {
                        if crate::theme::kit::selectable_label(ui, self.hole.through == k, l).on_hover_text(tip).clicked() {
                            self.hole.through = k;
                        }
                    }
                    if !self.hole.through {
                        ui.add(crate::theme::drag_value(&mut self.hole.depth).speed(0.01).range(0.01..=100.0).suffix(" m"));
                    }
                    if self.active_mesh(scene).is_some() {
                        ui.separator();
                        if crate::theme::btn_any(ui, "Use selected mesh as the shape")
                            .on_hover_text("Any closed mesh works. It cuts every visible, unlocked mesh it touches")
                            .clicked()
                        {
                            self.run(scene, |s, sel| ops::set_cutter(s, sel, true));
                        }
                    }
                });
            }
            Tool::Subdivide => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Subdivide").strong());
                    for (k, l, tip) in [
                        (false, "Flat", "Splits the clicked face and keeps the shape. Shift-click for the whole mesh"),
                        (true, "Smooth", "Rounds the whole mesh you click"),
                    ] {
                        if crate::theme::kit::selectable_label(ui, self.subdiv_smooth == k, l).on_hover_text(tip).clicked() {
                            self.subdiv_smooth = k;
                        }
                    }
                });
            }
            Tool::Merge => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Merge").strong());
                    ui.separator();
                    ui.label("by distance");
                    ui.add(crate::theme::drag_value(&mut self.merge_eps).speed(0.005).range(0.0001..=10.0).suffix(" m"));
                    if crate::theme::btn_any(ui, "Merge close vertices")
                        .on_hover_text("Fuses vertices closer than this: the selected ones, or the whole mesh if none are selected")
                        .clicked()
                    {
                        let e = self.merge_eps;
                        self.run(scene, |s, sel| ops::weld(s, sel, e));
                    }
                });
            }
            Tool::Mirror => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Mirror").strong());
                    for (k, l) in gizmo::AXIS_NAMES.into_iter().enumerate() {
                        if crate::theme::kit::selectable_label(ui, self.mirror_axis == k, l).clicked() {
                            self.mirror_axis = k;
                        }
                    }
                    ui.separator();
                    for (k, l, tip) in [
                        (false, "Flip", "Flips the whole mesh across the blue plane"),
                        (true, "Symmetrize", "Keeps the side you click and copies it to the other side"),
                    ] {
                        if crate::theme::kit::selectable_label(ui, self.mirror_sym == k, l).on_hover_text(tip).clicked() {
                            self.mirror_sym = k;
                        }
                    }
                    if let Some(id) = self.active_mesh(scene) {
                        ui.separator();
                        let mut on = scene.obj(id).is_some_and(|o| o.sym_x);
                        if crate::forge_ui::toggle(
                            ui,
                            &mut on,
                            "Mirror-X editing",
                            "Moving a vertex also moves its partner on the other side of X",
                        ) {
                            if let Some(o) = scene.obj_mut(id) {
                                o.sym_x = on;
                            }
                            self.commit(scene, "mirror editing");
                        }
                    }
                });
            }
            Tool::LoopCut => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Loop cut").strong());
                    ui.label("cuts");
                    ui.add(crate::theme::drag_value(&mut self.cut_n).range(1..=8));
                });
            }
            Tool::Collider => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Collider").strong());
                    for (k, l, tip) in [
                        (0u8, "None", "Plain model"),
                        (1, "Mesh + collider", "Visible and solid (-col)"),
                        (2, "Collider only", "Invisible and solid (-colonly)"),
                    ] {
                        if crate::theme::kit::selectable_label(ui, self.col_pick.0 == k, l).on_hover_text(tip).clicked() {
                            self.col_pick.0 = k;
                        }
                    }
                    ui.separator();
                    for (k, l, tip) in
                        [(false, "Exact", "Matches every face"), (true, "Convex", "Simplified hull, cheaper and works on moving bodies")]
                    {
                        if crate::theme::kit::selectable_label(ui, self.col_pick.1 == k, l).on_hover_text(tip).clicked() {
                            self.col_pick.1 = k;
                        }
                    }
                    ui.small("Click meshes to apply");
                });
            }
            Tool::Fog => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Fog wall").strong());
                    if self.active_mesh(scene).is_some() && crate::theme::btn(ui, "Turn selected mesh into fog").clicked() {
                        for id in self.sel.objs.clone() {
                            if let Some(o) = scene.obj_mut(id) {
                                if o.is_mesh() && o.fog.is_none() {
                                    o.fog = Some(FogVol::default());
                                    o.collision = Collision::None;
                                    o.cutter = false;
                                }
                            }
                        }
                        scene.touch();
                        self.commit(scene, "fog wall");
                    }
                });
            }
            _ => {}
        }
    }
    pub(super) fn cut_hole(&mut self, scene: &mut BuildScene) {
        let back = self.hole_return;
        self.run(scene, |s, sel| ops::apply_cutters(s, sel));
        if back {
            self.set_tool(Tool::Hole);
        }
        self.picker.invalidate();
    }
    pub(super) fn cancel_hole(&mut self, scene: &mut BuildScene) {
        let back = self.hole_return;
        self.run(scene, |s, sel| ops::delete_selection(s, sel));
        if back {
            self.set_tool(Tool::Hole);
        }
    }
}
