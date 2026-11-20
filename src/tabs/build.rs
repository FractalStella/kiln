//! The 3D editor, shown as two workspaces: **Model** (a general 3D modeller: meshes, edit modes, UVs, bones, painting) and
//! **Level** (a brush-based level editor in the style of TrenchBroom: blocks and rooms, face textures, colliders, fog, lights).
//! Same code, different tools (`Kind`), and each has its own scene: Model's is [`scene_handle`] (Animate animates it), Level's is
//! [`level_handle`] (World lights it). See `build/model.rs` for the data model. Animate keying requests are in [`take_key_requests`].
use super::*;
use egui::{pos2, vec2, Color32, Key, PointerButton, Rect};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex, OnceLock, RwLock}, time::Instant};

pub mod csg; pub mod meshtools; mod tools; mod uv_editor; pub mod multisel; pub mod emesh; pub mod model; pub mod bvh; pub mod camera; pub mod sel; pub mod helpers; pub mod render; pub mod picker; pub mod gizmo; pub mod foliage; pub mod ops; pub mod glb; pub mod import; pub mod bevel; pub mod atlas; pub mod modelpaint; pub mod modifiers; mod modpanel; mod level; mod levelgen; mod texlevel; mod play; mod checker; mod cliptool; mod shapes; mod terrain; pub mod entities; pub mod sprite; mod panels; mod viewport; mod scenario; mod mpaint;
use camera::*; use helpers::*; use model::*; use sel::*;

static SCENE: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
static LEVEL: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
/// The level scene (Level and World edit it).
pub fn level_handle() -> Arc<RwLock<BuildScene>> { LEVEL.get_or_init(|| Arc::new(RwLock::new(BuildScene::default()))).clone() }
/// Which of the two workspaces this is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Model, Level }
impl Kind {
    /// The tools each one offers: Level draws with brushes and dresses them for the game; Model shapes, rigs and paints meshes.
    pub fn allows(self, t: Tool) -> bool { match self {
        Kind::Level => !matches!(t, Tool::Bone | Tool::Pose | Tool::VPaint | Tool::ModelPaint),
        Kind::Model => !matches!(t, Tool::Room | Tool::Collider | Tool::Fog | Tool::Opening | Tool::Path | Tool::Clip | Tool::Measure | Tool::Poly | Tool::Sculpt | Tool::Scatter) } }
}
static KEYS: Mutex<Vec<ObjId>> = Mutex::new(Vec::new());
/// The shared Build scene. Lock for reading from any tab; if you mutate, call `touch()` / `touch_xf()` on it.
pub fn scene_handle() -> Arc<RwLock<BuildScene>> { SCENE.get_or_init(|| Arc::new(RwLock::new(BuildScene::default()))).clone() }
/// Objects the user asked to key with `I` in Pose mode since the last call (for the Animate tab to consume).
pub fn take_key_requests() -> Vec<ObjId> { std::mem::take(&mut *KEYS.lock().unwrap_or_else(|e| e.into_inner())) }

enum DragKind {
    Objects(Vec<(ObjId, Mat4, Mat4)>),
    Verts { id: ObjId, vs: Vec<u32>, world: Vec<Vec3>, inv: Mat4, part: Option<HashMap<u32, u32>>, x0: Vec<f32>, /// Soft move: nearby vertices, where they started and how much of the move they take.
        soft: Vec<(u32, Vec3, f32)>, soft_part: HashMap<u32, u32> },
}
struct GDrag { d: gizmo::Drag, kind: DragKind, moved: bool, /// Moved in the camera plane by dragging the selection itself: snaps to the world grid.
    free: bool }
struct BlockSt { phase: u8, ax: usize, n: Vec3, d: f32, p0: Vec3, p1: Vec3, h: f32, room: bool }
struct BoneSt { head: Vec3, parent: Option<ObjId>, tail: Vec3, normal: Vec3 }
#[derive(Clone, Copy, PartialEq)] pub(crate) enum SideTab { Scene, Edit, Mods, Look }
struct Snap { label: String, scene: BuildScene }

pub struct BuildTab {
    pub(crate) kind: Kind,
    /// Blender-style modal transform (Model): what G / R / S started, a typed value, an axis or plane lock (axis, plane), Enter pressed,
    /// where the pointer was when it started; B arms a box select; N and T hide the side panel and tool column; Shift+A menu position
    modal_kind: GizmoMode, modal_num: String, modal_axis: Option<(usize, bool)>, modal_lock: Option<(usize, bool)>, modal_confirm: bool, modal_m0: Vec2, box_next: bool, hide_side: bool, hide_tools: bool, add_menu: Option<egui::Pos2>, no_menu: bool,
    gpu: Gpu, r: render::Renderer, handle: Arc<RwLock<BuildScene>>, sel: Sel, list_anchor: Option<ObjId>, cam: Cam, picker: picker::Picker,
    tool: Tool, gizmo_mode: GizmoMode, local_space: bool, snap: bool, view: render::ViewOpts, active_mat: Option<MatId>, work_y: f32,
    undo: Vec<Snap>, undo_idx: usize, key: (u64, u64), initialized: bool,
    hover: render::Hover, last_hover_pos: Option<(f32, f32)>, gdrag: Option<GDrag>, gizmo_hover: Option<gizmo::Handle>, box_start: Option<egui::Pos2>, block: Option<BlockSt>, bone: Option<BoneSt>, painting: bool,
    side: SideTab, toast: Option<(String, Instant)>, hud: String, vp_rect: Rect, block_depth: f32, paint_color: [f32; 3], paint_radius: f32, paint_strength: f32,
    cut_n: u32, extrude_dist: f32, inset_t: f32, light_kind: &'static str, clip: Vec<Object>, order: (u64, Vec<(usize, usize)>), transient: HelperGeo, thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    lgen: levelgen::GenOpts, path: level::PathTool, path_go: bool, vp_alt: bool, opening: level::Opening, bdrag: Option<level::BrushDrag>, shelf_drag: Option<String>, mp: mpaint::MPaint, bevel_w: f32, selftest: u8, ghost: Option<(String, Vec<(Vec3, Vec3)>, f32)>, last_edit_mode: Mode, new_prop: (String, String), rendered: bool, auto_view_set: bool, export_msg: String, knife: Vec<Vec3>, knife_hover: Option<Vec3>, quad: bool, pane: usize, panes: [Cam; 4], iso: Option<Vec<(ObjId, bool)>>, rename: Option<String>, history: bool, list_q: String, ctrl_held: bool, pending: Option<String>, uv: uv_editor::UvState, ref_opacity: f32, grab_axis: Option<usize>, last_op: Option<tools::Modal>, soft_on: bool, soft_radius: f32, vp_ppp: f32, tweak: Option<egui::Pos2>, grab: bool, grab_req: bool, knife_press: Option<egui::Pos2>, mat_drag: Option<u32>, vp_shift: bool, modal: Option<tools::Modal>, hole: tools::HoleTool, hole_return: bool, loop_prev: Option<(((u32, u32), u64, u32), Vec<(Vec3, Vec3)>)>, subdiv_smooth: bool, col_pick: (u8, bool), merge_from: Option<u32>, merge_eps: f32, mirror_axis: usize, mirror_sym: bool, /// Shelf under the view: 0 shapes, 1 textures.
    shelf: u8,
    /// Edges of the mesh being edited (for CPU edge picking), keyed by object and mesh revision.
    edge_cache: Option<(ObjId, u64, Arc<Vec<emesh::Edge>>)>,
    /// Snap moves to the vertex under the pointer instead of the grid; menu opened by a key at the pointer (0 merge, 1 extrude).
    snap_vert: bool, popup: Option<(u8, egui::Pos2)>,
    /// Level-only state: texturing, play mode, problem list, clip / measure / shape / terrain tools.
    lv: texlevel::LevelExt,
}

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { new_model(gpu, rs) }
pub fn new_model(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(new_with(gpu, rs, scene_handle())) }
pub fn new_level(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { let mut t = new_with(gpu, rs, level_handle()); t.kind = Kind::Level; t.shelf = 1; t.toggle_quad(); Box::new(t) }
fn new_with(gpu: &Gpu, rs: &egui_wgpu::RenderState, handle: Arc<RwLock<BuildScene>>) -> BuildTab {
    BuildTab { kind: Kind::Model, modal_kind: GizmoMode::Translate, modal_num: String::new(), modal_axis: None, modal_lock: None, modal_confirm: false, modal_m0: Vec2::ZERO, box_next: false, hide_side: false, hide_tools: false, add_menu: None, no_menu: false, gpu: gpu.clone(), r: render::Renderer::new(gpu, rs), handle, sel: Sel::default(), list_anchor: None, cam: Cam::default(), picker: picker::Picker::default(), tool: Tool::Select, gizmo_mode: GizmoMode::Translate, local_space: false, snap: true,
        view: render::ViewOpts::default(), active_mat: None, work_y: 0.0, undo: vec![], undo_idx: 0, key: (0, 0), initialized: false, hover: Default::default(), last_hover_pos: None, gdrag: None, gizmo_hover: None, box_start: None, block: None, bone: None, painting: false,
        side: SideTab::Edit, toast: None, hud: String::new(), vp_rect: Rect::NOTHING, block_depth: 0.0, paint_color: [1.0, 0.9, 0.7], paint_radius: 1.2, paint_strength: 1.0, cut_n: 1, extrude_dist: 0.5, inset_t: 0.25, light_kind: "omni", clip: vec![],
        order: (0, vec![]), transient: Default::default(), thumbs: HashMap::new(), lgen: Default::default(), path: Default::default(), path_go: false, vp_alt: false, opening: Default::default(), bdrag: None, shelf_drag: None, mp: Default::default(), bevel_w: 0.1, selftest: 0, ghost: None, last_edit_mode: Mode::Face, new_prop: Default::default(), rendered: false, auto_view_set: false, export_msg: String::new(), knife: vec![], knife_hover: None, quad: false, pane: 0, panes: [Cam::default(), Cam::default(), Cam::default(), Cam::default()], iso: None, rename: None, history: false, list_q: String::new(), ctrl_held: false, pending: None, uv: Default::default(), ref_opacity: 0.5, grab_axis: None, last_op: None, soft_on: false, soft_radius: 1.0, vp_ppp: 1.0, tweak: None, grab: false, grab_req: false, knife_press: None, mat_drag: None, vp_shift: false, modal: None, hole: Default::default(), hole_return: false, loop_prev: None, subdiv_smooth: false, col_pick: (1, false), merge_from: None, merge_eps: 0.02, mirror_axis: 0, mirror_sym: false, shelf: 0, edge_cache: None, snap_vert: false, popup: None, lv: Default::default() }
}

impl BuildTab {
    // ------------------------------------------------------------ undo / commit
    fn push_snap(&mut self, scene: &BuildScene, label: &str) {
        self.undo.truncate(self.undo_idx + 1); self.undo.push(Snap { label: label.into(), scene: scene.clone() }); if self.undo.len() > 150 { self.undo.remove(0); }
        self.undo_idx = self.undo.len() - 1; self.key = (scene.sgen, scene.xgen);
    }
    fn commit(&mut self, scene: &mut BuildScene, label: &str) {
        if self.kind == Kind::Level { self.texture_lock(scene); }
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
            let mut px = vec![0u8; 64 * 64 * 4];
            for y in 0..64 { for x in 0..64 { let c: [u8; 3] = if (x / 8 + y / 8) % 2 == 1 { [122, 111, 93] } else { [156, 144, 122] }; let edge = x == 0 || y == 0 || x == 63 || y == 63; let c = if edge { [61, 54, 43] } else { c }; let i = (y * 64 + x) * 4; px[i..i + 3].copy_from_slice(&c); px[i + 3] = 255; } }
            let t = cx.shared.add_texture("checker", 64, 64, px); let m = scene.new_material("checker", Some(t)); self.active_mat = Some(m);
        }
        if self.active_mat.is_none_or(|m| scene.mat(m).is_none()) { self.active_mat = scene.materials.first().map(|m| m.id); }
        if !self.initialized { self.initialized = true;
            if scene.objects.is_empty() { let mut m = emesh::make_box(8.0, 0.5, 8.0); for f in m.faces.iter_mut() { f.m = self.active_mat; } let id = scene.add_mesh_object("Floor", m); scene.obj_mut(id).unwrap().pos = [0.0, -0.25, 0.0]; scene.obj_mut(id).unwrap().collision = Collision::Trimesh; self.sel.set_objs(vec![id], scene); }
            self.push_snap(scene, "open"); }
    }

    // ------------------------------------------------------------ geometry helpers
    fn ndc(&self, rect: Rect, p: egui::Pos2) -> Vec2 { Vec2::new((p.x - rect.min.x) / rect.width() * 2.0 - 1.0, 1.0 - (p.y - rect.min.y) / rect.height() * 2.0) }
    fn ray(&self, rect: Rect, p: egui::Pos2) -> (Vec3, Vec3) { self.cam.ray(self.ndc(rect, p), rect.width() / rect.height()) }
    fn gsnap(&self, scene: &BuildScene) -> f32 { if self.snap { scene.grid } else { 0.0 } }
    fn pick_obj(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<picker::PickHit> {
        let (w, v) = (scene.world_matrices(), scene.effective_visible()); let pose = self.tool == Tool::Pose;
        self.picker.pick(scene, &w, &v, ray.0, ray.1, &move |o| !pose || o.kind == ObjKind::Bone)
    }
    fn point_under(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<Vec3> {
        if let Some(h) = self.pick_obj(scene, ray) { return Some(h.point); }
        let (o, d) = ray; if d.y.abs() < 1e-6 { return None; } let t = (self.work_y - o.y) / d.y; if t > 0.0 { Some(o + d * t) } else { None }
    }
    /// Gizmo origin and basis for the current selection.
    fn gizmo_frame(&self, scene: &BuildScene) -> Option<(Vec3, [Vec3; 3])> {
        if !matches!(self.tool, Tool::Select | Tool::Pose) || self.block.is_some() { return None; }
        let id = self.sel.active()?; let o = scene.obj(id)?; let w = scene.world_of(id);
        let basis = if self.local_space { let q = w.to_scale_rotation_translation().1; [q * Vec3::X, q * Vec3::Y, q * Vec3::Z] } else { [Vec3::X, Vec3::Y, Vec3::Z] };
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

    // ------------------------------------------------------------ gizmo
    fn begin_gizmo(&mut self, scene: &BuildScene, h: gizmo::Handle, view: &gizmo::GView, ray: (Vec3, Vec3), mouse: Vec2) {
        let d = gizmo::begin(self.gizmo_mode, h, view, ray, mouse);
        let kind = if self.sel.mode == Mode::Object {
            let selset: HashSet<ObjId> = self.sel.objs.iter().copied().collect();
            let has_anc = |o: &Object| { let mut p = o.parent.and_then(|p| scene.obj(p)); let mut n = 0; while let Some(q) = p { if selset.contains(&q.id) { return true; } n += 1; if n > 64 { break; } p = q.parent.and_then(|p| scene.obj(p)); } false };
            DragKind::Objects(self.sel.objs.iter().filter(|id| scene.obj(**id).is_some_and(|o| !has_anc(o))).map(|&id| { let o = scene.obj(id).unwrap(); let pinv = o.parent.map(|p| scene.world_of(p).inverse()).unwrap_or(Mat4::IDENTITY); (id, scene.world_of(id), pinv) }).collect())
        } else {
            let id = self.sel.active().unwrap(); let o = scene.obj(id).unwrap(); let w = scene.world_of(id); let vs: Vec<u32> = self.sel.sel_verts(&o.mesh).into_iter().collect();
            let part = if o.sym_x { Some(emesh::mirror_partners(&o.mesh, &vs, 0)) } else { None };
            // soft move: distance to the nearest selected vertex decides how much of the move a vertex takes
            let soft: Vec<(u32, Vec3, f32)> = if self.soft_on { let sel: Vec<Vec3> = vs.iter().map(|&i| Vec3::from(o.mesh.verts[i as usize])).collect(); let inset: HashSet<u32> = vs.iter().copied().collect(); let r = self.soft_radius.max(0.001);
                o.mesh.verts.iter().enumerate().filter(|(i, _)| !inset.contains(&(*i as u32))).filter_map(|(i, p)| { let p = Vec3::from(*p); let d = sel.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min); (d < r).then(|| { let t = 1.0 - d / r; (i as u32, w.transform_point3(p), t * t * (3.0 - 2.0 * t)) }) }).collect() } else { vec![] };
            let soft_part = if o.sym_x && !soft.is_empty() { let ids: Vec<u32> = soft.iter().map(|x| x.0).collect(); emesh::mirror_partners(&o.mesh, &ids, 0) } else { HashMap::new() };
            DragKind::Verts { id, world: vs.iter().map(|&i| w.transform_point3(Vec3::from(o.mesh.verts[i as usize]))).collect(), x0: vs.iter().map(|&i| o.mesh.verts[i as usize][0]).collect(), vs, inv: w.inverse(), part, soft, soft_part }
        };
        self.gdrag = Some(GDrag { d, kind, moved: false, free: false });
    }
    fn update_gizmo(&mut self, scene: &mut BuildScene, ray: (Vec3, Vec3), mouse: Vec2) {
        let snap = self.gsnap(scene); let Some(g) = &mut self.gdrag else { return };
        let Some(delta) = gizmo::update(&g.d, ray, mouse, if (self.snap != self.ctrl_held) && !g.free { snap.max(0.0001) } else { 0.0 }) else { return };
        let delta = match (delta, g.free && (self.snap != self.ctrl_held)) { (gizmo::Delta::Translate(t), true) => { let s = snap.max(0.0001); gizmo::Delta::Translate(Vec3::new((t.x / s).round() * s, (t.y / s).round() * s, (t.z / s).round() * s)) } (d, _) => d };
        self.apply_delta(scene, delta);
    }
    /// Apply a move, turn or scale to what the current drag holds, measured from where the drag started (from the mouse, or a value
    /// typed during G / R / S).
    pub(super) fn apply_delta(&mut self, scene: &mut BuildScene, delta: gizmo::Delta) {
        let Some(g) = &mut self.gdrag else { return };
        let (o, b) = (g.d.origin, g.d.basis);
        let m = match delta {
            gizmo::Delta::Translate(t) => Mat4::from_translation(t),
            gizmo::Delta::Rotate { axis, angle } => Mat4::from_translation(o) * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), angle)) * Mat4::from_translation(-o),
            gizmo::Delta::Scale(s) => { let bm = Mat4::from_cols(b[0].extend(0.0), b[1].extend(0.0), b[2].extend(0.0), glam::Vec4::W); Mat4::from_translation(o) * bm * Mat4::from_scale(s) * bm.inverse() * Mat4::from_translation(-o) }
        };
        g.moved = true;
        match &g.kind {
            DragKind::Objects(ts) => { for (id, w0, pinv) in ts { if let Some(ob) = scene.obj_mut(*id) { let local = *pinv * m * *w0; ob.set_local(local); } } scene.touch_xf(); }
            DragKind::Verts { id, vs, world, inv, part, x0, soft, soft_part } => {
                if let Some(ob) = scene.obj_mut(*id) { let clip = modifiers::clip_axes(ob); let mesh = ob.mesh_mut();
                    for (k, &vi) in vs.iter().enumerate() { mesh.verts[vi as usize] = inv.transform_point3(m.transform_point3(world[k])).to_array(); }
                    for (vi, w0, t) in soft { let q = inv.transform_point3(w0.lerp(m.transform_point3(*w0), *t)).to_array(); mesh.verts[*vi as usize] = q; if let Some(&j) = soft_part.get(vi) { mesh.verts[j as usize] = [-q[0], q[1], q[2]]; } }
                    if let Some(part) = part { let inset: HashSet<u32> = vs.iter().copied().collect();
                        for (k, &vi) in vs.iter().enumerate() { let p = mesh.verts[vi as usize]; match part.get(&vi) { None => { if x0[k].abs() < 1e-4 { mesh.verts[vi as usize][0] = 0.0; } } Some(&j) => { if inset.contains(&j) && x0[k] < 0.0 { continue; } mesh.verts[j as usize] = [-p[0], p[1], p[2]]; } } } }
                    // Mirror modifier clipping: middle vertices stay on the plane, nothing crosses it
                    if clip.iter().any(|c| *c) { for (k, &vi) in vs.iter().enumerate() { let o0 = inv.transform_point3(world[k]); let p = &mut mesh.verts[vi as usize]; for ax in 0..3 { if clip[ax] && (o0[ax].abs() < 1e-4 || o0[ax] * p[ax] < 0.0) { p[ax] = 0.0; } } } } }
                // positions only: GPU buffers, overlays and BVHs follow the mesh revision; the release commits a structural touch
                scene.touch_xf();
            }
        }
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;
    use eframe::{egui_wgpu, wgpu};
    struct H { ctx: egui::Context, tab: BuildTab, gpu: Gpu, rs: egui_wgpu::RenderState, shared: Shared, t: f64, ev: Vec<egui::Event> }
    impl H {
        fn new() -> H {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()); let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
            let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
            let f = wgpu::TextureFormat::Bgra8Unorm; let gpu = Gpu { device: device.clone(), queue: queue.clone() };
            let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: f, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, f, Default::default()))) };
            let handle = Arc::new(RwLock::new(BuildScene::default())); let mut tab = match new_with(&gpu, &rs, handle) { t => t }; { let h = tab.handle.clone(); let mut g = h.write().unwrap_or_else(|e| e.into_inner()); let mut m = emesh::make_box(2.0, 2.0, 2.0); for f in m.faces.iter_mut() { f.m = None; } let id = g.add_mesh_object("Box", m); tab.sel.set_objs(vec![id], &g); tab.cam = Cam::default(); tab.snap = false; }
            let mut h = H { ctx: egui::Context::default(), tab, gpu, rs, shared: Shared::default(), t: 0.0, ev: vec![] }; h.frames(4); h
        }
        fn frame(&mut self) { self.t += 0.033; let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), time: Some(self.t), events: std::mem::take(&mut self.ev), ..Default::default() }; let (tab, gpu, rs, shared) = (&mut self.tab, &self.gpu, &self.rs, &mut self.shared); let _ = self.ctx.run_ui(input, |ui| { let mut cx = TabCtx { gpu, rs, shared, dt: 0.033 }; tab.ui(ui, &mut cx); }); }
        fn frames(&mut self, n: usize) { for _ in 0..n { self.frame(); } }
        fn mv(&mut self, p: egui::Pos2) { self.ev.push(egui::Event::PointerMoved(p)); self.frames(2); }
        fn btn(&mut self, p: egui::Pos2, down: bool) { self.ev.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() }); self.frames(2); }
        fn drag(&mut self, a: egui::Pos2, b: egui::Pos2) { self.mv(a); self.mv(a); self.btn(a, true); for i in 1..=6 { let t = i as f32 / 6.0; self.mv(a + (b - a) * t); } self.btn(b, false); self.frames(2); }
        fn mesh(&self) -> emesh::EMesh { let g = self.tab.handle.read().unwrap_or_else(|e| e.into_inner()); (*g.objects[0].mesh).clone() }
        fn screen(&self, local: Vec3) -> egui::Pos2 { let g = self.tab.handle.read().unwrap_or_else(|e| e.into_inner()); let w = g.world_of(g.objects[0].id).transform_point3(local); let r = self.tab.vp_rect; let s = self.tab.cam.project(w, Vec2::new(r.width(), r.height())).0; egui::pos2(r.min.x + s.x, r.min.y + s.y) }
        fn visible_face(&self, m: &emesh::EMesh) -> usize { let eye = self.tab.cam.eye(); (0..m.faces.len()).max_by(|a, b| { let k = |i: usize| { let f = &m.faces[i]; (eye - m.face_center(f)).normalize().dot(m.face_normal(f).normalize()) }; k(*a).total_cmp(&k(*b)) }).unwrap() }
        fn visible_edge(&self, m: &emesh::EMesh) -> emesh::Edge { let f = &m.faces[self.visible_face(m)]; emesh::edge_key(f.v[0], f.v[1]) }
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
        let m0 = h.mesh(); let side = (c.width().min(c.height()) - 12.0).max(16.0); let area = Rect::from_center_size(c.center(), vec2(side, side)); let f0 = &m0.faces[0]; let mid = f0.uv.iter().fold([0.0, 0.0], |a, u| [a[0] + u[0] / f0.uv.len() as f32, a[1] + u[1] / f0.uv.len() as f32]); let p = area.min + vec2(mid[0] * side, mid[1] * side); h.drag(p, p + vec2(20.0, 10.0));
        let m1 = h.mesh(); assert_eq!(m1.verts, m0.verts, "the model does not move"); let d = m1.faces[0].uv[0][0] - m0.faces[0].uv[0][0]; assert!((d - 20.0 / side).abs() < 0.01, "moved with the mouse: {d}"); assert_eq!(m1.faces[1].uv, m0.faces[1].uv, "other faces stay"); h.tab.do_undo_for_test(); h.frames(2); assert_eq!(h.mesh().faces[0].uv, m0.faces[0].uv);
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
