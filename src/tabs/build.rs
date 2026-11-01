//! BUILD workspace: 3D level / model editor (port of the web Kiln "Build" tab).
//!
//! Other tabs reach the scene through [`scene_handle`]: a process-wide `Arc<RwLock<BuildScene>>` that this tab edits in place
//! (see `build/model.rs` for the data model and its change counters). Animate keying requests are queued in [`take_key_requests`].
use super::*;
#[cfg(test)] use eframe::wgpu;
use egui::{pos2, vec2, Color32, Key, PointerButton, Rect};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex, OnceLock, RwLock}, time::Instant};

pub mod csg; pub mod meshtools; mod tools; pub mod multisel; pub mod emesh; pub mod model; pub mod bvh; pub mod camera; pub mod sel; pub mod helpers; pub mod render; pub mod picker; pub mod gizmo; pub mod foliage; pub mod ops; pub mod glb; pub mod import; pub mod bevel; pub mod atlas; pub mod modelpaint; mod panels; mod viewport; mod scenario; mod mpaint;
use camera::*; use helpers::*; use model::*; use sel::*;

static SCENE: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
static KEYS: Mutex<Vec<ObjId>> = Mutex::new(Vec::new());
/// The shared Build scene. Lock for reading from any tab; if you mutate, call `touch()` / `touch_xf()` on it.
pub fn scene_handle() -> Arc<RwLock<BuildScene>> { SCENE.get_or_init(|| Arc::new(RwLock::new(BuildScene::default()))).clone() }
/// Objects the user asked to key with `I` in Pose mode since the last call (for the Animate tab to consume).
pub fn take_key_requests() -> Vec<ObjId> { std::mem::take(&mut *KEYS.lock().unwrap()) }

enum DragKind {
    Objects(Vec<(ObjId, Mat4, Mat4)>),
    Verts { id: ObjId, vs: Vec<u32>, world: Vec<Vec3>, inv: Mat4, part: Option<HashMap<u32, u32>>, x0: Vec<f32> },
}
struct GDrag { d: gizmo::Drag, kind: DragKind, moved: bool }
struct BlockSt { phase: u8, ax: usize, n: Vec3, d: f32, p0: Vec3, p1: Vec3, h: f32, room: bool }
struct BoneSt { head: Vec3, parent: Option<ObjId>, tail: Vec3, normal: Vec3 }
#[derive(Clone, Copy, PartialEq)] pub(crate) enum SideTab { Scene, Edit, Look }
struct Snap { label: String, scene: BuildScene }

pub struct BuildTab {
    gpu: Gpu, r: render::Renderer, handle: Arc<RwLock<BuildScene>>, sel: Sel, list_anchor: Option<ObjId>, cam: Cam, picker: picker::Picker,
    tool: Tool, gizmo_mode: GizmoMode, local_space: bool, snap: bool, view: render::ViewOpts, active_mat: Option<MatId>, work_y: f32,
    undo: Vec<Snap>, undo_idx: usize, key: (u64, u64), initialized: bool,
    hover: render::Hover, last_hover_pos: Option<(f32, f32)>, gdrag: Option<GDrag>, gizmo_hover: Option<gizmo::Handle>, box_start: Option<egui::Pos2>, block: Option<BlockSt>, bone: Option<BoneSt>, painting: bool,
    side: SideTab, toast: Option<(String, Instant)>, hud: String, vp_rect: Rect, block_depth: f32, paint_color: [f32; 3], paint_radius: f32, paint_strength: f32,
    cut_n: u32, extrude_dist: f32, inset_t: f32, light_kind: &'static str, clip: Vec<Object>, order: (u64, Vec<(usize, usize)>), transient: HelperGeo, thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    shelf_drag: Option<String>, mp: mpaint::MPaint, bevel_w: f32, selftest: u8, ghost: Option<(String, Vec<(Vec3, Vec3)>, f32)>, last_edit_mode: Mode, new_prop: (String, String), rendered: bool, auto_view_set: bool, export_msg: String, knife: Vec<Vec3>, knife_hover: Option<Vec3>, mat_drag: Option<u32>, vp_shift: bool, modal: Option<tools::Modal>, hole: tools::HoleTool, hole_return: bool, loop_prev: Option<(((u32, u32), u64, u32), Vec<(Vec3, Vec3)>)>, subdiv_smooth: bool, col_pick: (u8, bool), merge_from: Option<u32>, merge_eps: f32, mirror_axis: usize, mirror_sym: bool,
}

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let handle = scene_handle();
    Box::new(BuildTab { gpu: gpu.clone(), r: render::Renderer::new(gpu, rs), handle, sel: Sel::default(), list_anchor: None, cam: Cam::default(), picker: picker::Picker::default(), tool: Tool::Select, gizmo_mode: GizmoMode::Translate, local_space: false, snap: true,
        view: render::ViewOpts::default(), active_mat: None, work_y: 0.0, undo: vec![], undo_idx: 0, key: (0, 0), initialized: false, hover: Default::default(), last_hover_pos: None, gdrag: None, gizmo_hover: None, box_start: None, block: None, bone: None, painting: false,
        side: SideTab::Scene, toast: None, hud: String::new(), vp_rect: Rect::NOTHING, block_depth: 0.0, paint_color: [1.0, 0.9, 0.7], paint_radius: 1.2, paint_strength: 1.0, cut_n: 1, extrude_dist: 0.5, inset_t: 0.25, light_kind: "omni", clip: vec![],
        order: (0, vec![]), transient: Default::default(), thumbs: HashMap::new(), shelf_drag: None, mp: Default::default(), bevel_w: 0.1, selftest: 0, ghost: None, last_edit_mode: Mode::Face, new_prop: Default::default(), rendered: false, auto_view_set: false, export_msg: String::new(), knife: vec![], knife_hover: None, mat_drag: None, vp_shift: false, modal: None, hole: Default::default(), hole_return: false, loop_prev: None, subdiv_smooth: false, col_pick: (1, false), merge_from: None, merge_eps: 0.02, mirror_axis: 0, mirror_sym: false })
}

impl BuildTab {
    // ------------------------------------------------------------ undo / commit
    fn push_snap(&mut self, scene: &BuildScene, label: &str) {
        self.undo.truncate(self.undo_idx + 1); self.undo.push(Snap { label: label.into(), scene: scene.clone() }); if self.undo.len() > 150 { self.undo.remove(0); }
        self.undo_idx = self.undo.len() - 1; self.key = (scene.sgen, scene.xgen);
    }
    fn commit(&mut self, scene: &mut BuildScene, label: &str) {
        if self.undo.get(self.undo_idx).is_some_and(|p| scene.fix_skins(&p.scene)) { self.toast("Skin updated: weights / joints adjusted to the edit"); }
        self.sel.validate(scene); self.push_snap(scene, label);
    }
    fn restore(&mut self, scene: &mut BuildScene, i: usize) { let godot = (scene.godot_dir.take(), scene.godot_sync, scene.export_env); *scene = self.undo[i].scene.clone(); (scene.godot_dir, scene.godot_sync, scene.export_env) = godot; scene.reindex(); scene.touch(); self.sel.validate(scene); self.key = (scene.sgen, scene.xgen); self.toast(format!("{}", self.undo[i].label)); }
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
        self.cam.frame(mn, mx);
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
            DragKind::Verts { id, world: vs.iter().map(|&i| w.transform_point3(Vec3::from(o.mesh.verts[i as usize]))).collect(), x0: vs.iter().map(|&i| o.mesh.verts[i as usize][0]).collect(), vs, inv: w.inverse(), part }
        };
        self.gdrag = Some(GDrag { d, kind, moved: false });
    }
    fn update_gizmo(&mut self, scene: &mut BuildScene, ray: (Vec3, Vec3), mouse: Vec2) {
        let snap = self.gsnap(scene); let Some(g) = &mut self.gdrag else { return };
        let Some(delta) = gizmo::update(&g.d, ray, mouse, if self.snap { snap.max(0.0001) } else { 0.0 }) else { return };
        let (o, b) = (g.d.origin, g.d.basis);
        let m = match delta {
            gizmo::Delta::Translate(t) => Mat4::from_translation(t),
            gizmo::Delta::Rotate { axis, angle } => Mat4::from_translation(o) * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), angle)) * Mat4::from_translation(-o),
            gizmo::Delta::Scale(s) => { let bm = Mat4::from_cols(b[0].extend(0.0), b[1].extend(0.0), b[2].extend(0.0), glam::Vec4::W); Mat4::from_translation(o) * bm * Mat4::from_scale(s) * bm.inverse() * Mat4::from_translation(-o) }
        };
        g.moved = true;
        match &g.kind {
            DragKind::Objects(ts) => { for (id, w0, pinv) in ts { if let Some(ob) = scene.obj_mut(*id) { let local = *pinv * m * *w0; ob.set_local(local); } } scene.touch_xf(); }
            DragKind::Verts { id, vs, world, inv, part, x0 } => {
                if let Some(ob) = scene.obj_mut(*id) { let mesh = ob.mesh_mut();
                    for (k, &vi) in vs.iter().enumerate() { mesh.verts[vi as usize] = inv.transform_point3(m.transform_point3(world[k])).to_array(); }
                    if let Some(part) = part { let inset: HashSet<u32> = vs.iter().copied().collect();
                        for (k, &vi) in vs.iter().enumerate() { let p = mesh.verts[vi as usize]; match part.get(&vi) { None => { if x0[k].abs() < 1e-4 { mesh.verts[vi as usize][0] = 0.0; } } Some(&j) => { if inset.contains(&j) && x0[k] < 0.0 { continue; } mesh.verts[j as usize] = [-p[0], p[1], p[2]]; } } } } }
                scene.touch();
            }
        }
    }
}
