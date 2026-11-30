use super::*;
use egui::{pos2, vec2, Color32, Key, PointerButton, Rect};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex, OnceLock, RwLock}, time::Instant};

pub mod csg; pub mod meshtools; pub mod meshplus; pub mod meshcut; pub mod voxel; pub mod modmore; pub(crate) mod vgroups; pub mod uv_tools; pub mod curves; pub mod text3d; mod curveedit; mod textedit; pub mod xform; pub mod viewtools; pub mod collections; pub mod vpaint; pub mod texfx; pub mod graph; pub mod geonodes; pub mod nodeui; mod paintmore; pub mod matmore; pub mod matnodes; pub mod formats; pub mod pathtrace; pub mod composite; pub mod simulate; mod formatui; mod normalbake; mod rendering; pub use rendering::posed as posed_at; mod physics; pub mod rig; pub mod constraints; mod multires; mod geonodewin; mod tools; mod uv_editor; pub mod multisel; pub mod emesh; pub mod model; pub mod bvh; pub mod camera; pub mod sel; pub mod helpers; pub mod render; pub mod picker; pub mod gizmo; pub mod foliage; pub mod ops; pub mod glb; pub mod import; pub mod bevel; mod model_keys; mod model_ops; pub mod unwrap; pub mod weights; pub mod journey; pub mod render_image; pub mod atlas; pub mod modelpaint; pub mod modifiers; mod modpanel; mod level; pub(crate) mod levelgen; mod texlevel; mod play; mod checker; mod cliptool; pub(crate) mod shapes; mod terrain; pub mod entities; pub mod sprite; mod panels; mod animating; mod viewport; mod scenario; mod mpaint; pub mod sculptmesh; mod brush;
use camera::*; use helpers::*; use model::*; use sel::*;

static SCENE: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
static LEVEL: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
pub fn level_handle() -> Arc<RwLock<BuildScene>> { LEVEL.get_or_init(|| Arc::new(RwLock::new(BuildScene::default()))).clone() }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Model, Level }
impl Kind {
    pub fn allows(self, t: Tool) -> bool { match self {
        Kind::Level => !matches!(t, Tool::Bone | Tool::Pose | Tool::VPaint | Tool::ModelPaint | Tool::Brush | Tool::Weights | Tool::Curve),
        Kind::Model => !matches!(t, Tool::Room | Tool::Collider | Tool::Fog | Tool::Opening | Tool::Path | Tool::Clip | Tool::Measure | Tool::Poly | Tool::Sculpt | Tool::Scatter) } }
}
static KEYS: Mutex<Vec<ObjId>> = Mutex::new(Vec::new());
pub fn scene_handle() -> Arc<RwLock<BuildScene>> { SCENE.get_or_init(|| Arc::new(RwLock::new(BuildScene::default()))).clone() }
pub fn forget_scenes() { for handle in [scene_handle(), level_handle()] { *handle.write().unwrap_or_else(|e| e.into_inner()) = BuildScene::default(); } take_key_requests(); }
pub fn take_key_requests() -> Vec<ObjId> { std::mem::take(&mut *KEYS.lock().unwrap_or_else(|e| e.into_inner())) }

enum DragKind {
    Objects(Vec<(ObjId, Mat4, Mat4)>),
    Verts { id: ObjId, vs: Vec<u32>, world: Vec<Vec3>, inv: Mat4, part: Option<HashMap<u32, u32>>, x0: Vec<f32>, own: Vec<Vec3>,
        soft: Vec<(u32, Vec3, f32)>, soft_part: HashMap<u32, u32> },
}
struct GDrag { d: gizmo::Drag, kind: DragKind, moved: bool,
    free: bool, soft_obj: Vec<(ObjId, Mat4, Mat4, f32)> }
struct BlockSt { phase: u8, ax: usize, n: Vec3, d: f32, p0: Vec3, p1: Vec3, h: f32, room: bool }
struct BoneSt { head: Vec3, parent: Option<ObjId>, tail: Vec3, normal: Vec3 }
#[derive(Clone, Copy, PartialEq)] pub(crate) enum SideTab { Scene, Edit, Mods, Look }
struct Snap { label: String, scene: BuildScene }

pub struct BuildTab {
    pub(crate) kind: Kind,
    anim: Option<Box<crate::tabs::animate::Animator>>, animating: bool, anim_back: u8,
    modal_kind: GizmoMode, modal_num: String, modal_axis: Option<(usize, bool)>, modal_lock: Option<(usize, bool)>, modal_confirm: bool, modal_m0: Vec2, box_next: bool, hide_side: bool, hide_tools: bool, add_menu: Option<egui::Pos2>, no_menu: bool,
    gpu: Gpu, rs: egui_wgpu::RenderState, ball: Option<Box<matmore::BallView>>, matnodes: matnodes::MatNodeState, nbake: normalbake::State, formats: formatui::FormatState, rendering: rendering::RenderState, phys: physics::PhysState, phys_dirty: bool, hair_dirty: bool, rg: rig::RigState, solved_key: (u64, u64), geo_view: geonodewin::GeoView, r: render::Renderer, handle: Arc<RwLock<BuildScene>>, sel: Sel, list_anchor: Option<ObjId>, cam: Cam, picker: picker::Picker,
    tool: Tool, gizmo_mode: GizmoMode, local_space: bool, snap: bool, view: render::ViewOpts, active_mat: Option<MatId>, work_y: f32,
    undo: Vec<Snap>, undo_idx: usize, key: (u64, u64), initialized: bool,
    hover: render::Hover, last_hover_pos: Option<(f32, f32)>, gdrag: Option<GDrag>, gizmo_hover: Option<gizmo::Handle>, box_start: Option<egui::Pos2>, block: Option<BlockSt>, bone: Option<BoneSt>, painting: bool, brush: sculptmesh::BrushSet, sculpt: brush::SculptState, mover: Option<collections::Mover>, pm: paintmore::PaintMore, curve_ui: curveedit::CurveState, fonts: Option<Vec<(String, String)>>,
    mk: model_keys::State, side: SideTab, converting: Option<(std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>, std::path::PathBuf)>, toast: Option<(String, Instant)>, hud: String, vp_rect: Rect, block_depth: f32, paint_color: [f32; 3], paint_radius: f32, paint_strength: f32,
    cut_n: u32, extrude_dist: f32, inset_t: f32, light_kind: &'static str, clip: Vec<Object>, order: (u64, Vec<(usize, usize)>), transient: HelperGeo, thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    lgen: levelgen::GenOpts, path: level::PathTool, path_go: bool, vp_alt: bool, opening: level::Opening, bdrag: Option<level::BrushDrag>, shelf_drag: Option<String>, wp: weights::WeightState, journey: journey::JourneyState, still: render_image::StillState, env_dirty: bool, export_asked: bool, bundling: Option<crate::auto_export::Pending<(std::path::PathBuf, Result<usize, String>)>>, mp: mpaint::MPaint, bevel_w: f32, selftest: u8, ghost: Option<(String, Vec<(Vec3, Vec3)>, f32)>, last_edit_mode: Mode, new_prop: (String, String), rendered: bool, auto_view_set: bool, export_msg: String, knife: Vec<Vec3>, knife_hover: Option<Vec3>, quad: bool, pane: usize, panes: [Cam; 4], iso: Option<Vec<(ObjId, bool)>>, rename: Option<String>, history: bool, list_q: String, ctrl_held: bool, pending: Option<String>, uv: uv_editor::UvState, ref_opacity: f32, grab_axis: Option<usize>, last_op: Option<tools::Modal>, soft_on: bool, soft_radius: f32, vp_ppp: f32, tweak: Option<egui::Pos2>, grab: bool, grab_req: bool, knife_press: Option<egui::Pos2>, mat_drag: Option<u32>, vp_shift: bool, modal: Option<tools::Modal>, hole: tools::HoleTool, hole_return: bool, loop_prev: Option<(((u32, u32), u64, u32), Vec<(Vec3, Vec3)>)>, subdiv_smooth: bool, col_pick: (u8, bool), merge_from: Option<u32>, merge_eps: f32, mirror_axis: usize, mirror_sym: bool,
    shelf: u8,
    edge_cache: Option<(ObjId, u64, Arc<Vec<emesh::Edge>>)>,
    snap_vert: bool, popup: Option<(u8, egui::Pos2)>,
    lv: texlevel::LevelExt,
}

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { new_model(gpu, rs) }
pub fn new_model(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { let mut t = new_with(gpu, rs, scene_handle()); t.snap = false; t.last_edit_mode = Mode::Vertex; t.view.zup = true; Box::new(t) }
pub fn new_level(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { let mut t = new_with(gpu, rs, level_handle()); t.kind = Kind::Level; t.shelf = 1; t.toggle_quad(); Box::new(t) }
fn new_with(gpu: &Gpu, rs: &egui_wgpu::RenderState, handle: Arc<RwLock<BuildScene>>) -> BuildTab {
    BuildTab { kind: Kind::Model, anim: None, animating: false, anim_back: 0, modal_kind: GizmoMode::Translate, modal_num: String::new(), modal_axis: None, modal_lock: None, modal_confirm: false, modal_m0: Vec2::ZERO, box_next: false, hide_side: false, hide_tools: false, add_menu: None, no_menu: false, gpu: gpu.clone(), rs: rs.clone(), ball: None, matnodes: Default::default(), nbake: Default::default(), formats: Default::default(), rendering: Default::default(), phys: Default::default(), phys_dirty: false, hair_dirty: false, rg: Default::default(), solved_key: (0, 0), geo_view: Default::default(), r: render::Renderer::new(gpu, rs), handle, sel: Sel::default(), list_anchor: None, cam: Cam::default(), picker: picker::Picker::default(), tool: Tool::Select, gizmo_mode: GizmoMode::Translate, local_space: false, snap: true,
        view: render::ViewOpts::default(), active_mat: None, work_y: 0.0, undo: vec![], undo_idx: 0, key: (0, 0), initialized: false, hover: Default::default(), last_hover_pos: None, gdrag: None, gizmo_hover: None, box_start: None, block: None, bone: None, painting: false, brush: Default::default(), sculpt: Default::default(), mover: None, pm: Default::default(), curve_ui: Default::default(), fonts: None,
        mk: Default::default(), side: SideTab::Edit, converting: None, toast: None, hud: String::new(), vp_rect: Rect::NOTHING, block_depth: 0.0, paint_color: [1.0, 0.9, 0.7], paint_radius: 1.2, paint_strength: 1.0, cut_n: 1, extrude_dist: 0.5, inset_t: 0.25, light_kind: "omni", clip: vec![],
        wp: Default::default(), journey: Default::default(), still: Default::default(), env_dirty: false, export_asked: false, bundling: None, order: (0, vec![]), transient: Default::default(), thumbs: HashMap::new(), lgen: Default::default(), path: Default::default(), path_go: false, vp_alt: false, opening: Default::default(), bdrag: None, shelf_drag: None, mp: Default::default(), bevel_w: 0.1, selftest: 0, ghost: None, last_edit_mode: Mode::Face, new_prop: Default::default(), rendered: false, auto_view_set: false, export_msg: String::new(), knife: vec![], knife_hover: None, quad: false, pane: 0, panes: [Cam::default(), Cam::default(), Cam::default(), Cam::default()], iso: None, rename: None, history: false, list_q: String::new(), ctrl_held: false, pending: None, uv: Default::default(), ref_opacity: 0.5, grab_axis: None, last_op: None, soft_on: false, soft_radius: 1.0, vp_ppp: 1.0, tweak: None, grab: false, grab_req: false, knife_press: None, mat_drag: None, vp_shift: false, modal: None, hole: Default::default(), hole_return: false, loop_prev: None, subdiv_smooth: false, col_pick: (1, false), merge_from: None, merge_eps: 0.02, mirror_axis: 0, mirror_sym: false, shelf: 0, edge_cache: None, snap_vert: false, popup: None, lv: Default::default() }
}

impl BuildTab {
    fn push_snap(&mut self, scene: &BuildScene, label: &str) { self.push_owned(scene.clone(), label); }
    fn push_owned(&mut self, scene: BuildScene, label: &str) {
        let key = (scene.sgen, scene.xgen);
        self.undo.truncate(self.undo_idx + 1); self.undo.push(Snap { label: label.into(), scene }); if self.undo.len() > 150 { self.undo.remove(0); }
        self.undo_idx = self.undo.len() - 1; self.key = key;
    }
    fn commit(&mut self, scene: &mut BuildScene, label: &str) {
        if self.kind == Kind::Level { self.texture_lock(scene); }
        if scene.sync_linked() { scene.touch(); }
        if scene.link_modifiers() { scene.touch(); }
        if scene.sync_instances() { scene.touch(); }
        if constraints::solve(scene) { scene.touch_xf(); }
        if self.undo.get(self.undo_idx).is_some_and(|p| scene.fix_skins(&p.scene)) { self.toast("Skin updated: weights / joints adjusted to the edit"); }
        self.sel.validate(scene); self.push_snap(scene, label);
    }
    fn restore(&mut self, scene: &mut BuildScene, i: usize) { let godot = (scene.godot_dir.take(), scene.godot_sync, scene.export_env); *scene = self.undo[i].scene.clone(); (scene.godot_dir, scene.godot_sync, scene.export_env) = godot; scene.reindex(); scene.touch(); self.sel.validate(scene); self.key = (scene.sgen, scene.xgen); self.toast(format!("{}", self.undo[i].label)); }
    #[cfg(test)] fn do_undo_for_test(&mut self) { let h = self.handle.clone(); let mut g = h.write().unwrap_or_else(|e| e.into_inner()); self.do_undo(&mut g); }
    fn do_undo(&mut self, scene: &mut BuildScene) { if self.undo_idx > 0 { self.undo_idx -= 1; self.restore(scene, self.undo_idx); } }
    fn do_redo(&mut self, scene: &mut BuildScene) { if self.undo_idx + 1 < self.undo.len() { self.undo_idx += 1; self.restore(scene, self.undo_idx); } }
    fn toast(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now())); }
    fn run(&mut self, scene: &mut BuildScene, f: impl FnOnce(&mut BuildScene, &mut Sel) -> ops::R) { match f(scene, &mut self.sel) { Ok(l) => { self.sel.touch(); self.commit(scene, l); } Err(e) => self.toast(e) } }
    fn place(&self, at: Vec3, rot: f32) -> ops::Place { ops::Place { x: at.x, y: at.y, z: at.z, rot_y: rot, snap: self.snap } }
    fn view_center(&self) -> Vec3 { let t = self.cam.target; Vec3::new(t.x, self.work_y, t.z) }
    fn ensure_defaults(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        if scene.materials.is_empty() {
            let t = cx.shared.add_texture("checker", 64, 64, starter_checker()); let m = scene.new_material("checker", Some(t)); self.active_mat = Some(m);
        }
        if self.active_mat.is_none_or(|m| scene.mat(m).is_none()) { self.active_mat = scene.materials.first().map(|m| m.id); }
        if !self.initialized { self.initialized = true;
            if scene.objects.is_empty() {
                let level = self.kind == Kind::Level;
                let mut m = if level { emesh::make_box(8.0, 0.5, 8.0) } else { emesh::make_box(2.0, 2.0, 2.0) }; for f in m.faces.iter_mut() { f.m = self.active_mat; }
                let id = scene.add_mesh_object(if level { "Floor" } else { "Cube" }, m);
                if level { if let Some(o) = scene.obj_mut(id) { o.pos = [0.0, -0.25, 0.0]; o.collision = Collision::Trimesh; } }
                self.sel.set_objs(vec![id], scene);
                if !level { self.cam.target = Vec3::ZERO; self.cam.dist = 7.5; } }
            self.push_snap(scene, "open"); }
    }

    fn ndc(&self, rect: Rect, p: egui::Pos2) -> Vec2 { Vec2::new((p.x - rect.min.x) / rect.width() * 2.0 - 1.0, 1.0 - (p.y - rect.min.y) / rect.height() * 2.0) }
    fn ray(&self, rect: Rect, p: egui::Pos2) -> (Vec3, Vec3) { self.cam.ray(self.ndc(rect, p), rect.width() / rect.height()) }
    fn gsnap(&self, scene: &BuildScene) -> f32 { if self.snap { scene.grid } else { 0.0 } }
    fn pick_obj(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<picker::PickHit> {
        let (w, v) = (scene.world_matrices(), scene.effective_visible()); let pose = self.tool == Tool::Pose; let skinning = self.tool == Tool::Weights;
        self.picker.pick(scene, &w, &v, ray.0, ray.1, &move |o| if skinning { o.kind == ObjKind::Mesh } else { !pose || o.kind == ObjKind::Bone })
    }
    fn point_under(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<Vec3> {
        if let Some(h) = self.pick_obj(scene, ray) { return Some(h.point); }
        let (o, d) = ray; if d.y.abs() < 1e-6 { return None; } let t = (self.work_y - o.y) / d.y; if t > 0.0 { Some(o + d * t) } else { None }
    }
    fn gizmo_frame(&self, scene: &BuildScene) -> Option<(Vec3, [Vec3; 3])> {
        if !matches!(self.tool, Tool::Select | Tool::Pose) || self.block.is_some() { return None; }
        let id = self.sel.active()?; let o = scene.obj(id)?; let w = scene.world_of(id);
        let basis = self.gizmo_basis(scene);
        if self.gizmo_mode != GizmoMode::Translate { if let Some(at) = self.pivot_point(scene) { return Some((at, basis)); } }
        if self.sel.mode == Mode::Object {
            let org = if self.gizmo_mode == GizmoMode::Translate || self.sel.objs.len() < 2 { w.transform_point3(Vec3::ZERO) } else { self.sel.objs.iter().filter_map(|i| scene.obj(*i).map(|_| scene.world_of(*i).transform_point3(Vec3::ZERO))).sum::<Vec3>() / self.sel.objs.len() as f32 };
            Some((org, basis))
        } else if o.is_mesh() { let vs = self.sel.sel_verts(&o.mesh); if vs.is_empty() { return None; } Some((w.transform_point3(o.mesh.centroid(vs.iter())), basis)) } else { None }
    }
    fn focus(&mut self, scene: &BuildScene) {
        let ids: Vec<ObjId> = if self.sel.objs.is_empty() { scene.objects.iter().map(|o| o.id).collect() } else { self.sel.objs.clone() };
        let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        if self.sel.mode != Mode::Object { if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) { let w = scene.world_of(o.id); for v in self.sel.sel_verts(&o.mesh) { let p = w.transform_point3(Vec3::from(o.mesh.verts[v as usize])); mn = mn.min(p); mx = mx.max(p); } } }
        if mn.x > mx.x { let w = scene.world_matrices(); for id in ids { if let Some(i) = scene.idx(id) { let (a, b) = scene.world_bounds(i, &w[i]); mn = mn.min(a); mx = mx.max(b); } } }
        self.cam.frame(mn, mx); if self.quad { for (i, p) in self.panes.iter_mut().enumerate() { if i != self.pane { p.frame(mn, mx); } } }
    }

    fn begin_gizmo(&mut self, scene: &BuildScene, h: gizmo::Handle, view: &gizmo::GView, ray: (Vec3, Vec3), mouse: Vec2) {
        let d = gizmo::begin(self.gizmo_mode, h, view, ray, mouse);
        let kind = if self.sel.mode == Mode::Object {
            let selset: HashSet<ObjId> = self.sel.objs.iter().copied().collect();
            let has_anc = |o: &Object| { let mut p = o.parent.and_then(|p| scene.obj(p)); let mut n = 0; while let Some(q) = p { if selset.contains(&q.id) { return true; } n += 1; if n > 64 { break; } p = q.parent.and_then(|p| scene.obj(p)); } false };
            DragKind::Objects(self.sel.objs.iter().filter(|id| scene.obj(**id).is_some_and(|o| !has_anc(o))).map(|&id| { let o = scene.obj(id).unwrap(); let pinv = o.parent.map(|p| scene.world_of(p).inverse()).unwrap_or(Mat4::IDENTITY); (id, scene.world_of(id), pinv) }).collect())
        } else {
            let id = self.sel.active().unwrap(); let o = scene.obj(id).unwrap(); let w = scene.world_of(id); let vs: Vec<u32> = self.sel.sel_verts(&o.mesh).into_iter().collect();
            let part = if o.sym_x { Some(emesh::mirror_partners(&o.mesh, &vs, 0)) } else { None };
            let soft: Vec<(u32, Vec3, f32)> = if self.soft_on { let chosen: HashSet<u32> = vs.iter().copied().collect(); let r = self.soft_radius.max(0.001);
                xform::soft_distances(&o.mesh, &chosen, r, self.mk.prop_connected).into_iter().map(|(i, d)| (i, w.transform_point3(Vec3::from(o.mesh.verts[i as usize])), self.mk.prop_shape.weight(d, r, i))).collect() } else { vec![] };
            let soft_part = if o.sym_x && !soft.is_empty() { let ids: Vec<u32> = soft.iter().map(|x| x.0).collect(); emesh::mirror_partners(&o.mesh, &ids, 0) } else { HashMap::new() };
            let world: Vec<Vec3> = vs.iter().map(|&i| w.transform_point3(Vec3::from(o.mesh.verts[i as usize]))).collect();
            let own = if self.kind == Kind::Model && self.mk.pivot == model_ops::Pivot::Individual { model_ops::island_offsets(&o.mesh, &self.sel, &vs, &world, d.origin) } else { vec![] };
            DragKind::Verts { id, world, own, x0: vs.iter().map(|&i| o.mesh.verts[i as usize][0]).collect(), vs, inv: w.inverse(), part, soft, soft_part }
        };
        let soft_obj = match &kind { DragKind::Objects(ts) => self.soft_objects(scene, &ts.iter().map(|t| t.0).collect()), _ => vec![] };
        self.gdrag = Some(GDrag { d, kind, moved: false, free: false, soft_obj });
    }
    fn update_gizmo(&mut self, scene: &mut BuildScene, ray: (Vec3, Vec3), mouse: Vec2) {
        let snap = self.gsnap(scene); self.mk.snap_mark = None;
        let element = self.kind == Kind::Model && self.snap != self.ctrl_held && self.mk.snap_to != model_ops::SnapTo::Increment && self.gdrag.as_ref().is_some_and(|g| g.d.mode == GizmoMode::Translate);
        self.mk.snap_normal = None;
        let found = if element { self.element_delta(scene, ray, mouse) } else { None };
        let Some(g) = &mut self.gdrag else { return };
        let stepped = self.snap != self.ctrl_held && !element;
        let Some(delta) = gizmo::update(&g.d, ray, mouse, if stepped && !g.free { snap.max(0.0001) } else { 0.0 }) else { return };
        let delta = match (delta, g.free && stepped) { (gizmo::Delta::Translate(t), true) => { let s = snap.max(0.0001); gizmo::Delta::Translate(Vec3::new((t.x / s).round() * s, (t.y / s).round() * s, (t.z / s).round() * s)) } (d, _) => d };
        self.apply_delta(scene, found.map_or(delta, gizmo::Delta::Translate));
        if let Some(DragKind::Objects(ts)) = self.gdrag.as_ref().map(|g| &g.kind) { let moved: Vec<ObjId> = ts.iter().map(|t| t.0).collect(); if let Some(start) = self.undo.get(self.undo_idx) { scene.follow_skins(&start.scene, &moved); } }
    }
    fn element_delta(&mut self, scene: &BuildScene, ray: (Vec3, Vec3), mouse: Vec2) -> Option<Vec3> {
        let g = self.gdrag.as_ref()?; let size = Vec2::new(self.vp_rect.width(), self.vp_rect.height());
        let (mut objects, part, bases): (HashSet<ObjId>, Option<(ObjId, HashSet<u32>)>, Vec<Vec3>) = match &g.kind {
            DragKind::Objects(ts) => (ts.iter().map(|t| t.0).collect(), None, ts.iter().map(|t| t.1.w_axis.truncate()).collect()),
            DragKind::Verts { id, vs, world, soft, .. } => (HashSet::new(), Some((*id, vs.iter().copied().chain(soft.iter().map(|s| s.0)).collect())), world.clone()),
        };
        loop { let more: Vec<ObjId> = scene.objects.iter().filter(|o| o.parent.is_some_and(|p| objects.contains(&p)) && !objects.contains(&o.id)).map(|o| o.id).collect(); if more.is_empty() { break; } objects.extend(more); }
        let moving = model_ops::Moving { objects: &objects, part: part.as_ref().map(|p| (p.0, &p.1)) };
        let from = if bases.is_empty() { g.d.origin } else { bases.iter().sum::<Vec3>() / bases.len() as f32 };
        let (target, normal) = model_ops::snap_target(scene, &self.cam, size, mouse, ray, self.mk.snap_to, &moving, from)?;
        self.mk.snap_normal = normal;
        let base = bases.into_iter().min_by(|a, b| a.distance_squared(target).total_cmp(&b.distance_squared(target)))?;
        let mut delta = target - base;
        if !g.free { match g.d.handle { gizmo::Handle::Axis(a) => delta = g.d.basis[a] * delta.dot(g.d.basis[a]), gizmo::Handle::Plane(n) => delta -= g.d.basis[n] * delta.dot(g.d.basis[n]), _ => {} } }
        self.mk.snap_mark = Some(target);
        Some(delta)
    }
    pub(super) fn apply_delta(&mut self, scene: &mut BuildScene, delta: gizmo::Delta) {
        let Some(g) = &mut self.gdrag else { return };
        let (o, b) = (g.d.origin, g.d.basis);
        let delta_kind = match delta { gizmo::Delta::Translate(_) => 0, _ => 1 };
        let m = match delta {
            gizmo::Delta::Translate(t) => Mat4::from_translation(t),
            gizmo::Delta::Rotate { axis, angle } => Mat4::from_translation(o) * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), angle)) * Mat4::from_translation(-o),
            gizmo::Delta::Scale(s) => { let bm = Mat4::from_cols(b[0].extend(0.0), b[1].extend(0.0), b[2].extend(0.0), glam::Vec4::W); Mat4::from_translation(o) * bm * Mat4::from_scale(s) * bm.inverse() * Mat4::from_translation(-o) }
        };
        g.moved = true;
        match &g.kind {
            DragKind::Objects(ts) => {
                let each = self.kind == Kind::Model && self.mk.pivot == model_ops::Pivot::Individual && !matches!(delta_kind, 0);
                for (id, w0, pinv) in ts { if let Some(ob) = scene.obj_mut(*id) { let own = if each { let shift = Mat4::from_translation(w0.w_axis.truncate() - o); shift * m * shift.inverse() } else { m }; ob.set_local(*pinv * own * *w0); } }
                for (id, w0, pinv, weight) in &g.soft_obj { if let Some(ob) = scene.obj_mut(*id) { ob.set_local(*pinv * xform::part_way(m, *weight, o, *w0)); } }
                if let Some(normal) = self.mk.snap_normal.filter(|_| self.mk.snap_align && delta_kind == 0) { for (id, w0, pinv) in ts { if let Some(ob) = scene.obj_mut(*id) { let (scale, turn, _) = w0.to_scale_rotation_translation(); let at = m.transform_point3(w0.w_axis.truncate()); let facing = Quat::from_rotation_arc((turn * Vec3::Y).normalize(), normal) * turn; ob.set_local(*pinv * Mat4::from_scale_rotation_translation(scale, facing, at)); } } }
                scene.touch_xf(); }
            DragKind::Verts { id, vs, world, inv, part, x0, soft, soft_part, own } => {
                if let Some(ob) = scene.obj_mut(*id) { let clip = modifiers::clip_axes(ob); let mesh = ob.mesh_mut();
                    for (k, &vi) in vs.iter().enumerate() { let around = own.get(k).copied().filter(|_| delta_kind != 0).unwrap_or(Vec3::ZERO); mesh.verts[vi as usize] = inv.transform_point3(m.transform_point3(world[k] - around) + around).to_array(); }
                    for (vi, w0, t) in soft { let q = inv.transform_point3(w0.lerp(m.transform_point3(*w0), *t)).to_array(); mesh.verts[*vi as usize] = q; if let Some(&j) = soft_part.get(vi) { mesh.verts[j as usize] = [-q[0], q[1], q[2]]; } }
                    if let Some(part) = part { let inset: HashSet<u32> = vs.iter().copied().collect();
                        for (k, &vi) in vs.iter().enumerate() { let p = mesh.verts[vi as usize]; match part.get(&vi) { None => { if x0[k].abs() < 1e-4 { mesh.verts[vi as usize][0] = 0.0; } } Some(&j) => { if inset.contains(&j) && x0[k] < 0.0 { continue; } mesh.verts[j as usize] = [-p[0], p[1], p[2]]; } } } }
                    if clip.iter().any(|c| *c) { for (k, &vi) in vs.iter().enumerate() { let o0 = inv.transform_point3(world[k]); let p = &mut mesh.verts[vi as usize]; for ax in 0..3 { if clip[ax] && (o0[ax].abs() < 1e-4 || o0[ax] * p[ax] < 0.0) { p[ax] = 0.0; } } } } }
                scene.touch_xf();
            }
        }
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;
    use eframe::{egui_wgpu, wgpu};
    static ONE_VIEW_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    struct H { ctx: egui::Context, tab: BuildTab, gpu: Gpu, rs: egui_wgpu::RenderState, shared: Shared, t: f64, ev: Vec<egui::Event>, _turn: std::sync::MutexGuard<'static, ()> }
    impl H {
        fn new() -> H {
            let turn = ONE_VIEW_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()); let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
            let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
            let f = wgpu::TextureFormat::Bgra8Unorm; let gpu = Gpu { device: device.clone(), queue: queue.clone() };
            let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: f, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, f, Default::default()))) };
            let handle = Arc::new(RwLock::new(BuildScene::default())); let mut tab = match new_with(&gpu, &rs, handle) { t => t }; { let h = tab.handle.clone(); let mut g = h.write().unwrap_or_else(|e| e.into_inner()); let mut m = emesh::make_box(2.0, 2.0, 2.0); for f in m.faces.iter_mut() { f.m = None; } let id = g.add_mesh_object("Box", m); tab.sel.set_objs(vec![id], &g); tab.cam = Cam::default(); tab.snap = false; }
            let mut h = H { ctx: egui::Context::default(), tab, gpu, rs, shared: Shared::default(), t: 0.0, ev: vec![], _turn: turn }; h.frames(4); h
        }
        fn frame(&mut self) { self.t += 0.033; let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), time: Some(self.t), events: std::mem::take(&mut self.ev), ..Default::default() }; let (tab, gpu, rs, shared) = (&mut self.tab, &self.gpu, &self.rs, &mut self.shared); let _ = crate::theme::run_headless(&self.ctx, input, |ui| { let mut cx = TabCtx { gpu, rs, shared, dt: 0.033 }; tab.ui(ui, &mut cx); }); }
        fn frames(&mut self, n: usize) { for _ in 0..n { self.frame(); } }
        fn mv(&mut self, p: egui::Pos2) { self.ev.push(egui::Event::PointerMoved(p)); self.frames(2); }
        fn btn(&mut self, p: egui::Pos2, down: bool) { self.ev.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() }); self.frames(2); }
        fn drag(&mut self, a: egui::Pos2, b: egui::Pos2) { self.mv(a); self.mv(a); self.btn(a, true); for i in 1..=6 { let t = i as f32 / 6.0; self.mv(a + (b - a) * t); } self.btn(b, false); self.frames(2); }
        fn mesh(&self) -> emesh::EMesh { let g = self.tab.handle.read().unwrap_or_else(|e| e.into_inner()); (*g.objects[0].mesh).clone() }
        fn screen(&self, local: Vec3) -> egui::Pos2 { let g = self.tab.handle.read().unwrap_or_else(|e| e.into_inner()); let w = g.world_of(g.objects[0].id).transform_point3(local); let r = self.tab.vp_rect; let s = self.tab.cam.project(w, Vec2::new(r.width(), r.height())).0; egui::pos2(r.min.x + s.x, r.min.y + s.y) }
        fn visible_face(&self, m: &emesh::EMesh) -> usize { let eye = self.tab.cam.eye(); (0..m.faces.len()).max_by(|a, b| { let k = |i: usize| { let f = &m.faces[i]; (eye - m.face_center(f)).normalize().dot(m.face_normal(f).normalize()) }; k(*a).total_cmp(&k(*b)) }).unwrap() }
        fn visible_edge(&self, m: &emesh::EMesh) -> emesh::Edge { let f = &m.faces[self.visible_face(m)]; emesh::edge_key(f.v[0], f.v[1]) }
    }
    impl H {
        fn press(&mut self, key: egui::Key, modifiers: egui::Modifiers) { self.ev.push(egui::Event::ModifiersChanged(modifiers)); self.ev.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }); self.frames(2); self.ev.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }); self.ev.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE)); self.frames(1); }
        fn key(&mut self, key: egui::Key) { self.press(key, egui::Modifiers::NONE); }
        fn ctrl(&mut self, key: egui::Key) { self.press(key, egui::Modifiers { ctrl: true, command: true, ..Default::default() }); }
        fn click(&mut self, p: egui::Pos2) { self.mv(p); self.btn(p, true); self.btn(p, false); }
        fn click_with(&mut self, p: egui::Pos2, modifiers: egui::Modifiers) { self.mv(p); self.ev.push(egui::Event::ModifiersChanged(modifiers)); for pressed in [true, false] { self.ev.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers }); self.frames(2); } self.ev.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE)); self.frames(1); }
        fn faces(&mut self) -> usize { self.mesh().faces.len() }
        fn pick_front_face(&mut self) -> (usize, egui::Pos2, Vec3, Vec3) { self.tab.sel.mode = Mode::Face; self.tab.sel.clear_sub(); let m = self.mesh(); let f = self.visible_face(&m); self.tab.sel.faces.insert(f); self.tab.sel.touch(); self.frames(2); let (c, n) = (m.face_center(&m.faces[f]), m.face_normal(&m.faces[f]).normalize()); let p = self.screen(c); self.mv(p); (f, p, c, n) }
    }
    #[test] fn individual_origins_scale_each_chosen_face_about_itself() {
        let mut h = H::new(); h.tab.mk.pivot = model_ops::Pivot::Individual; h.tab.sel.mode = Mode::Face; h.tab.sel.clear_sub();
        let m = h.mesh(); let one = h.visible_face(&m); let n = m.face_normal(&m.faces[one]); let other = (0..6).find(|f| m.face_normal(&m.faces[*f]).dot(n) < -0.9).unwrap();
        h.tab.sel.faces.extend([one, other]); h.tab.sel.touch(); h.frames(2); let c = h.screen(Vec3::ZERO); h.mv(c + egui::vec2(160.0, 0.0));
        h.key(egui::Key::S); h.key(egui::Key::Num0); h.key(egui::Key::Period); h.key(egui::Key::Num5); h.key(egui::Key::Enter);
        let after = h.mesh();
        for f in [one, other] { let face = &after.faces[f]; let wide = face.v.iter().map(|v| (emesh::v3(after.verts[*v as usize]) - after.face_center(face)).length()).fold(0.0f32, f32::max); assert!((wide - 0.5f32.hypot(0.5)).abs() < 0.02, "face {f} is half as wide: {wide}"); }
        assert!((after.face_center(&after.faces[one]) - m.face_center(&m.faces[one])).length() < 0.02, "and stays where it was");
        assert!((after.face_center(&after.faces[other]) - m.face_center(&m.faces[other])).length() < 0.02);
    }
    #[test] fn alt_d_makes_copies_that_share_one_shape_until_made_single() {
        let mut h = H::new(); h.press(egui::Key::D, egui::Modifiers { alt: true, ..Default::default() }); h.key(egui::Key::Escape);
        let ids: Vec<ObjId> = h.tab.handle.read().unwrap().objects.iter().map(|o| o.id).collect(); assert_eq!(ids.len(), 2);
        assert_eq!(h.tab.handle.read().unwrap().sharers(ids[0]), vec![ids[1]]);
        { let mut g = h.tab.handle.write().unwrap(); g.obj_mut(ids[1]).unwrap().mesh_mut().verts[0] = [-3.0, -3.0, -3.0]; g.touch(); } h.frames(2);
        { let g = h.tab.handle.read().unwrap(); assert_eq!(g.obj(ids[0]).unwrap().mesh.verts[0], [-3.0, -3.0, -3.0], "editing the copy changes the original"); assert!(Arc::ptr_eq(&g.obj(ids[0]).unwrap().mesh, &g.obj(ids[1]).unwrap().mesh)); }
        let saved: HashMap<String, Vec<u8>> = h.tab.handle.read().unwrap().to_entries().into_iter().collect(); let mut back = BuildScene::from_entries(&saved).unwrap();
        assert_eq!(back.sharers(ids[0]), vec![ids[1]]); back.sync_linked(); assert!(Arc::ptr_eq(&back.obj(ids[0]).unwrap().mesh, &back.obj(ids[1]).unwrap().mesh), "still one shape after reopening");
        let mut g = h.tab.handle.write().unwrap(); assert!(model_keys::apply_transform(&mut g, &[ids[0]], false, true, true).unwrap_err().contains("Make Single User"));
        assert!(g.make_single_user(ids[1])); g.obj_mut(ids[1]).unwrap().mesh_mut().verts[0] = [-9.0, -9.0, -9.0]; g.sync_linked();
        assert_eq!(g.obj(ids[0]).unwrap().mesh.verts[0], [-3.0, -3.0, -3.0]); assert!(model_keys::apply_transform(&mut g, &[ids[0]], false, true, true).is_ok());
    }
    #[test] fn moving_snaps_the_object_onto_the_vertex_under_the_pointer() {
        let mut h = H::new(); let other = { let mut g = h.tab.handle.write().unwrap(); let id = g.add_mesh_object("Far", emesh::make_box(1.0, 1.0, 1.0)); g.obj_mut(id).unwrap().pos = [3.0, 0.0, 1.0]; g.touch(); id };
        h.frames(2); h.tab.snap = true; h.tab.mk.snap_to = model_ops::SnapTo::Vertex;
        let corner = { let g = h.tab.handle.read().unwrap(); let eye = h.tab.cam.eye(); let o = g.obj(other).unwrap(); let w = g.world_of(other); o.mesh.verts.iter().map(|v| w.transform_point3(Vec3::from(*v))).min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye))).unwrap() };
        let r = h.tab.vp_rect; let s = h.tab.cam.project(corner, Vec2::new(r.width(), r.height())).0; let at = egui::pos2(r.min.x + s.x, r.min.y + s.y);
        let start = h.screen(Vec3::ZERO); h.mv(start); h.key(egui::Key::G); h.mv(start.lerp(at, 0.5)); h.mv(at + egui::vec2(3.0, 2.0)); h.click(at + egui::vec2(3.0, 2.0));
        let g = h.tab.handle.read().unwrap(); let placed = Vec3::from(g.objects[0].pos); assert!((placed - corner).length() < 1e-3, "the origin lands on the vertex: {placed} against {corner}");
    }
    #[test] fn dragging_in_weight_paint_moves_weight_onto_the_chosen_bone() {
        let mut h = H::new(); let (mesh, bones) = { let mut g = h.tab.handle.write().unwrap(); let mesh = g.objects[0].id; let bones: Vec<ObjId> = [("low", -1.0f32), ("high", 0.0)].iter().map(|(name, y)| { let id = g.add_mesh_object(name, emesh::EMesh::default()); let o = g.obj_mut(id).unwrap(); o.kind = ObjKind::Bone; o.pos = [0.0, *y, 0.0]; o.length = 1.0; id }).collect(); g.touch(); ops::auto_skin(&mut g, &Sel { objs: vec![mesh], ..Sel::default() }).unwrap(); (mesh, bones) };
        h.tab.set_tool(Tool::Weights); h.tab.wp.bone = Some(bones[1]); h.tab.wp.value = 1.0; h.tab.wp.strength = 1.0; h.tab.wp.radius = 3.0; h.frames(3);
        assert!(!h.tab.transient.tris.is_empty(), "the weights show as colours on the mesh");
        let total = |h: &H| { let g = h.tab.handle.read().unwrap(); let k = g.obj(mesh).unwrap().skin.as_ref().unwrap(); let at = k.joints.iter().position(|j| *j == bones[1]).unwrap() as u16; (0..k.j.len()).map(|i| weights::weight_of(&k.j[i], &k.w[i], at)).sum::<f32>() };
        let before = total(&h); let a = h.screen(Vec3::new(-0.3, -0.9, 1.0)); let b = h.screen(Vec3::new(0.3, -0.9, 1.0)); h.drag(a, b); h.frames(2);
        let after = total(&h); assert!(after > before + 0.2, "painting moved weight to the bone: {before} to {after}");
        { let g = h.tab.handle.read().unwrap(); assert!(g.obj(mesh).unwrap().skin.as_ref().unwrap().w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-4)); }
        h.ctrl(egui::Key::Z); h.frames(2); assert!((total(&h) - before).abs() < 1e-3, "one undo takes the whole stroke back");
    }
    #[test] fn the_uv_editor_moves_scales_and_picks_islands_with_the_model_keys() {
        let mut h = H::new(); h.tab.uv.open = true; h.frames(4);
        let canvas = h.tab.uv.canvas; assert!(canvas.width() > 100.0, "the layout is on screen"); h.mv(canvas.center()); h.mv(canvas.center() + egui::vec2(1.0, 0.0));
        let uvs = |h: &H| h.mesh().faces.iter().flat_map(|f| f.uv.clone()).collect::<Vec<_>>();
        h.key(egui::Key::A); assert_eq!(h.tab.uv.sel.len(), 24, "A takes every corner");
        h.key(egui::Key::G); let before = uvs(&h); for k in [egui::Key::X, egui::Key::Num0, egui::Key::Period, egui::Key::Num2, egui::Key::Num5, egui::Key::Enter] { h.key(k); }
        let after = uvs(&h); assert!(h.tab.uv.modal.is_none()); assert!(!h.tab.grab, "the 3D view did not also start a move");
        let shift = (after[0][0] - before[0][0], after[0][1] - before[0][1]); assert!((shift.0 - 0.25).abs() < 1e-4 && shift.1.abs() < 1e-4, "G X 0.25 moves along U only: {shift:?}");
        h.key(egui::Key::S); for k in [egui::Key::Num0, egui::Key::Period, egui::Key::Num5, egui::Key::Enter] { h.key(k); }
        let small = uvs(&h); let wide = |v: &[[f32; 2]]| v.iter().map(|u| u[0]).fold(f32::MIN, f32::max) - v.iter().map(|u| u[0]).fold(f32::MAX, f32::min); assert!((wide(&small) - wide(&after) * 0.5).abs() < 1e-4);
        h.key(egui::Key::R); h.mv(canvas.center() + egui::vec2(80.0, 60.0)); h.key(egui::Key::Escape); assert_eq!(uvs(&h), small, "Escape gives the layout back");
        h.press(egui::Key::A, egui::Modifiers { alt: true, ..Default::default() }); assert!(h.tab.uv.sel.is_empty());
        h.ctrl(egui::Key::Z); h.frames(2); assert!((wide(&uvs(&h)) - wide(&after)).abs() < 1e-4, "undo takes the scale back");
    }
    #[test] fn a_bound_mesh_follows_when_it_is_moved_scaled_or_applied() {
        let mut s = BuildScene::default(); let mesh = s.add_mesh_object("Body", emesh::make_box(1.0, 1.0, 1.0));
        let bone = s.add_mesh_object("bone", emesh::EMesh::default()); { let o = s.obj_mut(bone).unwrap(); o.kind = ObjKind::Bone; o.length = 1.0; } s.touch();
        ops::auto_skin(&mut s, &Sel { objs: vec![mesh], ..Sel::default() }).unwrap();
        let seen = |s: &BuildScene| -> Vec<Vec3> { let i = s.idx(mesh).unwrap(); let w = s.world_matrices(); let m = s.skin_matrices(i, &w).unwrap(); let o = &s.objects[i]; let sk = o.skin.as_ref().unwrap(); o.mesh.verts.iter().enumerate().map(|(v, p)| (0..4).map(|k| w[i].transform_point3(m[sk.j[v][k] as usize].transform_point3(Vec3::from(*p))) * sk.w[v][k]).sum()).collect() };
        let flat = |s: &BuildScene| -> Vec<Vec3> { let w = s.world_of(mesh); s.obj(mesh).unwrap().mesh.verts.iter().map(|p| w.transform_point3(Vec3::from(*p))).collect() };
        let close = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).all(|(a, b)| a.distance(*b) < 1e-3);
        let before = s.clone(); s.obj_mut(mesh).unwrap().pos = [2.0, 0.0, 0.0]; s.obj_mut(mesh).unwrap().scl = [1.0, 3.0, 1.0]; s.touch(); s.fix_skins(&before);
        assert!(close(&seen(&s), &flat(&s)), "the shaded mesh sits where its outline is");
        let before = s.clone(); model_keys::apply_transform(&mut s, &[mesh], false, true, true).unwrap(); s.fix_skins(&before);
        assert!(close(&seen(&s), &flat(&s)) && close(&flat(&s), &flat(&before)), "apply scale leaves the rigged mesh where it was");
        let before = s.clone(); s.obj_mut(bone).unwrap().pos = [0.0, 0.5, 0.0]; s.touch(); s.fix_skins(&before);
        assert!(!close(&seen(&s), &flat(&s)), "moving a bone still deforms the mesh");
        let rest = s.clone(); s.obj_mut(mesh).unwrap().pos = [5.0, 0.0, 0.0]; s.follow_skins(&rest, &[mesh]); s.obj_mut(mesh).unwrap().pos = rest.obj(mesh).unwrap().pos; s.follow_skins(&rest, &[mesh]);
        assert!(close(&seen(&s), &seen(&rest)), "dragging away and back changes nothing");
    }
    #[test] fn bumps_are_lit_from_the_side_they_lean_towards() {
        let lean = |h: &mut H, rgb: [u8; 3]| -> f32 {
            let map = h.shared.add_texture("lean", 2, 2, [rgb[0], rgb[1], rgb[2], 255].repeat(4));
            { let mut g = h.tab.handle.write().unwrap(); let id = g.materials.iter().find(|m| m.name == "flat").unwrap().id; g.mat_mut(id).unwrap().set_normal_map(Some(map)); g.touch(); }
            h.frames(3); let (w, ph, px) = h.tab.r.read_pixels().unwrap(); let at = ((ph / 2 * w + w / 2) * 4) as usize; px[at..at + 3].iter().map(|v| *v as f32).sum()
        };
        let mut h = H::new();
        let toward = {
            let mut g = h.tab.handle.write().unwrap(); let first = g.objects[0].id; g.delete_objects(&[first].into_iter().collect());
            let mut quad = emesh::EMesh { verts: vec![[-2.0, -2.0, 0.0], [2.0, -2.0, 0.0], [2.0, 2.0, 0.0], [-2.0, 2.0, 0.0]], faces: vec![emesh::Face::new(vec![0, 1, 2, 3], None)], ..Default::default() };
            let mat = g.new_material("flat", None); { let m = g.mat_mut(mat).unwrap(); m.color = [0.5; 3]; m.roughness = 1.0; }
            quad.faces[0].m = Some(mat); quad.faces[0].uv = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]; quad.faces[0].tx.auto = false; g.add_mesh_object("Quad", quad);
            g.env.sun.on = true; g.env.sun.yaw = 230.0; g.env.sun.pitch = -40.0; g.env.fog.on = false; g.touch(); -g.env.sun_dir()
        };
        h.tab.cam.set_view(camera::ViewName::Front); h.tab.cam.target = Vec3::ZERO; h.tab.sel = Sel::default(); h.tab.view.helpers = false; h.tab.view.grid = false; h.tab.view.game = true;
        assert!(toward.x > 0.4 && toward.y > 0.4 && toward.z > 0.3, "the sun is up, to the right and in front: {toward}");
        let sideways = (lean(&mut h, [204, 128, 230]), lean(&mut h, [51, 128, 230])); assert_eq!(sideways.0 > sideways.1, toward.x > 0.0, "leaning along +U lights up when the sun is on that side: {sideways:?} sun {toward}");
        let upward = (lean(&mut h, [128, 204, 230]), lean(&mut h, [128, 51, 230])); assert_eq!(upward.0 > upward.1, toward.y > 0.0, "leaning up in the map lights up when the sun is above: {upward:?} sun {toward}");
    }
    #[test] fn every_flat_layout_shows_the_picture_the_right_way_up() {
        let mut h = H::new();
        let half: Vec<u8> = (0..16 * 16).flat_map(|i: u32| if i / 16 < 8 { [220u8, 20, 20, 255] } else { [20, 20, 220, 255] }).collect();
        let picture = h.shared.add_texture("halves", 16, 16, half);
        let quad = {
            let mut g = h.tab.handle.write().unwrap(); let first = g.objects[0].id; g.delete_objects(&[first].into_iter().collect());
            let mat = g.new_material("poster", Some(picture)); g.mat_mut(mat).unwrap().unlit = true;
            let mut m = emesh::EMesh { verts: vec![[-2.0, -2.0, 0.0], [2.0, -2.0, 0.0], [2.0, 2.0, 0.0], [-2.0, 2.0, 0.0]], faces: vec![emesh::Face::new(vec![0, 1, 2, 3], None)], ..Default::default() }; m.faces[0].m = Some(mat);
            let id = g.add_mesh_object("Poster", m); g.env.fog.on = false; g.touch(); id
        };
        h.tab.cam.set_view(camera::ViewName::Front); h.tab.cam.target = Vec3::ZERO; h.tab.sel = Sel::default(); h.tab.view.helpers = false; h.tab.view.grid = false; h.tab.view.game = true;
        for how in ["from view", "grid"] {
            { let mut g = h.tab.handle.write().unwrap(); let m = g.obj_mut(quad).unwrap().mesh_mut(); if how == "grid" { uv_editor::unwrap_grid(m, &[0], 0.0); } else { uv_editor::project_view(m, &[0], Vec3::X, Vec3::Y); } g.touch(); }
            h.frames(3); let (w, ph, px) = h.tab.r.read_pixels().unwrap();
            let colour = |dy: i32| { let at = (((ph as i32 / 2 + dy) as u32 * w + w / 2) * 4) as usize; [px[at], px[at + 2]] };
            let (above, below) = (colour(-(ph as i32) / 12), colour(ph as i32 / 12));
            assert!(above[0] > above[1] && below[1] > below[0], "{how}: red belongs on top and blue below, got {above:?} over {below:?}");
            let layout = uv_editor::layout_png(&h.mesh(), &[0], 32, 32); assert!(crate::project::decode_rgba(&layout).is_some());
        }
        let mut corner = emesh::make_plane(1.0, 1.0, 1, 1); corner.faces[0].uv = vec![[0.0, 0.0], [0.25, 0.0], [0.25, 0.25], [0.0, 0.25]];
        let (w, _, px) = crate::project::decode_rgba(&uv_editor::layout_png(&corner, &[0], 32, 32)).unwrap(); assert!(px[((24 * w + 0) * 4 + 3) as usize] > 0 && px[((2 * w + 0) * 4 + 3) as usize] == 0, "low V is drawn at the bottom of the saved layout");
    }
    #[test] fn render_image_gives_a_see_through_picture_and_a_turning_sprite_sheet() {
        let mut h = H::new();
        { let mut g = h.tab.handle.write().unwrap(); let id = g.objects[0].id; let mat = g.new_material("red", None); { let m = g.mat_mut(mat).unwrap(); m.color = [0.9, 0.1, 0.1]; m.unlit = true; } for f in g.obj_mut(id).unwrap().mesh_mut().faces.iter_mut() { f.m = Some(mat); } g.env.fog.on = false; g.touch(); }
        h.frames(2); h.tab.sel = Sel::default();
        let scene = h.tab.handle.read().unwrap().clone();
        let (w, ph, px) = h.tab.still_pixels(&scene, &h.shared, (96, 96), true, 1, true).unwrap(); assert_eq!((w, ph), (96, 96));
        let at = |px: &[u8], w: u32, x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; [px[i], px[i + 1], px[i + 2], px[i + 3]] };
        assert_eq!(at(&px, w, 1, 1), [0, 0, 0, 0], "the corner is see-through"); let middle = at(&px, w, 48, 48); assert!(middle[3] == 255 && middle[0] > 150 && middle[1] < 80, "the box is solid red: {middle:?}");
        assert!(px.chunks(4).any(|p| p[3] > 0 && p[3] < 255), "edges are soft"); assert!(px.chunks(4).filter(|p| p[3] > 0).all(|p| p[0] > 100), "no dark rim on the soft edges");
        let (sw, sh, sheet) = h.tab.still_pixels(&scene, &h.shared, (64, 64), true, 8, true).unwrap(); assert_eq!((sw, sh), (512, 64));
        for k in 0..8 { assert_eq!(at(&sheet, sw, k * 64 + 32, 32)[3], 255, "direction {k} shows the model"); assert_eq!(at(&sheet, sw, k * 64 + 1, 1)[3], 0); }
        let width = |k: u32| (0..64).filter(|x| (0..64).any(|y| at(&sheet, sw, k * 64 + x, y)[3] > 128)).count();
        assert!(width(0) != width(1), "the camera really turns: {} and {}", width(0), width(1));
        let (_, _, solid) = h.tab.still_pixels(&scene, &h.shared, (64, 64), false, 1, true).unwrap(); assert!(solid.chunks(4).all(|p| p[3] == 255));
        h.tab.cam.set_view(camera::ViewName::Front); let (fw, _, front) = h.tab.still_pixels(&scene, &h.shared, (64, 64), true, 4, true).unwrap(); assert_eq!(fw, 256); assert!(front.chunks(4).any(|p| p[3] == 255));
        h.frames(3); assert!(h.tab.r.read_pixels().is_some_and(|(w, _, _)| w > 96), "the viewport goes back to its own size");
        h.key(egui::Key::F12); assert!(h.tab.still.open); h.frames(2);
    }
    #[test] fn a_broken_scroll_value_never_blanks_the_view() {
        let mut c = Cam::default(); let before = c.dist; c.zoom(f32::NAN); c.zoom(f32::INFINITY); assert_eq!(c.dist, before); c.zoom(120.0); assert!(c.dist < before && c.dist.is_finite());
    }
    #[test] fn numpad_five_switches_between_perspective_and_orthographic() {
        let mut h = H::new(); let before = h.tab.cam.eye(); h.key(egui::Key::Num5); assert!(h.tab.cam.flat && h.tab.cam.is_ortho()); assert_eq!(h.tab.cam.eye(), before, "same angle");
        h.key(egui::Key::Num5); assert!(!h.tab.cam.is_ortho()); h.tab.cam.set_view(camera::ViewName::Top); h.key(egui::Key::Num5); assert!(h.tab.cam.view == camera::ViewName::Persp && !h.tab.cam.is_ortho()); assert!(h.tab.cam.eye().y > h.tab.cam.target.y + h.tab.cam.dist * 0.99, "still looking down");
    }
    #[test] fn q_opens_the_tools_you_starred_and_numbers_run_them() {
        let mut h = H::new(); h.key(egui::Key::Q); assert!(h.tab.mk.menu.is_none(), "nothing starred yet");
        h.tab.toggle_favourite("Shade Smooth"); h.tab.toggle_favourite("Duplicate Linked"); h.tab.toggle_favourite("Shade Flat"); h.tab.toggle_favourite("Duplicate Linked");
        assert_eq!(h.tab.favourites().clone(), vec!["Shade Smooth".to_string(), "Shade Flat".to_string()]);
        h.key(egui::Key::Q); assert!(h.tab.mk.menu.as_ref().is_some_and(|m| m.kind == model_keys::MenuKind::Favourites)); h.frames(2);
        h.key(egui::Key::Num1); assert!(h.tab.mk.menu.is_none()); assert!(h.tab.handle.read().unwrap().objects[0].smooth);
        h.key(egui::Key::Q); h.key(egui::Key::Num2); assert!(!h.tab.handle.read().unwrap().objects[0].smooth);
        h.key(egui::Key::F3); h.frames(3); assert!(h.tab.mk.search.is_some());
    }
    #[test] fn ctrl_number_sets_the_subdivision_level() {
        let mut h = H::new(); let level = |h: &H| { let g = h.tab.handle.read().unwrap(); g.objects[0].mods.iter().find_map(|m| match m.kind { modifiers::ModKind::Subsurf { levels, .. } => Some(levels), _ => None }) };
        h.ctrl(egui::Key::Num2); assert_eq!(level(&h), Some(2)); h.ctrl(egui::Key::Num0); assert_eq!(level(&h), Some(0)); h.ctrl(egui::Key::Num3); assert_eq!(level(&h), Some(3));
        assert_eq!(h.tab.handle.read().unwrap().objects[0].mods.len(), 1, "one modifier, changed in place");
    }
    #[test] fn model_extrude_follows_the_face_normal_until_clicked() {
        let mut h = H::new(); let (_, p, c, n) = h.pick_front_face(); let before = h.mesh(); let to = h.screen(c + n * 0.8);
        h.key(egui::Key::E); assert!(h.tab.grab, "E extrudes and starts moving"); assert_eq!(h.faces(), before.faces.len() + 4);
        h.mv(p.lerp(to, 0.5)); h.mv(to); h.click(to); assert!(!h.tab.grab, "a click places it");
        let after = h.mesh(); for v in &after.verts[before.verts.len()..] { let d = emesh::v3(*v) - c; let along = d.dot(n); assert!(along > 0.3, "pulled out along the normal: {along}"); }
        let first = emesh::v3(after.verts[before.verts.len()]); assert!(before.verts.iter().any(|o| (first - emesh::v3(*o)).cross(n).length() < 1e-3), "no sideways drift");
    }
    #[test] fn model_inset_and_bevel_follow_the_mouse_without_holding_a_button() {
        let mut h = H::new(); let (_, p, _, _) = h.pick_front_face(); let n0 = h.faces();
        h.key(egui::Key::I); assert!(h.tab.mk.keyed && h.tab.modal.is_some(), "I starts an inset"); h.mv(p + egui::vec2(70.0, 0.0)); assert_eq!(h.faces(), n0 + 4); h.click(p + egui::vec2(70.0, 0.0));
        assert!(!h.tab.mk.keyed && h.tab.modal.is_none() && h.tab.tool == Tool::Select && h.tab.sel.mode == Mode::Face, "click confirms and returns to select"); assert_eq!(h.faces(), n0 + 4);
        h.ctrl(egui::Key::Z); assert_eq!(h.faces(), n0, "Ctrl Z undoes it");
        let (_, p, _, _) = h.pick_front_face(); h.key(egui::Key::I); h.mv(p + egui::vec2(60.0, 0.0)); h.key(egui::Key::Escape); assert_eq!(h.faces(), n0, "Esc cancels"); assert!(!h.tab.mk.keyed);
        let m = h.mesh(); let e = h.visible_edge(&m); h.tab.sel.mode = Mode::Edge; h.tab.sel.clear_sub(); h.tab.sel.edges.insert(e); h.tab.sel.touch(); h.frames(2);
        let at = h.screen((emesh::v3(m.verts[e.0 as usize]) + emesh::v3(m.verts[e.1 as usize])) * 0.5); h.mv(at); h.ctrl(egui::Key::B); assert!(h.tab.modal.is_some(), "Ctrl B starts a bevel"); h.mv(at + egui::vec2(30.0, 30.0)); h.click(at + egui::vec2(30.0, 30.0)); assert!(h.faces() > n0, "bevelled"); assert!(h.tab.modal.is_none());
    }
    #[test] fn model_loop_cut_takes_a_click_to_cut_and_a_click_to_place() {
        let mut h = H::new(); h.tab.sel.mode = Mode::Edge; h.tab.sel.touch(); h.frames(2); let m = h.mesh(); let e = h.visible_edge(&m); let at = h.screen((emesh::v3(m.verts[e.0 as usize]) + emesh::v3(m.verts[e.1 as usize])) * 0.5); h.mv(at);
        h.ctrl(egui::Key::R); assert!(h.tab.mk.keyed && h.tab.tool == Tool::LoopCut); h.mv(at + egui::vec2(1.0, 0.0));
        h.ev.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }); h.frames(2); assert_eq!(h.tab.cut_n, 2, "the wheel adds cuts");
        h.click(at); assert!(h.tab.modal.is_some(), "first click cuts and starts sliding"); h.click(at); assert!(h.tab.modal.is_none() && !h.tab.mk.keyed, "second click places it"); assert_eq!(h.faces(), m.faces.len() + 8, "two rings");
    }
    #[test] fn model_menus_work_from_the_keyboard() {
        let mut h = H::new(); h.pick_front_face(); let n0 = h.faces(); h.key(egui::Key::X); assert!(h.tab.mk.menu.as_ref().is_some_and(|m| m.kind == model_keys::MenuKind::Delete)); assert_eq!(h.faces(), n0, "X asks first");
        h.key(egui::Key::F); assert!(h.tab.mk.menu.is_none()); assert_eq!(h.faces(), n0 - 1, "F in the menu deletes faces"); h.ctrl(egui::Key::Z); assert_eq!(h.faces(), n0);
        h.pick_front_face(); h.key(egui::Key::M); h.key(egui::Key::C); assert!(h.mesh().verts.len() < 8, "merged at centre"); h.ctrl(egui::Key::Z);
        h.pick_front_face(); h.key(egui::Key::X); h.key(egui::Key::Escape); assert!(h.tab.mk.menu.is_none()); assert_eq!(h.faces(), n0);
    }
    #[test] fn model_tab_search_and_repeat() {
        let mut h = H::new(); h.tab.last_edit_mode = Mode::Vertex; h.key(egui::Key::Tab); assert_eq!(h.tab.sel.mode, Mode::Vertex); h.key(egui::Key::Num3); assert_eq!(h.tab.sel.mode, Mode::Face); h.key(egui::Key::Tab); assert_eq!(h.tab.sel.mode, Mode::Object);
        h.key(egui::Key::Tab); h.key(egui::Key::A); assert_eq!(h.tab.sel.faces.len(), 6);
        let at = h.tab.vp_rect.center(); h.mv(at); h.key(egui::Key::F3); assert!(h.tab.mk.search.is_some()); h.ev.push(egui::Event::Text("triang".into())); h.frames(2); h.key(egui::Key::Enter); assert!(h.tab.mk.search.is_none()); assert_eq!(h.faces(), 12, "search ran Triangulate");
        h.ctrl(egui::Key::Z); h.press(egui::Key::R, egui::Modifiers::SHIFT); assert_eq!(h.faces(), 12, "Shift R repeats it");
    }
    #[test] fn model_axis_keys_cycle_global_local_free() {
        let mut h = H::new(); h.frames(1); let p = h.tab.vp_rect.center(); h.mv(p); h.key(egui::Key::G); assert!(h.tab.grab);
        h.key(egui::Key::X); assert_eq!((h.tab.modal_lock, h.tab.mk.local_axis), (Some((0, false)), false)); h.key(egui::Key::X); assert_eq!((h.tab.modal_lock, h.tab.mk.local_axis), (Some((0, false)), true)); h.key(egui::Key::X); assert_eq!(h.tab.modal_lock, None);
        h.key(egui::Key::Y); h.key(egui::Key::Num2); h.key(egui::Key::Enter); let g = h.tab.handle.read().unwrap(); assert!((g.objects[0].pos[1] - 2.0).abs() < 1e-3, "typed 2 on Y: {:?}", g.objects[0].pos);
    }
    #[test] fn model_z_is_up_in_model() {
        let mut h = H::new(); h.tab.view.zup = true; h.frames(1); let p = h.tab.vp_rect.center(); h.mv(p);
        for (key, amount) in [(egui::Key::Z, egui::Key::Num2), (egui::Key::Y, egui::Key::Num3)] { h.key(egui::Key::G); h.key(key); h.key(amount); h.key(egui::Key::Enter); }
        let at = h.tab.handle.read().unwrap().objects[0].pos; assert!((at[1] - 2.0).abs() < 1e-3, "G Z 2 goes up: {at:?}"); assert!((at[2] + 3.0).abs() < 1e-3, "G Y 3 goes away from the front view: {at:?}");
        assert_eq!([model_keys::shown_axis(true, 2).2, model_keys::axis_name(true, 1)], ["Z", "Z"]);
    }
    #[test] fn model_wheel_adds_bevel_segments() {
        let mut h = H::new(); h.frames(1); let m = h.mesh(); let e = h.visible_edge(&m); h.tab.sel.mode = Mode::Edge; h.tab.sel.clear_sub(); h.tab.sel.edges.insert(e); h.tab.sel.touch(); h.frames(2); let at = h.screen((emesh::v3(m.verts[e.0 as usize]) + emesh::v3(m.verts[e.1 as usize])) * 0.5); h.mv(at); h.ctrl(egui::Key::B); h.mv(at + egui::vec2(30.0, 30.0)); let one = h.faces();
        for _ in 0..2 { h.ev.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }); h.frames(2); }
        assert_eq!(h.faces(), one + 2, "three segments"); h.click(at + egui::vec2(30.0, 30.0)); assert_eq!(h.faces(), one + 2); assert!(h.tab.modal.is_none());
    }
    #[test] fn model_hide_in_edit_mode_comes_back_with_alt_h_or_leaving_edit_mode() {
        let mut h = H::new(); let (f, _, _, _) = h.pick_front_face(); h.key(egui::Key::H); assert!(h.mesh().faces[f].hidden && h.tab.sel.faces.is_empty()); assert_eq!(h.mesh().visible_triangles().len(), 10);
        h.key(egui::Key::A); assert_eq!(h.tab.sel.faces.len(), 5, "select all skips hidden faces");
        h.press(egui::Key::H, egui::Modifiers::ALT); assert!(!h.mesh().faces[f].hidden); assert_eq!(h.tab.sel.faces.len(), 6);
        h.pick_front_face(); h.key(egui::Key::H); h.key(egui::Key::Tab); h.frames(2); assert!(h.mesh().faces.iter().all(|f| !f.hidden), "nothing stays hidden outside edit mode");
    }
    #[test] fn model_pressing_g_twice_slides_an_edge_loop() {
        let mut h = H::new(); { let hd = h.tab.handle.clone(); let mut g = hd.write().unwrap(); let o = &mut g.objects[0]; let e = emesh::EdgeTable::build(&o.mesh).edges[0]; let ring = emesh::loop_cut(o.mesh_mut(), e, 1); let edges = emesh::EdgeTable::build(&o.mesh).edges.into_iter().filter(|e| ring.contains(&e.0) && ring.contains(&e.1)).collect(); h.tab.sel.mode = Mode::Edge; h.tab.sel.edges = edges; h.tab.sel.touch(); g.touch(); h.tab.commit(&mut g, "ring"); } h.frames(2);
        let before = h.mesh(); let p = h.tab.vp_rect.center(); h.mv(p); h.key(egui::Key::G); h.key(egui::Key::G); assert!(h.tab.mk.keyed && h.tab.modal.is_some(), "the second G starts a slide");
        h.mv(p + egui::vec2(60.0, 25.0)); let moved = h.mesh(); assert_eq!((moved.verts.len(), moved.faces.len()), (before.verts.len(), before.faces.len())); let steps: Vec<Vec3> = before.verts.iter().zip(&moved.verts).map(|(a, b)| emesh::v3(*b) - emesh::v3(*a)).filter(|d| d.length() > 1e-3).collect(); assert_eq!(steps.len(), 4); assert!(steps.iter().all(|d| d.normalize().dot(steps[0].normalize()) > 0.99), "{steps:?}");
        h.click(p + egui::vec2(60.0, 25.0)); assert!(h.tab.modal.is_none());
    }
    #[test] fn model_rip_opens_the_mesh_and_starts_moving() {
        let mut h = H::new(); let m = h.mesh(); let e = h.visible_edge(&m); h.tab.sel.mode = Mode::Edge; h.tab.sel.clear_sub(); h.tab.sel.edges.insert(e); h.tab.sel.touch(); h.frames(2);
        let at = h.screen((emesh::v3(m.verts[e.0 as usize]) + emesh::v3(m.verts[e.1 as usize])) * 0.5); h.mv(at + egui::vec2(0.0, 12.0)); h.key(egui::Key::V); assert!(h.tab.grab, "rip then move"); assert_eq!(h.mesh().verts.len(), 10); h.key(egui::Key::Escape); assert_eq!(h.mesh().verts.len(), 10, "Esc keeps the rip and puts it back");
    }
    #[test] fn model_adjust_last_operation_changes_the_same_undo_step() {
        let mut h = H::new(); h.pick_front_face(); h.key(egui::Key::I); let p = h.tab.vp_rect.center(); h.mv(p); h.mv(p + egui::vec2(40.0, 0.0)); h.click(p + egui::vec2(40.0, 0.0)); let steps = h.tab.undo.len(); assert!(h.tab.mk.adjust.is_some());
        h.key(egui::Key::F9); assert!(h.tab.mk.adjust.as_ref().unwrap().open); h.tab.mk.adjust.as_mut().unwrap().what = model_ops::Adjust::Inset { amount: 0.5, depth: 0.0, outset: false, individual: false }; { let hd = h.tab.handle.clone(); let mut g = hd.write().unwrap(); h.tab.apply_adjust(&mut g); } h.frames(2);
        assert_eq!(h.tab.undo.len(), steps, "no extra undo step"); let m = h.mesh(); let inner = m.faces.iter().take(6).map(|f| { let c = m.face_center(f); f.v.iter().map(|v| emesh::v3(m.verts[*v as usize]).distance(c)).fold(0.0, f32::max) }).fold(f32::MAX, f32::min); assert!((inner - 2.0f32.sqrt() * 0.5).abs() < 0.01, "half size: {inner}");
        h.ctrl(egui::Key::Z); assert_eq!(h.faces(), 6, "one undo removes it");
    }
    #[test] fn model_shift_a_adds_default_sized_meshes_at_the_cursor() {
        let mut h = H::new(); h.frames(1); h.tab.mk.cursor = Vec3::new(3.0, 1.0, -2.0); let hd = h.tab.handle.clone(); { let mut g = hd.write().unwrap(); let pl = ops::Place { x: 3.0, y: 1.0, z: -2.0, rot_y: 0.0, snap: false }; ops::add_primitive(&mut g, &mut h.tab.sel, &mut h.shared, "cylinder", &pl, None).unwrap(); h.tab.as_model_primitive(&mut g, "cylinder"); let o = g.obj(h.tab.sel.active().unwrap()).unwrap(); assert_eq!(o.pos, [3.0, 1.0, -2.0]); let b = o.mesh.bounds(); assert!(((b.max.y - b.min.y) - 2.0).abs() < 1e-3 && (b.max.y + b.min.y).abs() < 1e-3, "centred on its origin"); assert_eq!(o.mesh.faces.len(), 34, "32 sides and two caps"); }
        h.tab.mk.adjust.as_mut().unwrap().what = model_ops::Adjust::Primitive { key: "cylinder", segments: 8, rings: 16, size: 2.0 }; { let mut g = hd.write().unwrap(); h.tab.apply_adjust(&mut g); assert_eq!(g.obj(h.tab.sel.active().unwrap()).unwrap().mesh.faces.len(), 10); }
    }
    #[test] fn model_individual_origins_scale_each_object_in_place() {
        let mut h = H::new(); let hd = h.tab.handle.clone(); let ids = { let mut g = hd.write().unwrap(); let a = g.objects[0].id; let b = g.add_mesh_object("B", emesh::make_box(1.0, 1.0, 1.0)); g.obj_mut(b).unwrap().pos = [4.0, 0.0, 0.0]; g.touch(); h.tab.sel.set_objs(vec![a, b], &g); h.tab.commit(&mut g, "two"); [a, b] }; h.frames(2);
        h.tab.mk.pivot = model_ops::Pivot::Individual; let p = h.tab.vp_rect.center() + egui::vec2(200.0, 0.0); h.mv(p); h.key(egui::Key::S); h.key(egui::Key::Num3); h.key(egui::Key::Enter);
        let g = hd.read().unwrap(); assert!((g.obj(ids[1]).unwrap().pos[0] - 4.0).abs() < 1e-3, "it stays where it was"); for id in ids { assert!((g.obj(id).unwrap().scl[0] - 3.0).abs() < 1e-3); }
    }
    #[test] fn model_shift_click_and_ctrl_click_select_like_expected() {
        let mut h = H::new(); let (first, p, _, _) = h.pick_front_face(); h.tab.sel.clear_sub(); h.tab.sel.touch(); h.frames(1);
        h.click(p); assert_eq!(h.tab.sel.faces.len(), 1); assert!(h.tab.sel.faces.contains(&first));
        h.frames(20); h.click_with(p, egui::Modifiers::SHIFT); assert!(h.tab.sel.faces.is_empty(), "shift click on a selected face removes it");
        let m = h.mesh(); let apart = (0..6).find(|f| *f != first && m.faces[*f].v.iter().all(|v| !m.faces[first].v.contains(v))).unwrap(); let path = model_keys::shortest_path(&m, model_keys::Elem::Face(first), model_keys::Elem::Face(apart)).unwrap(); assert_eq!(path.len(), 3, "opposite faces of a cube are three steps");
    }
    #[test] fn loop_cut_click_cuts_in_the_middle_and_drag_slides() {
        let mut h = H::new(); h.tab.set_tool(Tool::LoopCut); h.frames(2); assert_eq!(h.tab.sel.mode, Mode::Edge, "the tool switches to edges");
        let m0 = h.mesh(); let e = h.visible_edge(&m0); let (a, b) = (emesh::v3(m0.verts[e.0 as usize]), emesh::v3(m0.verts[e.1 as usize])); let (mid, q) = (h.screen((a + b) * 0.5), h.screen(a.lerp(b, 0.75)));
        h.drag(mid, q); let m1 = h.mesh(); assert_eq!(m1.faces.len(), m0.faces.len() + 4, "one ring cut"); let axis = (b - a).normalize(); let new: Vec<f32> = m1.verts[m0.verts.len()..].iter().map(|p| (emesh::v3(*p) - a).dot(axis) / a.distance(b)).collect(); assert!(new.iter().all(|t| (t - 0.75).abs() < 0.08), "the ring follows the mouse to 3/4: {new:?}"); assert!(new.iter().all(|t| (t - new[0]).abs() < 0.001), "the ring stays flat: {new:?}");
        h.tab.do_undo_for_test(); h.frames(2); assert_eq!(h.mesh().faces.len(), m0.faces.len(), "undo removes it");
        let m0 = h.mesh(); let e = h.visible_edge(&m0); let (a, b) = (emesh::v3(m0.verts[e.0 as usize]), emesh::v3(m0.verts[e.1 as usize])); let p = h.screen((a + b) * 0.5); h.drag(p, p); assert_eq!(h.mesh().faces.len(), m0.faces.len() + 4, "a plain click still cuts");
    }
    #[test] fn extrude_drag_pulls_a_face_out_and_esc_style_zero_drag_does_nothing() {
        let mut h = H::new(); h.tab.set_tool(Tool::Extrude); h.frames(2); assert_eq!(h.tab.sel.mode, Mode::Face);
        let m0 = h.mesh(); let f = h.visible_face(&m0); let (c, n) = (m0.face_center(&m0.faces[f]), m0.face_normal(&m0.faces[f]).normalize()); let (p, q) = (h.screen(c), h.screen(c + n)); h.drag(p, p); assert_eq!(h.mesh().faces.len(), m0.faces.len(), "no drag, no extrude");
        h.drag(p, q); let m1 = h.mesh(); assert_eq!(m1.faces.len(), m0.faces.len() + 4); let far = m1.verts.iter().map(|v| (emesh::v3(*v) - c).dot(n)).fold(f32::MIN, f32::max); assert!((far - 1.0).abs() < 0.2, "pulled about one metre: {far}"); assert!(h.tab.last_op.is_some(), "the amount can still be typed");
    }
    #[test] fn dragging_a_face_moves_it_and_empty_space_draws_a_box() {
        let mut h = H::new(); h.frames(1); h.tab.sel.mode = Mode::Face; h.tab.sel.touch(); h.frames(2); let m0 = h.mesh(); let f = h.visible_face(&m0); let c = m0.face_center(&m0.faces[f]); let p = h.screen(c);
        h.drag(p, p + egui::vec2(60.0, 0.0)); let m1 = h.mesh(); assert_eq!(m1.faces.len(), m0.faces.len()); let moved = m1.verts.iter().zip(&m0.verts).filter(|(a, b)| emesh::v3(**a).distance(emesh::v3(**b)) > 0.01).count(); assert_eq!(moved, m0.faces[f].v.len(), "exactly that face's vertices moved"); assert!(h.tab.sel.faces.contains(&f), "and it got selected");
        let r = h.tab.vp_rect; let m2 = h.mesh(); h.drag(r.min + egui::vec2(10.0, 10.0), r.min + egui::vec2(40.0, 40.0)); assert_eq!(h.mesh().verts, m2.verts, "empty space moves nothing");
    }
    #[test] fn locked_modes_stay_locked() { let mut h = H::new(); for (t, m) in [(Tool::LoopCut, Mode::Edge), (Tool::Bevel, Mode::Edge), (Tool::Inset, Mode::Face), (Tool::Merge, Mode::Vertex), (Tool::Hole, Mode::Object), (Tool::Block, Mode::Object)] { h.tab.set_tool(t); h.tab.sel.mode = Mode::Vertex; if m == Mode::Vertex { h.tab.sel.mode = Mode::Edge; } h.frames(2); assert_eq!(h.tab.sel.mode, m, "{:?}", t); assert!(!t.modes().is_empty() && t.modes().contains(&m)); } h.tab.set_tool(Tool::Extrude); h.tab.sel.mode = Mode::Edge; h.frames(2); assert_eq!(h.tab.sel.mode, Mode::Edge, "extrude allows edges"); }
    #[test] fn uv_editor_click_drag_moves_a_face_and_undo_restores() {
        let mut h = H::new(); h.tab.uv.open = true; h.tab.uv.pixel_snap = false; h.frames(4); let c = h.tab.uv.canvas; assert!(c.width() > 100.0, "the window opened: {c:?}");
        { let hd = h.tab.handle.clone(); let mut g = hd.write().unwrap_or_else(|e| e.into_inner()); let o = &mut g.objects[0]; let all: Vec<usize> = (0..o.mesh.faces.len()).collect(); uv_editor::unwrap_grid(o.mesh_mut(), &all, 0.0); g.touch(); } h.frames(3);
        let m0 = h.mesh(); let side = (c.width().min(c.height()) - 12.0).max(16.0); let area = Rect::from_center_size(c.center(), vec2(side, side)); let f0 = &m0.faces[0]; let mid = f0.uv.iter().fold([0.0, 0.0], |a, u| [a[0] + u[0] / f0.uv.len() as f32, a[1] + u[1] / f0.uv.len() as f32]); let p = egui::pos2(area.min.x + mid[0] * side, area.max.y - mid[1] * side); h.drag(p, p + vec2(20.0, 10.0));
        let m1 = h.mesh(); assert_eq!(m1.verts, m0.verts, "the model does not move"); let d = m1.faces[0].uv[0][0] - m0.faces[0].uv[0][0]; assert!((d - 20.0 / side).abs() < 0.01, "moved with the mouse: {d}"); let down = m1.faces[0].uv[0][1] - m0.faces[0].uv[0][1]; assert!((down + 10.0 / side).abs() < 0.01, "dragging down lowers V, as on the model: {down}"); assert_eq!(m1.faces[1].uv, m0.faces[1].uv, "other faces stay"); h.tab.do_undo_for_test(); h.frames(2); assert_eq!(h.mesh().faces[0].uv, m0.faces[0].uv);
    }
    #[test] fn references_are_locked_and_never_exported() {
        let mut h = H::new(); let hd = h.tab.handle.clone(); let (mut sel, mut shared) = (Sel::default(), Shared::default()); { let mut g = hd.write().unwrap_or_else(|e| e.into_inner()); let id = ops::add_reference(&mut g, &mut sel, &mut shared, "body", 4, 8, vec![255; 4 * 4 * 8], 0, 0.5); let o = g.obj(id).unwrap(); assert!(o.reference && o.locked); assert_eq!(o.mesh.faces.len(), 1); let b = o.mesh.bounds(); assert!(((b.max.y - b.min.y) / (b.max.x - b.min.x) - 2.0).abs() < 0.01, "keeps the image's shape"); assert_eq!(shared.textures[0].rgba[3], 127);
            let bytes = glb::export_glb_plain(&g, &shared).unwrap(); let t = String::from_utf8_lossy(&bytes); assert!(!t.contains("Reference"), "not in the export"); assert!(t.contains("Box")); ops::set_reference_opacity(&g, &mut shared, 1.0); assert_eq!(shared.textures[0].rgba[3], 255); } h.frames(1);
    }
    #[test] fn skinning_gives_valid_weights_that_do_not_move_the_rest_pose() {
        let h = H::new(); let hd = h.tab.handle.clone(); let mut g = hd.write().unwrap_or_else(|e| e.into_inner()); let mut sel = Sel::default(); let id = g.objects[0].id; let b1 = ops::add_bone(&mut g, &mut sel, Vec3::new(0.0, -1.0, 0.0), Vec3::ZERO, None); ops::add_bone(&mut g, &mut sel, Vec3::ZERO, Vec3::Y, Some(b1)); sel.set_objs(vec![id], &g); ops::auto_skin(&mut g, &sel).unwrap(); let o = g.obj(id).unwrap(); assert!(o.valid_skin().is_some()); let i = g.idx(id).unwrap(); let w = g.world_matrices(); let m = g.skin_matrices(i, &w).unwrap(); for x in m { assert!((x.to_cols_array().iter().zip(Mat4::IDENTITY.to_cols_array()).map(|(a, b)| (a - b).abs()).sum::<f32>()) < 0.001, "{x:?}"); }
        let bytes = glb::export_glb(&g, &Shared::default()).unwrap(); assert!(String::from_utf8_lossy(&bytes).contains("\"skins\""), "the skin is exported");
    }
    #[test] fn four_views_each_draw_and_the_hovered_one_takes_input() {
        let mut h = H::new(); h.tab.toggle_quad(); h.frames(3); assert_eq!(h.tab.pane, 3); let r = h.tab.vp_rect; let front = pos2(r.min.x - r.width() / 2.0 - 2.0 + 0.0, r.min.y - 0.0) ; let _ = front;
        let area = Rect::from_min_max(pos2(r.min.x - r.width() - 2.0, r.min.y - r.height() - 2.0), r.max); h.mv(pos2(area.max.x - 40.0, area.min.y + 40.0)); assert_eq!(h.tab.pane, 1); assert_eq!(h.tab.cam.view, ViewName::Front, "top right is the front view"); h.frames(2);
        let ids: Vec<_> = (0..4).map(|i| { h.tab.r.select_slot(i); h.tab.r.tex_id }).collect(); h.tab.r.select_slot(h.tab.pane); assert!(ids.iter().all(|x| x.is_some()), "{ids:?}"); let mut u = ids.clone(); u.sort(); u.dedup(); assert_eq!(u.len(), 4, "four separate pictures");
        h.tab.set_tool(Tool::Extrude); h.frames(2); let m0 = h.mesh(); let f = h.visible_face(&m0); let (c, n) = (m0.face_center(&m0.faces[f]), m0.face_normal(&m0.faces[f]).normalize()); let p = h.screen(c); let q = p + vec2(0.0, 1.0); let _ = (n, q); assert!(h.tab.vp_rect.contains(p), "in the front pane");
        h.tab.toggle_quad(); h.frames(2); assert!(!h.tab.quad);
    }
    #[test] fn isolate_hides_others_and_restores() { let mut h = H::new(); let hd = h.tab.handle.clone(); { let mut g = hd.write().unwrap_or_else(|e| e.into_inner()); g.add_mesh_object("Other", emesh::make_box(1.0, 1.0, 1.0)); h.tab.toggle_isolate(&mut g); assert!(g.objects[0].visible); assert!(!g.objects[1].visible); h.tab.toggle_isolate(&mut g); assert!(g.objects[1].visible); } }
    #[test] fn knife_drag_makes_one_cut() {
        let mut h = H::new(); h.tab.set_tool(Tool::Knife); h.frames(3); let m0 = h.mesh(); let f = &m0.faces[h.visible_face(&m0)]; let l = f.v.len(); let mp = |k: usize| (emesh::v3(m0.verts[f.v[k] as usize]) + emesh::v3(m0.verts[f.v[(k + 1) % l] as usize])) * 0.5; let (a, b) = (h.screen(mp(0)), h.screen(mp(2)));
        h.drag(a, b); assert_eq!(h.mesh().faces.len(), m0.faces.len() + 1, "the face split in two");
    }
    #[test] fn grab_follows_the_mouse_and_esc_cancels() {
        let mut h = H::new(); h.tab.sel.mode = Mode::Face; let m0 = h.mesh(); let f = h.visible_face(&m0); h.tab.sel.faces.insert(f); h.tab.sel.touch(); h.frames(2); let p = h.screen(m0.face_center(&m0.faces[f])); h.mv(p); h.ev.push(egui::Event::Key { key: egui::Key::G, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }); h.frames(2); assert!(h.tab.grab, "G starts a move");
        h.mv(p + egui::vec2(50.0, 0.0)); assert!(h.mesh().verts != m0.verts, "follows with no button held"); h.ev.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }); h.frames(2); assert!(!h.tab.grab); assert_eq!(h.mesh().verts, m0.verts, "Esc puts it back");
    }
    #[test] fn soft_move_pulls_neighbours_less() { let mut h = H::new(); h.tab.soft_on = true; h.tab.soft_radius = 3.0; h.tab.sel.mode = Mode::Vertex; let m0 = h.mesh(); h.tab.sel.verts.insert(0); h.tab.sel.touch(); h.frames(2); let p = h.screen(emesh::v3(m0.verts[0])); h.mv(p); h.ev.push(egui::Event::Key { key: egui::Key::G, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }); h.frames(2); h.mv(p + egui::vec2(0.0, -80.0)); let m1 = h.mesh(); let d: Vec<f32> = m1.verts.iter().zip(&m0.verts).map(|(a, b)| emesh::v3(*a).distance(emesh::v3(*b))).collect(); assert!(d[0] > 0.05); assert!(d.iter().skip(1).any(|x| *x > 0.001 && *x < d[0]), "{d:?}"); }
}

pub fn starter_checker() -> Vec<u8> {
    let mut px = vec![0u8; 64 * 64 * 4];
    for y in 0..64 { for x in 0..64 { let c: [u8; 3] = if (x / 8 + y / 8) % 2 == 1 { [122, 111, 93] } else { [156, 144, 122] }; let edge = x == 0 || y == 0 || x == 63 || y == 63; let c = if edge { [61, 54, 43] } else { c }; let i = (y * 64 + x) * 4; px[i..i + 3].copy_from_slice(&c); px[i + 3] = 255; } }
    px
}
