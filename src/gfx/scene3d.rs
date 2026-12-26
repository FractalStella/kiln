use crate::gpu::Gpu;
use crate::modules::*;
use eframe::{egui, egui_wgpu};
use egui::{Color32, Key, PointerButton, Rect, pos2, vec2};
use glam::{Mat4, Quat, Vec2, Vec3};
#[allow(unused_imports)]
use std::{any::Any, path::Path};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, OnceLock, RwLock},
    time::Instant,
};

pub mod animate;
pub mod collections;
pub mod composite;
pub mod csg;
mod curveedit;
pub mod curves;
mod docks;
pub mod formats;
mod formatui;
pub mod geonodes;
pub mod graph;
pub(crate) mod key_lists;
pub mod matmore;
pub mod matnodes;
mod menus;
pub mod meshcut;
pub mod meshplus;
pub mod meshtools;
pub mod modmore;
pub mod mtoon;
pub mod nodeui;
mod normalbake;
mod paintmore;
pub mod pathtrace;
mod rendering;
pub mod simulate;
pub mod texfx;
pub mod text3d;
mod textedit;
pub mod uv_tools;
pub(crate) mod vgroups;
pub mod viewtools;
pub mod voxel;
pub mod vpaint;
pub mod xform;
pub use rendering::posed as posed_at;
mod animating;
pub mod atlas;
pub mod bevel;
mod brush;
pub mod bvh;
pub use crate::gfx::gfx3d::camera;
mod checker;
mod cliptool;
pub mod constraints;
pub mod emesh;
pub mod entities;
mod exportui;
pub mod foliage;
mod geonodewin;
mod history_panel;
mod nodes_panel;
pub use crate::gfx::gfx3d::gizmo;
pub mod glb;
pub mod helpers;
pub mod import;
pub mod journey;
mod level;
mod level_bar;
pub(crate) mod levelgen;
pub mod model;
mod model_bar;
mod model_keys;
mod model_ops;
pub mod modelpaint;
pub mod modifiers;
mod modpanel;
mod mpaint;
mod multires;
pub mod multisel;
pub mod ops;
mod panels;
mod physics;
pub mod picker;
mod play;
pub mod render;
pub mod render_image;
pub mod rig;
mod scenario;
pub mod sculptmesh;
pub(crate) mod search_commands;
pub mod sel;
pub(crate) mod shapes;
pub mod sprite;
mod terrain;
mod texlevel;
mod tools;
pub mod unwrap;
mod uv_editor;
mod uv_panel;
mod viewport;
pub mod weights;
use camera::*;
use helpers::*;
use model::*;
use sel::*;

static SCENE: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
static LEVEL: OnceLock<Arc<RwLock<BuildScene>>> = OnceLock::new();
pub fn level_handle() -> Arc<RwLock<BuildScene>> {
    LEVEL.get_or_init(|| Arc::new(RwLock::new(BuildScene::new_for(Kind::Level)))).clone()
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Model,
    Level,
}
/// The size of the view in screen pixels, and the pointer's place in it, as the picker takes them.
fn view_pixels(rect: Rect, ppp: f32, p: egui::Pos2) -> ((u32, u32), Vec2) {
    (((rect.width() * ppp) as u32, (rect.height() * ppp) as u32), Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp))
}

impl Kind {
    pub fn allows(self, t: Tool) -> bool {
        match self {
            Kind::Level => {
                !matches!(t, Tool::Bone | Tool::Pose | Tool::VPaint | Tool::ModelPaint | Tool::Brush | Tool::Weights | Tool::Curve)
            }
            Kind::Model => !matches!(
                t,
                Tool::Room
                    | Tool::Collider
                    | Tool::Fog
                    | Tool::Opening
                    | Tool::Path
                    | Tool::Clip
                    | Tool::Poly
                    | Tool::Sculpt
                    | Tool::Scatter
            ),
        }
    }
}
static KEYS: Mutex<Vec<ObjId>> = Mutex::new(Vec::new());
pub fn scene_handle() -> Arc<RwLock<BuildScene>> {
    SCENE.get_or_init(|| Arc::new(RwLock::new(BuildScene::new_for(Kind::Model)))).clone()
}
pub fn forget_scenes() {
    for (handle, kind) in [(scene_handle(), Kind::Model), (level_handle(), Kind::Level)] {
        *handle.write().unwrap_or_else(|e| e.into_inner()) = BuildScene::new_for(kind);
    }
    take_key_requests();
}
pub fn take_key_requests() -> Vec<ObjId> {
    std::mem::take(&mut *KEYS.lock().unwrap_or_else(|e| e.into_inner()))
}

enum DragKind {
    Objects(Vec<(ObjId, Mat4, Mat4)>),
    Verts {
        id: ObjId,
        vs: Vec<u32>,
        world: Vec<Vec3>,
        inv: Mat4,
        part: Option<HashMap<u32, u32>>,
        x0: Vec<f32>,
        own: Vec<Vec3>,
        soft: Vec<(u32, Vec3, f32)>,
        soft_part: HashMap<u32, u32>,
    },
}
struct GDrag {
    d: gizmo::Drag,
    kind: DragKind,
    moved: bool,
    free: bool,
    soft_obj: Vec<(ObjId, Mat4, Mat4, f32)>,
}
struct BlockSt {
    phase: u8,
    ax: usize,
    n: Vec3,
    d: f32,
    p0: Vec3,
    p1: Vec3,
    h: f32,
    room: bool,
}
struct BoneSt {
    head: Vec3,
    parent: Option<ObjId>,
    tail: Vec3,
    normal: Vec3,
}
/// How many states undo keeps, the one now included.
const STEPS_KEPT: usize = 150;

struct Snap {
    label: String,
    /// The Unix second it was done.
    at: i64,
    scene: BuildScene,
}

pub struct BuildTab {
    pub(crate) kind: Kind,
    anim: Option<Box<crate::gfx::scene3d::animate::Animator>>,
    animating: bool,
    anim_back: u8,
    modal_kind: GizmoMode,
    modal_num: String,
    modal_axis: Option<(usize, bool)>,
    modal_lock: Option<(usize, bool)>,
    modal_confirm: bool,
    modal_next: Option<GizmoMode>,
    modal_m0: Vec2,
    box_next: bool,
    hide_side: bool,
    hide_tools: bool,
    add_menu: Option<egui::Pos2>,
    no_menu: bool,
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    ball: Option<Box<matmore::BallView>>,
    matnodes: matnodes::MatNodeState,
    nbake: normalbake::State,
    formats: formatui::FormatState,
    rendering: rendering::RenderState,
    phys: physics::PhysState,
    hair_dirty: bool,
    rg: rig::RigState,
    solved_key: (u64, u64),
    geo_view: geonodewin::GeoView,
    r: render::Renderer,
    handle: Arc<RwLock<BuildScene>>,
    sel: Sel,
    list_anchor: Option<ObjId>,
    cam: Cam,
    picker: picker::Picker,
    tool: Tool,
    gizmo_mode: GizmoMode,
    /// Select was picked over Move, Rotate and Scale: no gizmo, so only one of the four is lit.
    select_only: bool,
    local_space: bool,
    snap: bool,
    view: render::ViewOpts,
    active_mat: Option<MatId>,
    /// The last material made with New slot, and for which object.
    new_slot: Option<(ObjId, MatId)>,
    work_y: f32,
    undo: Vec<Snap>,
    undo_idx: usize,
    key: (u64, u64),
    initialized: bool,
    hover: render::Hover,
    last_hover_pos: Option<(f32, f32)>,
    gdrag: Option<GDrag>,
    gizmo_hover: Option<gizmo::Handle>,
    box_start: Option<egui::Pos2>,
    block: Option<BlockSt>,
    bone: Option<BoneSt>,
    painting: bool,
    brush: sculptmesh::BrushSet,
    sculpt: brush::SculptState,
    mover: Option<collections::Mover>,
    pm: paintmore::PaintMore,
    curve_ui: curveedit::CurveState,
    fonts: Option<Vec<(String, String)>>,
    mk: model_keys::State,
    /// A panel to show in front at the next frame.
    want_panel: Option<&'static str>,
    /// A panel whose key or button was pressed: away if it is on screen, else in front.
    flip_panel: Option<&'static str>,
    /// A workspace without UV was picked: its panel goes away if it is the tab in front.
    leave_uv: bool,
    /// The height asked for the row below the view because of the panel in front there (docks.rs).
    row_for: Option<f32>,
    converting: Option<(std::sync::mpsc::Receiver<anyhow::Result<std::path::PathBuf>>, std::path::PathBuf)>,
    hud: String,
    vp_rect: Rect,
    /// All of the view, with its four panes when there are four.
    view_area: Rect,
    block_depth: f32,
    paint_color: [f32; 3],
    paint_radius: f32,
    paint_strength: f32,
    cut_n: u32,
    extrude_dist: f32,
    light_kind: &'static str,
    clip: Vec<Object>,
    order: (u64, Vec<(usize, usize)>),
    transient: HelperGeo,
    thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    lgen: levelgen::GenOpts,
    path: level::PathTool,
    path_go: bool,
    vp_alt: bool,
    opening: level::Opening,
    bdrag: Option<level::BrushDrag>,
    shelf_drag: Option<String>,
    wp: weights::WeightState,
    journey: journey::JourneyState,
    still: render_image::StillState,
    /// The panel edit still going on, in the words of its undo step. `settle_edit` makes the step.
    edit: Option<&'static str>,
    /// The format picked in the Export card.
    export_format: &'static str,
    bundling: Option<crate::auto_export::Pending<(std::path::PathBuf, anyhow::Result<usize>)>>,
    mp: mpaint::MPaint,
    bevel_w: f32,
    selftest: u8,
    selftest_shown: usize,
    ghost: Option<(String, Vec<(Vec3, Vec3)>, f32)>,
    last_edit_mode: Mode,
    new_prop: (String, String),
    rendered: bool,
    export_msg: String,
    knife: Vec<Vec3>,
    knife_hover: Option<Vec3>,
    quad: bool,
    quad_frame: bool,
    pane: usize,
    panes: [Cam; 4],
    /// Isolate is on: the meshes this view puts aside. A mesh made meanwhile is not among them, so it shows.
    iso: Option<HashSet<ObjId>>,
    rename: Option<String>,
    list_q: String,
    ctrl_held: bool,
    pending: Option<String>,
    uv: uv_editor::UvState,
    ref_opacity: f32,
    last_op: Option<tools::Modal>,
    soft_on: bool,
    soft_radius: f32,
    vp_ppp: f32,
    tweak: Option<egui::Pos2>,
    grab: bool,
    grab_req: bool,
    knife_press: Option<egui::Pos2>,
    mat_drag: Option<u32>,
    vp_shift: bool,
    modal: Option<tools::Modal>,
    hole: tools::HoleTool,
    hole_return: bool,
    loop_prev: Option<(((u32, u32), u64, u32), Vec<(Vec3, Vec3)>)>,
    subdiv_smooth: bool,
    col_pick: (u8, bool),
    merge_from: Option<u32>,
    merge_eps: f32,
    mirror_axis: usize,
    mirror_sym: bool,
    shelf_q: String,
    edge_cache: Option<(ObjId, u64, Arc<Vec<emesh::Edge>>)>,

    lv: texlevel::LevelExt,
}

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    new_model(gpu, rs)
}
pub fn new_model(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let mut t = new_with(gpu, rs, scene_handle());
    t.snap = false;
    t.last_edit_mode = Mode::Vertex;
    Box::new(t)
}
pub fn new_level(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let mut t = new_with(gpu, rs, level_handle());
    t.kind = Kind::Level;
    t.toggle_quad();
    Box::new(t)
}
fn new_with(gpu: &Gpu, rs: &egui_wgpu::RenderState, handle: Arc<RwLock<BuildScene>>) -> BuildTab {
    BuildTab {
        kind: Kind::Model,
        anim: None,
        animating: false,
        anim_back: 0,
        modal_kind: GizmoMode::Translate,
        modal_num: String::new(),
        modal_axis: None,
        modal_lock: None,
        modal_confirm: false,
        modal_next: None,
        modal_m0: Vec2::ZERO,
        box_next: false,
        hide_side: false,
        hide_tools: false,
        add_menu: None,
        no_menu: false,
        gpu: gpu.clone(),
        rs: rs.clone(),
        ball: None,
        matnodes: Default::default(),
        nbake: Default::default(),
        formats: Default::default(),
        rendering: Default::default(),
        phys: Default::default(),
        hair_dirty: false,
        rg: Default::default(),
        solved_key: (0, 0),
        geo_view: Default::default(),
        r: render::Renderer::new(gpu, rs),
        handle,
        sel: Sel::default(),
        list_anchor: None,
        cam: Cam::default(),
        picker: picker::Picker::default(),
        tool: Tool::Select,
        gizmo_mode: GizmoMode::Translate,
        select_only: false,
        local_space: false,
        snap: true,
        view: render::ViewOpts::default(),
        active_mat: None,
        new_slot: None,
        work_y: 0.0,
        undo: vec![],
        undo_idx: 0,
        key: (0, 0),
        initialized: false,
        hover: Default::default(),
        last_hover_pos: None,
        gdrag: None,
        gizmo_hover: None,
        box_start: None,
        block: None,
        bone: None,
        painting: false,
        brush: Default::default(),
        sculpt: Default::default(),
        mover: None,
        pm: Default::default(),
        curve_ui: Default::default(),
        fonts: None,
        mk: Default::default(),
        want_panel: None,
        flip_panel: None,
        leave_uv: false,
        row_for: None,
        converting: None,
        hud: String::new(),
        vp_rect: Rect::NOTHING,
        view_area: Rect::NOTHING,
        block_depth: 0.0,
        paint_color: [1.0, 0.9, 0.7],
        paint_radius: 1.2,
        paint_strength: 1.0,
        cut_n: 1,
        extrude_dist: 0.5,
        light_kind: "omni",
        clip: vec![],
        wp: Default::default(),
        journey: Default::default(),
        still: Default::default(),
        edit: None,
        export_format: "",
        bundling: None,
        order: (0, vec![]),
        transient: Default::default(),
        thumbs: HashMap::new(),
        lgen: Default::default(),
        path: Default::default(),
        path_go: false,
        vp_alt: false,
        opening: Default::default(),
        bdrag: None,
        shelf_drag: None,
        mp: Default::default(),
        bevel_w: 0.1,
        selftest: 0,
        selftest_shown: 0,
        ghost: None,
        last_edit_mode: Mode::Face,
        new_prop: Default::default(),
        rendered: false,
        export_msg: String::new(),
        knife: vec![],
        knife_hover: None,
        quad: false,
        quad_frame: false,
        pane: 0,
        panes: [Cam::default(), Cam::default(), Cam::default(), Cam::default()],
        iso: None,
        rename: None,
        list_q: String::new(),
        ctrl_held: false,
        pending: None,
        uv: Default::default(),
        ref_opacity: 0.5,
        last_op: None,
        soft_on: false,
        soft_radius: 1.0,
        vp_ppp: 1.0,
        tweak: None,
        grab: false,
        grab_req: false,
        knife_press: None,
        mat_drag: None,
        vp_shift: false,
        modal: None,
        hole: Default::default(),
        hole_return: false,
        loop_prev: None,
        subdiv_smooth: false,
        col_pick: (1, false),
        merge_from: None,
        merge_eps: 0.02,
        mirror_axis: 0,
        mirror_sym: false,
        shelf_q: String::new(),
        edge_cache: None,
        lv: Default::default(),
    }
}

impl BuildTab {
    fn push_snap(&mut self, scene: &BuildScene, label: &str) {
        self.push_owned(scene.clone(), label);
    }
    fn push_owned(&mut self, scene: BuildScene, label: &str) {
        let key = (scene.sgen, scene.xgen);
        self.undo.truncate(self.undo_idx + 1);
        self.undo.push(Snap { label: history_panel::step_words(label), at: crate::util::time::unix_now(), scene });
        if self.undo.len() > STEPS_KEPT {
            self.undo.remove(0);
        }
        self.undo_idx = self.undo.len() - 1;
        self.key = key;
        self.edit = None;
    }
    fn commit(&mut self, scene: &mut BuildScene, label: &str) {
        if self.kind == Kind::Level {
            self.texture_lock(scene);
        }
        if scene.sync_linked() {
            scene.touch();
        }
        if scene.link_modifiers() {
            scene.touch();
        }
        if scene.sync_instances() {
            scene.touch();
        }
        if constraints::solve(scene) {
            scene.touch_xf();
        }
        if self.undo.get(self.undo_idx).is_some_and(|p| scene.fix_skins(&p.scene)) {
            crate::modules::notify_brief("Skin updated: weights / joints adjusted to the edit");
        }
        self.sel.validate(scene);
        self.push_snap(scene, label);
    }
    /// A panel changed something. Dragging a number or typing a name changes it every frame, so the undo step waits for
    /// `settle_edit`.
    fn edited(&mut self, label: &'static str) {
        self.edit = Some(label);
    }
    /// Something else moves the scene over several frames and makes its own step at the end.
    fn step_waiting(&self) -> bool {
        self.gdrag.is_some() || self.painting || self.nodes_waiting()
    }
    /// The end of a frame of Shape: what the panels changed becomes one undo step once the pointer and the text field are
    /// let go.
    fn settle_edit(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        if self.step_waiting() || (self.edit.is_none() && (scene.sgen, scene.xgen) == self.key) {
            return;
        }
        let label = *self.edit.get_or_insert("change settings");
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            self.commit(scene, label);
        }
    }
    /// Another scene comes in: what this tab still knows by the numbers of the old one goes.
    fn leave_scene(&mut self) {
        self.undo.clear();
        self.iso = None;
        let along = self.clip.iter().map(|o| o.id).collect();
        for o in &mut self.clip {
            o.leave_scene(&along);
        }
    }
    fn restore(&mut self, scene: &mut BuildScene, i: usize) {
        let kept = (scene.godot_dir.take(), scene.godot_sync, scene.export_env, std::mem::take(&mut scene.file));
        *scene = self.undo[i].scene.clone();
        (scene.godot_dir, scene.godot_sync, scene.export_env, scene.file) = kept;
        scene.reindex();
        scene.touch();
        self.sel.validate(scene);
        if let Some(aside) = &mut self.iso {
            // The next new object gets the number of the one that is gone.
            aside.retain(|id| scene.obj(*id).is_some());
        }
        self.key = (scene.sgen, scene.xgen);
        crate::modules::notify_brief(format!("{}", self.undo[i].label));
    }
    #[cfg(test)]
    fn do_undo_for_test(&mut self) {
        let h = self.handle.clone();
        let mut g = h.write().unwrap_or_else(|e| e.into_inner());
        self.do_undo(&mut g);
    }
    fn do_undo(&mut self, scene: &mut BuildScene) {
        if let Some(label) = self.edit {
            self.commit(scene, label);
        }
        if self.undo_idx > 0 {
            self.undo_idx -= 1;
            self.restore(scene, self.undo_idx);
        }
    }
    fn do_redo(&mut self, scene: &mut BuildScene) {
        if self.undo_idx + 1 < self.undo.len() {
            self.undo_idx += 1;
            self.restore(scene, self.undo_idx);
        }
    }
    fn run(&mut self, scene: &mut BuildScene, f: impl FnOnce(&mut BuildScene, &mut Sel) -> ops::R) {
        match f(scene, &mut self.sel) {
            Ok(l) => {
                self.sel.touch();
                self.commit(scene, l);
            }
            Err(e) => crate::modules::notify_brief(format!("{e:#}")),
        }
    }
    fn place(&self, at: Vec3, rot: f32) -> ops::Place {
        ops::Place { x: at.x, y: at.y, z: at.z, rot_y: rot, snap: self.snap }
    }
    fn view_center(&self) -> Vec3 {
        let t = self.cam.target;
        Vec3::new(t.x, self.work_y, t.z)
    }
    fn ensure_defaults(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        if scene.materials.is_empty() {
            // The one of the last new scene, or every New would leave another.
            let there = cx.shared.textures.iter().find(|t| is_starter_texture(t)).map(|t| t.id);
            let t = there.unwrap_or_else(|| cx.shared.add_texture("checker", 64, 64, starter_checker()));
            let m = scene.new_material("checker", Some(t));
            self.active_mat = Some(m);
        }
        if self.active_mat.is_none_or(|m| scene.mat(m).is_none()) {
            self.active_mat = scene.materials.first().map(|m| m.id);
        }
        if !self.initialized {
            self.initialized = true;
            if scene.objects.is_empty() {
                let level = self.kind == Kind::Level;
                let mut m = if level { emesh::make_box(8.0, 0.5, 8.0) } else { emesh::make_box(2.0, 2.0, 2.0) };
                for f in m.faces.iter_mut() {
                    f.m = self.active_mat;
                }
                let id = scene.add_mesh_object(if level { "Floor" } else { "Cube" }, m);
                if level {
                    if let Some(o) = scene.obj_mut(id) {
                        o.pos = [0.0, -0.25, 0.0];
                        o.collision = Collision::Trimesh;
                    }
                }
                self.sel.set_objs(vec![id], scene);
                if !level {
                    self.cam.target = Vec3::ZERO;
                    self.cam.dist = 7.5;
                }
            }
            self.push_snap(scene, history_panel::OPENED);
        }
    }

    fn ndc(&self, rect: Rect, p: egui::Pos2) -> Vec2 {
        Vec2::new((p.x - rect.min.x) / rect.width() * 2.0 - 1.0, 1.0 - (p.y - rect.min.y) / rect.height() * 2.0)
    }
    fn ray(&self, rect: Rect, p: egui::Pos2) -> (Vec3, Vec3) {
        self.cam.ray(self.ndc(rect, p), rect.width() / rect.height())
    }
    fn gsnap(&self, scene: &BuildScene) -> f32 {
        if self.snap { scene.grid } else { 0.0 }
    }
    /// Which objects this view draws and picks.
    fn in_view(&self, scene: &BuildScene) -> Vec<bool> {
        scene.visible_except(self.iso.as_ref())
    }
    fn pick_obj(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<picker::PickHit> {
        let (w, v) = (scene.world_matrices(), self.in_view(scene));
        let pose = self.tool == Tool::Pose;
        let skinning = self.tool == Tool::Weights;
        self.picker
            .pick(scene, &w, &v, ray.0, ray.1, &move |o| if skinning { o.kind == ObjKind::Mesh } else { !pose || o.kind == ObjKind::Bone })
    }
    fn point_under(&mut self, scene: &BuildScene, ray: (Vec3, Vec3)) -> Option<Vec3> {
        if let Some(h) = self.pick_obj(scene, ray) {
            return Some(h.point);
        }
        let (o, d) = ray;
        if d.y.abs() < 1e-6 {
            return None;
        }
        let t = (self.work_y - o.y) / d.y;
        if t > 0.0 { Some(o + d * t) } else { None }
    }
    fn gizmo_hidden(&self) -> bool {
        self.select_only && self.tool == Tool::Select
    }
    fn gizmo_frame(&self, scene: &BuildScene) -> Option<(Vec3, [Vec3; 3])> {
        if !matches!(self.tool, Tool::Select | Tool::Pose) || self.block.is_some() {
            return None;
        }
        let id = self.sel.active()?;
        let o = scene.obj(id)?;
        let w = scene.world_of(id);
        let basis = self.gizmo_basis(scene);
        if self.gizmo_mode != GizmoMode::Translate {
            if let Some(at) = self.pivot_point(scene) {
                return Some((at, basis));
            }
        }
        if self.sel.mode == Mode::Object {
            let org = if self.gizmo_mode == GizmoMode::Translate || self.sel.objs.len() < 2 {
                w.transform_point3(Vec3::ZERO)
            } else {
                self.sel.objs.iter().filter_map(|i| scene.obj(*i).map(|_| scene.world_of(*i).transform_point3(Vec3::ZERO))).sum::<Vec3>()
                    / self.sel.objs.len() as f32
            };
            Some((org, basis))
        } else if o.is_mesh() {
            let vs = self.sel.sel_verts(&o.mesh);
            if vs.is_empty() {
                return None;
            }
            Some((w.transform_point3(o.mesh.centroid(vs.iter())), basis))
        } else {
            None
        }
    }
    fn focus(&mut self, scene: &BuildScene) {
        self.focus_on(scene, false);
    }
    fn focus_on(&mut self, scene: &BuildScene, whole: bool) {
        let ids: Vec<ObjId> =
            if whole || self.sel.objs.is_empty() { scene.objects.iter().map(|o| o.id).collect() } else { self.sel.objs.clone() };
        let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        if self.sel.mode != Mode::Object && !whole {
            if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) {
                let w = scene.world_of(o.id);
                for v in self.sel.sel_verts(&o.mesh) {
                    let p = w.transform_point3(Vec3::from(o.mesh.verts[v as usize]));
                    mn = mn.min(p);
                    mx = mx.max(p);
                }
            }
        }
        if mn.x > mx.x {
            let w = scene.world_matrices();
            for id in ids {
                if let Some(i) = scene.idx(id) {
                    let (a, b) = scene.world_bounds(i, &w[i]);
                    mn = mn.min(a);
                    mx = mx.max(b);
                }
            }
        }
        self.cam.frame(mn, mx);
        if self.quad {
            for (i, p) in self.panes.iter_mut().enumerate() {
                if i != self.pane {
                    p.frame(mn, mx);
                }
            }
        }
    }

    fn begin_gizmo(&mut self, scene: &BuildScene, h: gizmo::Handle, view: &gizmo::GView, ray: (Vec3, Vec3), mouse: Vec2) {
        let d = gizmo::begin(self.gizmo_mode, h, view, ray, mouse);
        let kind = if self.sel.mode == Mode::Object {
            let selset: HashSet<ObjId> = self.sel.objs.iter().copied().collect();
            let has_anc = |o: &Object| {
                let mut p = o.parent.and_then(|p| scene.obj(p));
                let mut n = 0;
                while let Some(q) = p {
                    if selset.contains(&q.id) {
                        return true;
                    }
                    n += 1;
                    if n > 64 {
                        break;
                    }
                    p = q.parent.and_then(|p| scene.obj(p));
                }
                false
            };
            DragKind::Objects(
                self.sel
                    .objs
                    .iter()
                    .filter(|id| scene.obj(**id).is_some_and(|o| !has_anc(o)))
                    .map(|&id| {
                        let o = scene.obj(id).unwrap();
                        let pinv = o.parent.map(|p| scene.world_of(p).inverse()).unwrap_or(Mat4::IDENTITY);
                        (id, scene.world_of(id), pinv)
                    })
                    .collect(),
            )
        } else {
            let id = self.sel.active().unwrap();
            let o = scene.obj(id).unwrap();
            let w = scene.world_of(id);
            let vs: Vec<u32> = self.sel.sel_verts(&o.mesh).into_iter().collect();
            let part = if o.sym_x { Some(emesh::mirror_partners(&o.mesh, &vs, 0)) } else { None };
            let soft: Vec<(u32, Vec3, f32)> = if self.soft_on {
                let chosen: HashSet<u32> = vs.iter().copied().collect();
                let r = self.soft_radius.max(0.001);
                xform::soft_distances(&o.mesh, &chosen, r, self.mk.prop_connected)
                    .into_iter()
                    .map(|(i, d)| (i, w.transform_point3(Vec3::from(o.mesh.verts[i as usize])), self.mk.prop_shape.weight(d, r, i)))
                    .collect()
            } else {
                vec![]
            };
            let soft_part = if o.sym_x && !soft.is_empty() {
                let ids: Vec<u32> = soft.iter().map(|x| x.0).collect();
                emesh::mirror_partners(&o.mesh, &ids, 0)
            } else {
                HashMap::new()
            };
            let world: Vec<Vec3> = vs.iter().map(|&i| w.transform_point3(Vec3::from(o.mesh.verts[i as usize]))).collect();
            let own = if self.kind == Kind::Model && self.mk.pivot == model_ops::Pivot::Individual {
                model_ops::island_offsets(&o.mesh, &self.sel, &vs, &world, d.origin)
            } else {
                vec![]
            };
            DragKind::Verts {
                id,
                world,
                own,
                x0: vs.iter().map(|&i| o.mesh.verts[i as usize][0]).collect(),
                vs,
                inv: w.inverse(),
                part,
                soft,
                soft_part,
            }
        };
        let soft_obj = match &kind {
            DragKind::Objects(ts) => self.soft_objects(scene, &ts.iter().map(|t| t.0).collect()),
            _ => vec![],
        };
        self.gdrag = Some(GDrag { d, kind, moved: false, free: false, soft_obj });
    }
    fn update_gizmo(&mut self, scene: &mut BuildScene, ray: (Vec3, Vec3), mouse: Vec2) {
        let snap = self.gsnap(scene);
        self.mk.snap_mark = None;
        let element = self.kind == Kind::Model
            && self.snap != self.ctrl_held
            && self.mk.snap_to != model_ops::SnapTo::Increment
            && self.gdrag.as_ref().is_some_and(|g| g.d.mode == GizmoMode::Translate);
        self.mk.snap_normal = None;
        let found = if element { self.element_delta(scene, ray, mouse) } else { None };
        let Some(g) = &mut self.gdrag else { return };
        let stepped = self.snap != self.ctrl_held && !element;
        let Some(delta) = gizmo::update(&g.d, ray, mouse, if stepped && !g.free { snap.max(0.0001) } else { 0.0 }) else { return };
        let delta = match (delta, g.free && stepped) {
            (gizmo::Delta::Translate(t), true) => {
                let s = snap.max(0.0001);
                gizmo::Delta::Translate(Vec3::new((t.x / s).round() * s, (t.y / s).round() * s, (t.z / s).round() * s))
            }
            (d, _) => d,
        };
        self.apply_delta(scene, found.map_or(delta, gizmo::Delta::Translate));
        if let Some(DragKind::Objects(ts)) = self.gdrag.as_ref().map(|g| &g.kind) {
            let moved: Vec<ObjId> = ts.iter().map(|t| t.0).collect();
            if let Some(start) = self.undo.get(self.undo_idx) {
                scene.follow_skins(&start.scene, &moved);
            }
        }
    }
    fn element_delta(&mut self, scene: &BuildScene, ray: (Vec3, Vec3), mouse: Vec2) -> Option<Vec3> {
        let g = self.gdrag.as_ref()?;
        let size = Vec2::new(self.vp_rect.width(), self.vp_rect.height());
        let (mut objects, part, bases): (HashSet<ObjId>, Option<(ObjId, HashSet<u32>)>, Vec<Vec3>) = match &g.kind {
            DragKind::Objects(ts) => (ts.iter().map(|t| t.0).collect(), None, ts.iter().map(|t| t.1.w_axis.truncate()).collect()),
            DragKind::Verts { id, vs, world, soft, .. } => {
                (HashSet::new(), Some((*id, vs.iter().copied().chain(soft.iter().map(|s| s.0)).collect())), world.clone())
            }
        };
        loop {
            let more: Vec<ObjId> = scene
                .objects
                .iter()
                .filter(|o| o.parent.is_some_and(|p| objects.contains(&p)) && !objects.contains(&o.id))
                .map(|o| o.id)
                .collect();
            if more.is_empty() {
                break;
            }
            objects.extend(more);
        }
        let moving = model_ops::Moving { objects: &objects, part: part.as_ref().map(|p| (p.0, &p.1)) };
        let from = if bases.is_empty() { g.d.origin } else { bases.iter().sum::<Vec3>() / bases.len() as f32 };
        let (target, normal) =
            model_ops::snap_target(scene, &self.in_view(scene), &self.cam, size, mouse, ray, self.mk.snap_to, &moving, from)?;
        self.mk.snap_normal = normal;
        let base = bases.into_iter().min_by(|a, b| a.distance_squared(target).total_cmp(&b.distance_squared(target)))?;
        let mut delta = target - base;
        if !g.free {
            match g.d.handle {
                gizmo::Handle::Axis(a) => delta = g.d.basis[a] * delta.dot(g.d.basis[a]),
                gizmo::Handle::Plane(n) => delta -= g.d.basis[n] * delta.dot(g.d.basis[n]),
                _ => {}
            }
        }
        self.mk.snap_mark = Some(target);
        Some(delta)
    }
    pub(super) fn apply_delta(&mut self, scene: &mut BuildScene, delta: gizmo::Delta) {
        let Some(g) = &mut self.gdrag else { return };
        let (o, b) = (g.d.origin, g.d.basis);
        let delta_kind = match delta {
            gizmo::Delta::Translate(_) => 0,
            _ => 1,
        };
        let m = match delta {
            gizmo::Delta::Translate(t) => Mat4::from_translation(t),
            gizmo::Delta::Rotate { axis, angle } => {
                Mat4::from_translation(o) * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), angle)) * Mat4::from_translation(-o)
            }
            gizmo::Delta::Scale(s) => {
                let bm = Mat4::from_cols(b[0].extend(0.0), b[1].extend(0.0), b[2].extend(0.0), glam::Vec4::W);
                Mat4::from_translation(o) * bm * Mat4::from_scale(s) * bm.inverse() * Mat4::from_translation(-o)
            }
        };
        g.moved = true;
        match &g.kind {
            DragKind::Objects(ts) => {
                let each = self.kind == Kind::Model && self.mk.pivot == model_ops::Pivot::Individual && !matches!(delta_kind, 0);
                for (id, w0, pinv) in ts {
                    if let Some(ob) = scene.obj_mut(*id) {
                        let own = if each {
                            let shift = Mat4::from_translation(w0.w_axis.truncate() - o);
                            shift * m * shift.inverse()
                        } else {
                            m
                        };
                        ob.set_local(*pinv * own * *w0);
                    }
                }
                for (id, w0, pinv, weight) in &g.soft_obj {
                    if let Some(ob) = scene.obj_mut(*id) {
                        ob.set_local(*pinv * xform::part_way(m, *weight, o, *w0));
                    }
                }
                if let Some(normal) = self.mk.snap_normal.filter(|_| self.mk.snap_align && delta_kind == 0) {
                    for (id, w0, pinv) in ts {
                        if let Some(ob) = scene.obj_mut(*id) {
                            let (scale, turn, _) = w0.to_scale_rotation_translation();
                            let at = m.transform_point3(w0.w_axis.truncate());
                            let facing = Quat::from_rotation_arc((turn * Vec3::Y).normalize(), normal) * turn;
                            ob.set_local(*pinv * Mat4::from_scale_rotation_translation(scale, facing, at));
                        }
                    }
                }
                scene.touch_xf();
            }
            DragKind::Verts { id, vs, world, inv, part, x0, soft, soft_part, own } => {
                if let Some(ob) = scene.obj_mut(*id) {
                    let clip = modifiers::clip_axes(ob);
                    let mesh = ob.mesh_mut();
                    for (k, &vi) in vs.iter().enumerate() {
                        let around = own.get(k).copied().filter(|_| delta_kind != 0).unwrap_or(Vec3::ZERO);
                        mesh.verts[vi as usize] = inv.transform_point3(m.transform_point3(world[k] - around) + around).to_array();
                    }
                    for (vi, w0, t) in soft {
                        let q = inv.transform_point3(w0.lerp(m.transform_point3(*w0), *t)).to_array();
                        mesh.verts[*vi as usize] = q;
                        if let Some(&j) = soft_part.get(vi) {
                            mesh.verts[j as usize] = [-q[0], q[1], q[2]];
                        }
                    }
                    if let Some(part) = part {
                        let inset: HashSet<u32> = vs.iter().copied().collect();
                        for (k, &vi) in vs.iter().enumerate() {
                            let p = mesh.verts[vi as usize];
                            match part.get(&vi) {
                                None => {
                                    if x0[k].abs() < 1e-4 {
                                        mesh.verts[vi as usize][0] = 0.0;
                                    }
                                }
                                Some(&j) => {
                                    if inset.contains(&j) && x0[k] < 0.0 {
                                        continue;
                                    }
                                    mesh.verts[j as usize] = [-p[0], p[1], p[2]];
                                }
                            }
                        }
                    }
                    if clip.iter().any(|c| *c) {
                        for (k, &vi) in vs.iter().enumerate() {
                            let o0 = inv.transform_point3(world[k]);
                            let p = &mut mesh.verts[vi as usize];
                            for ax in 0..3 {
                                if clip[ax] && (o0[ax].abs() < 1e-4 || o0[ax] * p[ax] < 0.0) {
                                    p[ax] = 0.0;
                                }
                            }
                        }
                    }
                }
                scene.touch_xf();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/scene3d/drag_tests.rs"]
mod drag_tests;

/// The checker that a new scene starts with, untouched: nobody's work.
pub fn is_starter_texture(t: &crate::modules::SharedTex) -> bool {
    let named = t.name == "checker" || t.name.strip_prefix("checker_").is_some_and(|n| n.parse::<u32>().is_ok());
    named && t.w == 64 && t.h == 64 && *t.rgba == starter_checker()
}
pub fn starter_checker() -> Vec<u8> {
    let mut px = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let c: [u8; 3] = if (x / 8 + y / 8) % 2 == 1 { [122, 111, 93] } else { [156, 144, 122] };
            let edge = x == 0 || y == 0 || x == 63 || y == 63;
            let c = if edge { [61, 54, 43] } else { c };
            let i = (y * 64 + x) * 4;
            px[i..i + 3].copy_from_slice(&c);
            px[i + 3] = 255;
        }
    }
    px
}
pub mod world;
