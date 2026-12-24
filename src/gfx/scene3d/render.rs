use super::{camera::*, helpers::*, model::*, sel::*};
use crate::{gpu::Gpu, modules::Shared};
use eframe::{egui, egui_wgpu, wgpu};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

const COLOR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MAX_LIGHTS: usize = 16;
mod ext;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
    pub col: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [f32; 16],
    inv_view_proj: [f32; 16],
    eye: [f32; 4],
    psx: [f32; 4],
    screen: [f32; 4],
    sun_dir: [f32; 4],
    sun_col: [f32; 4],
    amb_col: [f32; 4],
    fog_col: [f32; 4],
    fog_p: [f32; 4],
    counts: [f32; 4],
    lp: [[f32; 4]; MAX_LIGHTS],
    lc: [[f32; 4]; MAX_LIGHTS],
    ld: [[f32; 4]; MAX_LIGHTS],
    post: [f32; 4],
    sky_top: [f32; 4],
    sky_hor: [f32; 4],
    sky_gnd: [f32; 4],
    view: [f32; 16],
    proj: [f32; 16],
    fog2: [f32; 4],
    fog3: [f32; 4],
    vol0: [f32; 4],
    vol1: [f32; 4],
    vol2: [f32; 4],
    vol3: [f32; 4],
    fv_inv: [[f32; 16]; 8],
    fv_col: [[f32; 4]; 8],
    fv_emi: [[f32; 4]; 8],
    fv_ext: [[f32; 4]; 8],
    post2: [f32; 4],
    bg: [f32; 4],
    sh: [[f32; 4]; 9],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Inst {
    model: [f32; 16],
    nrm: [f32; 16],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MatU {
    color: [f32; 4],
    emis: [f32; 4],
    flags: [f32; 4],
    coat: [f32; 4],
    tint: [f32; 4],
    maps: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct OvU {
    model: [f32; 16],
    p0: [f32; 4],
    hov: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BoxU {
    mvp: [f32; 16],
    rect: [f32; 4],
    n: [u32; 4],
}

pub fn tone_mode(name: &str) -> f32 {
    match name {
        "reinhard" => 1.0,
        "filmic" => 2.0,
        "aces" => 3.0,
        _ => 0.0,
    }
}
pub fn srgb_to_lin(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
pub fn lin3(c: [f32; 3]) -> [f32; 3] {
    [srgb_to_lin(c[0]), srgb_to_lin(c[1]), srgb_to_lin(c[2])]
}
pub fn srgb_of(c: f32) -> f32 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

struct Group {
    mat: Option<u32>,
    start: u32,
    count: u32,
}
struct GpuMesh {
    key: MeshKey,
    vb: Option<wgpu::Buffer>,
    groups: Vec<Group>,
    skin: Option<GpuSkin>,
}
struct GpuSkin {
    _rest: wgpu::Buffer,
    _sk: wgpu::Buffer,
    mats: wgpu::Buffer,
    bg: wgpu::BindGroup,
    n: u32,
    hash: u64,
}
struct Post {
    fx: crate::screenfx::render::FxRenderer,
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    w: u32,
    h: u32,
    bg: wgpu::BindGroup,
}
const BLIT_WGSL: &str = "@group(0) @binding(0) var t: texture_2d<f32>;\n@group(0) @binding(1) var s: sampler;\nstruct VO { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> };\n@vertex fn vs(@builtin(vertex_index) i: u32) -> VO { let x = f32((i << 1u) & 2u); let y = f32(i & 2u); var o: VO; o.p = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0); o.uv = vec2<f32>(x, y); return o; }\n@fragment fn fs(v: VO) -> @location(0) vec4<f32> { return vec4<f32>(textureSampleLevel(t, s, v.uv, 0.0).rgb, 1.0); }\n";
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SkinV {
    j: [u32; 4],
    w: [f32; 4],
}
#[derive(PartialEq, Clone, Copy)]
struct MeshKey {
    rev: u64,
    scl: [u32; 3],
    texel: u32,
    texsig: u64,
    colors: bool,
    morph: u64,
    skin: u64,
    mods: u64,
    wxf: u64,
}
struct TexGpu {
    rev: u32,
    w: u32,
    h: u32,
    view: wgpu::TextureView,
}
struct MatGpu {
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    alpha: AlphaMode,
    double: bool,
    custom: Option<ext::Custom>,
    dynu: Option<ext::DynU>,
}

struct Overlay {
    rev: u64,
    topo: u64,
    nv: u32,
    ne: u32,
    nt: u32,
    vpos: wgpu::Buffer,
    _edges: wgpu::Buffer,
    _tris: wgpu::Buffer,
    vflag: wgpu::Buffer,
    eflag: wgpu::Buffer,
    fflag: wgpu::Buffer,
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    edge_list: Vec<Edge2>,
    edge_index: Option<HashMap<Edge2, u32>>,
    flag_key: (u64, u8, u8),
}
type Edge2 = (u32, u32);

struct HBuf {
    buf: Option<wgpu::Buffer>,
    cap: u64,
    n: u32,
}
impl HBuf {
    fn new() -> Self {
        HBuf { buf: None, cap: 0, n: 0 }
    }
    fn upload(&mut self, g: &Gpu, v: &[HVert]) {
        self.n = v.len() as u32;
        if v.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(v);
        if self.buf.is_none() || self.cap < bytes.len() as u64 {
            self.cap = (bytes.len() as u64).next_power_of_two().max(4096);
            self.buf = Some(g.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("helpers"),
                size: self.cap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        g.queue.write_buffer(self.buf.as_ref().unwrap(), 0, bytes);
    }
}
struct Target {
    w: u32,
    h: u32,
    msaa: u32,
    msaa_view: Option<wgpu::TextureView>,
    resolve: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
}

struct Pipes {
    scene: Vec<wgpu::RenderPipeline>,
    h_lines: [wgpu::RenderPipeline; 2],
    h_tris: [wgpu::RenderPipeline; 2],
    grid: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    pano: wgpu::RenderPipeline,
    ov_pt: [wgpu::RenderPipeline; 2],
    ov_ln: [wgpu::RenderPipeline; 2],
    ov_tri: [wgpu::RenderPipeline; 2],
}

pub struct ViewOpts {
    pub shading: u8,
    pub psx: bool,
    pub psx_res: u32,
    pub grid: bool,
    pub wire: bool,
    pub game: bool,
    pub colors_on: bool,
    pub xray: bool,
    pub helpers: bool,
    pub colliders: bool,
    pub filter: Option<crate::screenfx::FxStack>,
    pub filter_on: bool,
    pub transparent: bool,
    pub checker: bool,
}
impl Default for ViewOpts {
    fn default() -> Self {
        ViewOpts {
            shading: 0,
            psx: false,
            psx_res: 320,
            grid: true,
            wire: false,
            game: false,
            colors_on: true,
            xray: true,
            helpers: true,
            colliders: false,
            filter: None,
            filter_on: true,
            transparent: false,
            checker: false,
        }
    }
}
impl ViewOpts {
    pub fn active_filter(&self) -> Option<&crate::screenfx::FxStack> {
        self.filter.as_ref().filter(|s| self.filter_on && s.any_active())
    }
    pub fn filter_animates(&self) -> bool {
        self.filter_on && crate::screenfx::filter::animates(&self.filter)
    }
    pub fn menu_label(&self) -> String {
        match self.active_filter() {
            Some(f) => format!("View: {}", f.name),
            None => "View".into(),
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct ViewUi {
    pub game: bool,
    pub xray: bool,
    pub shading: bool,
}
/// The rows of a View menu: what is drawn over the scene, then how it looks.
pub fn view_ui(ui: &mut egui::Ui, salt: &str, v: &mut ViewOpts, show: ViewUi) -> bool {
    let mut ch = shown_ui(ui, v, show.xray);
    ui.separator();
    ch |= look_ui(ui, salt, v, show);
    ch
}
/// What is drawn over the scene. `xray`: the view has an edit mode.
pub fn shown_ui(ui: &mut egui::Ui, v: &mut ViewOpts, xray: bool) -> bool {
    let mut ch = false;
    ch |= crate::ui::menu::check(ui, &mut v.helpers, "Helpers")
        .on_hover_text("Bones, lights, cameras, markers, selection outlines and the grid. Off = clean view of just the models")
        .changed();
    ch |= ui
        .add_enabled(v.helpers, |ui: &mut egui::Ui| crate::ui::menu::check(ui, &mut v.grid, "Grid"))
        .on_disabled_hover_text("The grid is hidden together with the helpers: turn Helpers on to show it")
        .changed();
    if xray {
        ch |= crate::ui::menu::check(ui, &mut v.xray, "Select through mesh")
            .on_hover_text("Edit mode: vertices and edges behind the surface are shown and can be clicked / box-selected")
            .changed();
    }
    ch
}
/// The names of `ViewOpts::shading`, for a menu and for a bar.
pub const SHADINGS: [(u8, &str, &str); 3] = [(0, "Textured and lit", "Lit"), (1, "Unlit", "Unlit"), (2, "Flat colour", "Flat")];
/// How the scene looks: shading, the game's light, wireframe, filters.
pub fn look_ui(ui: &mut egui::Ui, salt: &str, v: &mut ViewOpts, show: ViewUi) -> bool {
    let mut ch = false;
    if show.shading {
        for (s, l, _) in SHADINGS {
            ch |= crate::ui::menu::value(ui, &mut v.shading, s, l).changed();
        }
        ui.separator();
    }
    if show.game {
        ch |= crate::ui::menu::check(ui, &mut v.game, "Game lighting")
            .on_hover_text("Sun, lights, fog and sky as set under Environment. Off = neutral editor light")
            .changed();
    }
    ch |= crate::ui::menu::check(ui, &mut v.wire, "Wireframe").changed();
    ch |= crate::ui::menu::check(ui, &mut v.psx, "PSX look")
        .on_hover_text("Low resolution, affine UVs, vertex snapping, 15-bit dither")
        .changed();
    if v.psx {
        ui.horizontal_wrapped(|ui| {
            for r in [240u32, 320, 480, 640] {
                ch |= crate::theme::kit::selectable_value(ui, &mut v.psx_res, r, format!("{r}p")).changed();
            }
        });
    }
    ui.separator();
    ch |= crate::screenfx::filter::filter_ui_on(ui, salt, &mut v.filter, &mut v.filter_on);
    ch
}
static WARNINGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub fn take_warnings() -> Vec<String> {
    WARNINGS.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default()
}
#[derive(Default)]
struct FogWalls {
    n: usize,
    inv: [[f32; 16]; 8],
    col: [[f32; 4]; 8],
    emi: [[f32; 4]; 8],
    ext: [[f32; 4]; 8],
}
pub struct FrameParams<'a> {
    pub scene: &'a BuildScene,
    pub shared: &'a Shared,
    pub cam: &'a Cam,
    pub px: (u32, u32),
    pub view: &'a ViewOpts,
    pub sel: &'a Sel,
    pub work_y: f32,
    pub hover: Hover,
    pub transient: &'a HelperGeo,
}
#[derive(Clone, Copy, Default)]
pub struct Hover {
    pub vert: Option<u32>,
    pub edge: Option<(u32, u32)>,
    pub face: Option<u32>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    Vert,
    Edge,
}

pub struct Renderer {
    g: Gpu,
    rs: egui_wgpu::RenderState,
    bgl0: wgpu::BindGroupLayout,
    bgl_mat: wgpu::BindGroupLayout,
    bgl_ov: wgpu::BindGroupLayout,
    bgl_cs: wgpu::BindGroupLayout,
    bgl_skin: wgpu::BindGroupLayout,
    cs_skin: wgpu::ComputePipeline,
    pipes: [Pipes; 2],
    id_pt: wgpu::RenderPipeline,
    id_ln: wgpu::RenderPipeline,
    id_depth: wgpu::RenderPipeline,
    cs_box: wgpu::ComputePipeline,
    globals: wgpu::Buffer,
    inst: wgpu::Buffer,
    inst_cap: usize,
    inst_epoch: u32,
    samp_mip: wgpu::Sampler,
    samp_near: wgpu::Sampler,
    g0: Option<(wgpu::BindGroup, bool)>,
    sh: [[f32; 4]; 9],
    sh_key: u64,
    packed: HashMap<MatId, (u64, TexGpu)>,
    checker_mat: Option<MatGpu>,
    checker_on: bool,
    pano_mat: Option<MatGpu>,
    dummy_tex: wgpu::TextureView,
    textures: HashMap<u32, TexGpu>,
    mats: HashMap<MatId, MatGpu>,
    default_mat: Option<MatGpu>,
    mats_valid: bool,
    mat_sig: u64,
    tex_sig: u64,
    meshes: HashMap<ObjId, GpuMesh>,
    mesh_epoch: u32,
    overlays: HashMap<ObjId, Overlay>,
    bundle: Option<wgpu::RenderBundle>,
    bundle_key: (u64, u64, u32, u32, u32, bool, u64),
    inst_key: (u64, u64),
    pl_scene: wgpu::PipelineLayout,
    x: ext::Ext,
    world: Vec<Mat4>,
    vis: Vec<bool>,
    lights: Vec<([f32; 4], [f32; 4], [f32; 4])>,
    help_key: (u64, u64, u64, bool),
    hb: [HBuf; 4],
    tb: [HBuf; 4],
    target: Option<Target>,
    pub tex_id: Option<egui::TextureId>,
    slot: usize,
    slots: Vec<(Option<Target>, Option<egui::TextureId>)>,
    tex_filter: wgpu::FilterMode,
    pub stats: Stats,
    id_tex: Option<(wgpu::Texture, wgpu::TextureView, wgpu::TextureView, u32, u32)>,
    post: Option<Post>,
    bgl_blit: wgpu::BindGroupLayout,
    blit: [wgpu::RenderPipeline; 2],
    skin_key: (u64, u64, u32),
    skin_warned: HashSet<ObjId>,
    frame_keys: Vec<u64>,
}
#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub mesh_rebuilds: u32,
    pub bundle_rebuilds: u32,
    pub draw_groups: u32,
    pub tris: u64,
}

fn hash64(h: &mut u64, v: u64) {
    *h = (*h ^ v).wrapping_mul(0x100000001b3).rotate_left(5);
}

fn bgl_entry(b: u32, vis: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding: b, visibility: vis, ty, count: None }
}
fn buf_ty(t: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: t, has_dynamic_offset: false, min_binding_size: None }
}

impl Renderer {
    pub fn new(g: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let d = &g.device;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let bgl0 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("g0"),
            entries: &[
                bgl_entry(0, vf, buf_ty(wgpu::BufferBindingType::Uniform)),
                bgl_entry(1, vf, buf_ty(ro)),
                bgl_entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let bgl_mat = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mat"),
            entries: &[
                bgl_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buf_ty(wgpu::BufferBindingType::Uniform)),
                bgl_entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                bgl_entry(
                    2,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                bgl_entry(
                    3,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let mut oe = vec![bgl_entry(0, vf, buf_ty(wgpu::BufferBindingType::Uniform))];
        for b in 1..=6 {
            oe.push(bgl_entry(b, wgpu::ShaderStages::VERTEX, buf_ty(ro)));
        }
        let bgl_ov = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("ov"), entries: &oe });
        let cs = wgpu::ShaderStages::COMPUTE;
        let bgl_cs = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cs"),
            entries: &[
                bgl_entry(0, cs, buf_ty(wgpu::BufferBindingType::Uniform)),
                bgl_entry(1, cs, buf_ty(ro)),
                bgl_entry(2, cs, buf_ty(wgpu::BufferBindingType::Storage { read_only: false })),
            ],
        });
        let bgl_skin = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skin"),
            entries: &[
                bgl_entry(0, cs, buf_ty(ro)),
                bgl_entry(1, cs, buf_ty(ro)),
                bgl_entry(2, cs, buf_ty(ro)),
                bgl_entry(3, cs, buf_ty(wgpu::BufferBindingType::Storage { read_only: false })),
            ],
        });
        let common = include_str!("shaders/common.wgsl");
        let sm = |name: &str, src: &str| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(format!("{common}\n{src}").into()),
            })
        };
        let m_scene = sm("scene", include_str!("shaders/scene.wgsl"));
        let m_help = sm("helper", include_str!("shaders/helper.wgsl"));
        let m_ov = sm("overlay", include_str!("shaders/overlay.wgsl"));
        let m_box = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("boxsel"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/boxsel.wgsl").into()),
        });
        let pl = |bgls: &[&wgpu::BindGroupLayout]| {
            let v: Vec<Option<&wgpu::BindGroupLayout>> = bgls.iter().map(|b| Some(*b)).collect();
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &v, immediate_size: 0 })
        };
        let (pl_scene, pl_g, pl_ov) = (pl(&[&bgl0, &bgl_mat]), pl(&[&bgl0]), pl(&[&bgl0, &bgl_ov]));
        let x = ext::Ext::new(g, &bgl0);
        let vattr = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];
        let hattr = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let alpha_blend = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        });
        let mk_pipes = |samples: u32| -> Pipes {
            let depth = |write: bool, test: bool, bias: i32| {
                Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(if test { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Always }),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: bias, slope_scale: if bias != 0 { -1.0 } else { 0.0 }, clamp: 0.0 },
                })
            };
            let ms = wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false };
            let tgt = |blend: Option<wgpu::BlendState>| {
                [Some(wgpu::ColorTargetState { format: COLOR_FMT, blend, write_mask: wgpu::ColorWrites::ALL })]
            };
            let mut scene = vec![];
            for cull in 0..2 {
                for blend in 0..2 {
                    scene.push(d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("scene"),
                        layout: Some(&pl_scene),
                        vertex: wgpu::VertexState {
                            module: &m_scene,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: 44,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &vattr,
                            })],
                        },
                        primitive: wgpu::PrimitiveState {
                            cull_mode: if cull == 0 { Some(wgpu::Face::Back) } else { None },
                            ..Default::default()
                        },
                        depth_stencil: depth(blend == 0, true, 0),
                        multisample: ms,
                        fragment: Some(wgpu::FragmentState {
                            module: &m_scene,
                            entry_point: Some("fs"),
                            compilation_options: Default::default(),
                            targets: &tgt(if blend == 1 { alpha_blend } else { None }),
                        }),
                        multiview_mask: None,
                        cache: None,
                    }));
                }
            }
            let hp = |topo: wgpu::PrimitiveTopology, test: bool| {
                d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("helper"),
                    layout: Some(&pl_g),
                    vertex: wgpu::VertexState {
                        module: &m_help,
                        entry_point: Some("vs_h"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 28,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &hattr,
                        })],
                    },
                    primitive: wgpu::PrimitiveState { topology: topo, ..Default::default() },
                    depth_stencil: depth(false, test, 0),
                    multisample: ms,
                    fragment: Some(wgpu::FragmentState {
                        module: &m_help,
                        entry_point: Some("fs_h"),
                        compilation_options: Default::default(),
                        targets: &tgt(alpha_blend),
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
            let grid = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("grid"),
                layout: Some(&pl_g),
                vertex: wgpu::VertexState {
                    module: &m_help,
                    entry_point: Some("vs_g"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: depth(false, true, 0),
                multisample: ms,
                fragment: Some(wgpu::FragmentState {
                    module: &m_help,
                    entry_point: Some("fs_g"),
                    compilation_options: Default::default(),
                    targets: &tgt(alpha_blend),
                }),
                multiview_mask: None,
                cache: None,
            });
            let sky = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sky"),
                layout: Some(&pl_g),
                vertex: wgpu::VertexState {
                    module: &m_help,
                    entry_point: Some("vs_sky"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: depth(false, true, 0),
                multisample: ms,
                fragment: Some(wgpu::FragmentState {
                    module: &m_help,
                    entry_point: Some("fs_sky"),
                    compilation_options: Default::default(),
                    targets: &tgt(None),
                }),
                multiview_mask: None,
                cache: None,
            });
            let pano = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pano"),
                layout: Some(&pl_scene),
                vertex: wgpu::VertexState {
                    module: &m_scene,
                    entry_point: Some("vs_pano"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: depth(false, true, 0),
                multisample: ms,
                fragment: Some(wgpu::FragmentState {
                    module: &m_scene,
                    entry_point: Some("fs_pano"),
                    compilation_options: Default::default(),
                    targets: &tgt(None),
                }),
                multiview_mask: None,
                cache: None,
            });
            let op = |vs: &str, fs: &str, test: bool, bias: i32| {
                d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("overlay"),
                    layout: Some(&pl_ov),
                    vertex: wgpu::VertexState {
                        module: &m_ov,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: depth(false, test, bias),
                    multisample: ms,
                    fragment: Some(wgpu::FragmentState {
                        module: &m_ov,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &tgt(alpha_blend),
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
            Pipes {
                scene,
                sky,
                pano,
                h_lines: [hp(wgpu::PrimitiveTopology::LineList, false), hp(wgpu::PrimitiveTopology::LineList, true)],
                h_tris: [hp(wgpu::PrimitiveTopology::TriangleList, false), hp(wgpu::PrimitiveTopology::TriangleList, true)],
                grid,
                ov_pt: [op("vs_pt", "fs_pt", false, 0), op("vs_pt", "fs_pt", true, 0)],
                ov_ln: [op("vs_ln", "fs_ln", false, 0), op("vs_ln", "fs_ln", true, 0)],
                ov_tri: [op("vs_tri", "fs_tri", false, 0), op("vs_tri", "fs_tri", true, -2)],
            }
        };
        let pipes = [mk_pipes(1), mk_pipes(4)];
        let idp = |vs: &str, fs: &str, depth_write: bool, with_color: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("id"),
                layout: Some(&pl_ov),
                vertex: wgpu::VertexState { module: &m_ov, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &m_ov,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: if with_color { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::empty() },
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (id_pt, id_ln, id_depth) =
            (idp("vs_pt", "fs_id_pt", true, true), idp("vs_ln", "fs_id", true, true), idp("vs_depth", "fs_id", true, false));
        let cs_box = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("boxsel"),
            layout: Some(&pl(&[&bgl_cs])),
            module: &m_box,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let m_skin = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("skin"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/skin.wgsl").into()),
        });
        let cs_skin = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("skin"),
            layout: Some(&pl(&[&bgl_skin])),
            module: &m_skin,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let buf = |size: u64, usage| d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let globals = buf(std::mem::size_of::<Globals>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let inst = buf(256, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let samp_mip = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let samp_near = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            lod_max_clamp: 0.0,
            ..Default::default()
        });
        let dummy = d.create_texture_with_data(
            &g.queue,
            &wgpu::TextureDescriptor {
                label: Some("white"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[255, 255, 255, 255],
        );
        let dummy_tex = dummy.create_view(&Default::default());
        let bgl_blit = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
            entries: &[
                bgl_entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                bgl_entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let m_blit = d
            .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("blit"), source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()) });
        let pl_blit = pl(&[&bgl_blit]);
        let blit = [1u32, 4].map(|samples| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("blit"),
                layout: Some(&pl_blit),
                vertex: wgpu::VertexState {
                    module: &m_blit,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &m_blit,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: COLOR_FMT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        let mut r = Renderer {
            g: g.clone(),
            rs: rs.clone(),
            bgl0,
            bgl_mat,
            bgl_ov,
            bgl_cs,
            bgl_skin,
            cs_skin,
            pipes,
            id_pt,
            id_ln,
            id_depth,
            cs_box,
            globals,
            inst,
            inst_cap: 1,
            inst_epoch: 0,
            samp_mip,
            samp_near,
            g0: None,
            sh: [[0.0; 4]; 9],
            sh_key: 0,
            packed: HashMap::new(),
            checker_mat: None,
            checker_on: false,
            pano_mat: None,
            dummy_tex,
            textures: HashMap::new(),
            mats: HashMap::new(),
            default_mat: None,
            mats_valid: false,
            mat_sig: 0,
            tex_sig: 0,
            meshes: HashMap::new(),
            mesh_epoch: 0,
            overlays: HashMap::new(),
            bundle: None,
            bundle_key: (0, 0, 0, 0, 0, false, 0),
            inst_key: (0, 0),
            pl_scene: pl_scene.clone(),
            x,
            world: vec![],
            vis: vec![],
            lights: vec![],
            slot: 0,
            slots: vec![],
            help_key: (0, 0, 0, false),
            hb: [HBuf::new(), HBuf::new(), HBuf::new(), HBuf::new()],
            tb: [HBuf::new(), HBuf::new(), HBuf::new(), HBuf::new()],
            target: None,
            tex_id: None,
            tex_filter: wgpu::FilterMode::Linear,
            frame_keys: vec![],
            stats: Stats::default(),
            id_tex: None,
            post: None,
            bgl_blit,
            blit,
            skin_key: (0, 0, 0),
            skin_warned: HashSet::new(),
        };
        r.default_mat = Some(r.make_mat(&Material::new(0, "default", None), None, [0.82, 0.8, 0.76]));
        r
    }

    fn make_mat(&self, m: &Material, tex: Option<&TexGpu>, tint: [f32; 3]) -> MatGpu {
        let bump = m.normal_map().and_then(|t| self.textures.get(&t));
        let c = lin3(if m.id == 0 { tint } else { m.color });
        let e = lin3(m.emissive);
        let u = MatU {
            color: [c[0], c[1], c[2], m.cutoff],
            emis: [
                e[0] * m.emissive_strength,
                e[1] * m.emissive_strength,
                e[2] * m.emissive_strength,
                match m.alpha {
                    AlphaMode::Opaque => 0.0,
                    AlphaMode::Cutout => 1.0,
                    AlphaMode::Blend => 2.0,
                },
            ],
            flags: [m.unlit as u32 as f32, if bump.is_some() { m.normal_strength().max(0.0) } else { 0.0 }, m.roughness, m.metallic],
            coat: [m.coat.clearcoat, m.coat.clearcoat_rough, m.coat.transmission, m.coat.ior],
            tint: {
                let t = lin3(m.coat.specular_tint);
                [t[0], t[1], t[2], m.coat.specular]
            },
            maps: {
                let orm = self.packed.contains_key(&m.id);
                [
                    if orm { 1.0 } else { 0.0 },
                    if orm && m.map(super::matmore::MapKind::Height).is_some() { m.coat.height_scale } else { 0.0 },
                    if orm && m.map(super::matmore::MapKind::Occlusion).is_some() { 1.0 } else { 0.0 },
                    0.0,
                ]
            },
        };
        let ubuf = self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mat"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = tex.map(|t| &t.view).unwrap_or(&self.dummy_tex);
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("matbg"),
            layout: &self.bgl_mat,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(bump.map(|t| &t.view).unwrap_or(&self.dummy_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.packed.get(&m.id).map(|p| &p.1.view).unwrap_or(&self.dummy_tex)),
                },
            ],
        });
        MatGpu {
            ubuf,
            bg,
            alpha: if m.coat.transmission > 0.0 { AlphaMode::Blend } else { m.alpha },
            double: m.double_sided,
            custom: None,
            dynu: None,
        }
    }

    fn upload_texture(&self, t: &crate::modules::SharedTex) -> TexGpu {
        let (mut w, mut h) = (t.w.max(1), t.h.max(1));
        let mut data: Vec<u8> = Vec::new();
        let mut level = t.rgba.as_ref().clone();
        let mut levels = 0u32;
        loop {
            data.extend_from_slice(&level);
            levels += 1;
            if w == 1 && h == 1 {
                break;
            }
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let src = level;
            level = (0..nh)
                .into_par_iter()
                .flat_map_iter(|y| {
                    let src = &src;
                    (0..nw).flat_map(move |x| {
                        let mut acc = [0u32; 4];
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                                let i = ((sy * w + sx) * 4) as usize;
                                for c in 0..4 {
                                    acc[c] += src[i + c] as u32;
                                }
                            }
                        }
                        (0..4).map(move |c| (acc[c] / 4) as u8)
                    })
                })
                .collect();
            w = nw;
            h = nh;
        }
        let tex = self.g.device.create_texture_with_data(
            &self.g.queue,
            &wgpu::TextureDescriptor {
                label: Some("btex"),
                size: wgpu::Extent3d { width: t.w.max(1), height: t.h.max(1), depth_or_array_layers: 1 },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &data,
        );
        TexGpu { rev: t.rev, w: t.w, h: t.h, view: tex.create_view(&Default::default()) }
    }
    fn sync_materials(&mut self, scene: &BuildScene, shared: &Shared) {
        let mut sig = self.refresh_sources(scene);
        let mut tsig = 0u64;
        for m in &scene.materials {
            if let Some(sid) = &m.shader_id {
                for b in sid.bytes() {
                    hash64(&mut sig, b as u64);
                }
            }
            hash64(&mut sig, m.id as u64);
            hash64(&mut sig, m.tex.unwrap_or(0) as u64);
            for c in m.color.iter().chain(&m.emissive) {
                hash64(&mut sig, c.to_bits() as u64);
            }
            hash64(
                &mut sig,
                m.unlit as u64 | (m.alpha as u64) << 1 | (m.double_sided as u64) << 3 | (m.emissive_strength.to_bits() as u64) << 8,
            );
            hash64(&mut sig, m.cutoff.to_bits() as u64);
            hash64(&mut sig, (m.roughness.to_bits() as u64) << 32 | m.metallic.to_bits() as u64);
            if let Some(t) = m.normal_map().and_then(|t| shared.texture(t)) {
                hash64(&mut sig, t.id as u64 + 7);
                hash64(&mut sig, t.rev as u64);
                hash64(&mut sig, m.normal_strength().to_bits() as u64);
            }
            if !m.coat.plain() {
                for v in [m.coat.clearcoat, m.coat.clearcoat_rough, m.coat.transmission, m.coat.ior, m.coat.specular, m.coat.height_scale]
                    .iter()
                    .chain(&m.coat.specular_tint)
                {
                    hash64(&mut sig, v.to_bits() as u64 + 3);
                }
            }
            for kind in super::matmore::MapKind::ALL {
                if let Some(t) = m.map(kind).and_then(|t| shared.texture(t)) {
                    hash64(&mut sig, ((t.id as u64) << 32) | t.rev as u64 | (kind as u64) << 60);
                }
            }
            if let Some(t) = m.tex.and_then(|t| shared.texture(t)) {
                hash64(&mut sig, t.rev as u64);
                hash64(&mut sig, (t.w as u64) << 32 | t.h as u64);
                hash64(&mut tsig, m.id as u64);
                hash64(&mut tsig, (t.w as u64) << 32 | t.h as u64);
            }
        }
        let pano = if scene.env.sky_panorama {
            scene.env.links.get("PanoramaSkyMaterial.panorama").and_then(|v| v.parse::<u32>().ok()).filter(|t| shared.texture(*t).is_some())
        } else {
            None
        };
        if let Some(t) = pano.and_then(|t| shared.texture(t)) {
            hash64(&mut sig, t.id as u64 + 1);
            hash64(&mut sig, t.rev as u64);
        }
        if sig == self.mat_sig && self.mats_valid {
            return;
        }
        self.mat_sig = sig;
        self.tex_sig = tsig;
        self.mats_valid = true;
        for m in &scene.materials {
            for t in [m.tex, m.normal_map()].into_iter().flatten().filter_map(|t| shared.texture(t)) {
                if self.textures.get(&t.id).map(|g| g.rev != t.rev).unwrap_or(true) {
                    let g = self.upload_texture(t);
                    self.textures.insert(t.id, g);
                }
            }
        }
        if let Some(t) = pano.and_then(|t| shared.texture(t)) {
            if self.textures.get(&t.id).map(|g| g.rev != t.rev).unwrap_or(true) {
                let g = self.upload_texture(t);
                self.textures.insert(t.id, g);
            }
        }
        let used: HashSet<u32> = scene.materials.iter().flat_map(|m| [m.tex, m.normal_map()]).flatten().chain(pano).collect();
        self.textures.retain(|id, _| used.contains(id));
        let mut packed = std::mem::take(&mut self.packed);
        packed.retain(|id, _| scene.mat(*id).is_some_and(|m| super::matmore::MapKind::ALL.iter().any(|k| m.map(*k).is_some())));
        for m in &scene.materials {
            let maps = super::matmore::MapKind::ALL.map(|k| m.map(k).and_then(|t| shared.texture(t)));
            if maps.iter().all(Option::is_none) {
                packed.remove(&m.id);
                continue;
            }
            let mut want = 0xcbf29ce484222325u64;
            for t in &maps {
                hash64(&mut want, t.map_or(0, |t| ((t.id as u64) << 32) | t.rev as u64));
            }
            if packed.get(&m.id).is_some_and(|p| p.0 == want) {
                continue;
            }
            if let Some((w, h, px)) = super::matmore::pack_maps(maps) {
                let picture = crate::modules::SharedTex {
                    id: 0,
                    name: String::new(),
                    w,
                    h,
                    rgba: std::sync::Arc::new(px),
                    rev: 1,
                    tags: Default::default(),
                };
                let made = self.upload_texture(&picture);
                packed.insert(m.id, (want, made));
            }
        }
        self.packed = packed;
        let sky_key = pano.and_then(|t| shared.texture(t)).map_or(0, |t| ((t.id as u64) << 32) | t.rev as u64);
        if sky_key != self.sh_key {
            self.sh_key = sky_key;
            self.sh = pano.and_then(|t| shared.texture(t)).map_or([[0.0; 4]; 9], |t| super::matmore::harmonics(t.w, t.h, &t.rgba, 1.0));
        }
        let mut mats: HashMap<MatId, MatGpu> = HashMap::new();
        for m in &scene.materials {
            let tg = m.tex.and_then(|t| self.textures.get(&t));
            let tgp = tg.map(|t| TexGpu { rev: t.rev, w: t.w, h: t.h, view: t.view.clone() });
            let mg = match self.make_custom_mat(m, tgp.as_ref()) {
                Some(c) => c,
                None => self.make_mat(m, tgp.as_ref(), [1.0; 3]),
            };
            mats.insert(m.id, mg);
        }
        self.pano_mat = pano.map(|t| {
            let tg = self.textures.get(&t);
            let tgp = tg.map(|g| TexGpu { rev: g.rev, w: g.w, h: g.h, view: g.view.clone() });
            self.make_mat(&Material::new(0, "panorama", Some(t)), tgp.as_ref(), [1.0; 3])
        });
        self.x.animating = mats.values().any(|m| m.dynu.is_some());
        self.x.mat_gen += 1;
        self.mats = mats;
    }

    fn sync_meshes(&mut self, scene: &BuildScene, shared: &Shared, view: &ViewOpts, rest: Option<ObjId>) {
        let tex_dims: HashMap<MatId, (u32, u32)> =
            scene.materials.iter().filter_map(|m| m.tex.and_then(|t| shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
        let size_fn = move |m: Option<u32>| m.and_then(|m| tex_dims.get(&m).copied()).unwrap_or((64, 64));
        let wm = scene.world_matrices();
        let wsig = |i: usize, o: &Object| {
            if o.mesh.faces.iter().any(|f| f.tx.world && f.tx.auto) {
                let mut h = 0xcbf29ce484222325u64;
                for x in wm[i].to_cols_array() {
                    hash64(&mut h, x.to_bits() as u64);
                }
                h
            } else {
                0
            }
        };
        let key_of = |i: usize, o: &Object| MeshKey {
            wxf: wsig(i, o),
            rev: o.rev,
            scl: o.scl.map(|s| s.to_bits()),
            texel: scene.texel.to_bits(),
            texsig: self.tex_sig,
            colors: view.colors_on,
            morph: morph_sig(o),
            skin: o.valid_skin().filter(|_| Some(o.id) != rest).map_or(0, |s| (s.joints.len() as u64) << 1 | 1),
            mods: super::modifiers::sig(o, false, Some(o.id) == rest),
        };
        let dirty: Vec<usize> = scene
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_mesh() && !o.mesh.faces.is_empty())
            .filter(|(i, o)| self.meshes.get(&o.id).map(|g| g.key != key_of(*i, o)).unwrap_or(true))
            .map(|(i, _)| i)
            .collect();
        if !dirty.is_empty() {
            let built: Vec<(ObjId, MeshKey, Vec<Vertex>, Vec<Group>, Option<Vec<SkinV>>)> = dirty
                .par_iter()
                .map(|&i| {
                    let o0 = &scene.objects[i];
                    let key = key_of(i, o0);
                    let d = super::modifiers::shown(o0, false, Some(o0.id) == rest);
                    let o = &*d;
                    let (v, g) = build_vertices(o, scene.texel, &size_fn, view.colors_on, &wm[i]);
                    let sk = o.valid_skin().filter(|_| Some(o.id) != rest).map(|s| {
                        corner_sources(o)
                            .into_iter()
                            .map(|vi| {
                                let (j, w) = (s.j[vi as usize], s.w[vi as usize]);
                                SkinV { j: j.map(|x| x as u32), w }
                            })
                            .collect()
                    });
                    (o.id, key, v, g, sk)
                })
                .collect();
            let lim = self.g.device.limits();
            let (max_bind, max_buf) = (lim.max_storage_buffer_binding_size as u64, lim.max_buffer_size);
            let mut replaced = false;
            for (id, key, v, groups, sk) in built {
                if sk.is_none() {
                    if let Some(gm) = self.meshes.get_mut(&id) {
                        if gm.skin.is_none()
                            && gm.vb.as_ref().is_some_and(|b| b.size() == (v.len() * std::mem::size_of::<Vertex>()) as u64)
                            && gm.groups.len() == groups.len()
                            && gm.groups.iter().zip(&groups).all(|(a, b)| a.mat == b.mat && a.start == b.start && a.count == b.count)
                        {
                            self.g.queue.write_buffer(gm.vb.as_ref().unwrap(), 0, bytemuck::cast_slice(&v));
                            gm.key = key;
                            continue;
                        }
                    }
                }
                replaced = true;
                let fits = |n: usize| {
                    let (vb, sv) = (n as u64 * std::mem::size_of::<Vertex>() as u64, n as u64 * std::mem::size_of::<SkinV>() as u64);
                    vb.max(sv) <= max_bind.min(max_buf) && (key.skin >> 1) * 64 <= max_bind.min(max_buf)
                };
                let mut skinned = sk.as_ref().is_some_and(|s| s.len() == v.len());
                if skinned && !fits(v.len()) {
                    skinned = false;
                    if self.skin_warned.insert(id) {
                        let name = scene.obj(id).map(|o| o.name.clone()).unwrap_or_default();
                        if let Ok(mut w) = WARNINGS.lock() {
                            w.push(format!(
                                "\"{name}\" is too large for GPU skinning on this graphics card ({} vertices): shown in rest pose",
                                v.len()
                            ));
                        }
                    }
                }
                let usage = if skinned {
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE
                } else {
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
                };
                let vb = if v.is_empty() {
                    None
                } else {
                    Some(self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("mesh"),
                        contents: bytemuck::cast_slice(&v),
                        usage,
                    }))
                };
                let skin = match (skinned, &vb, sk) {
                    (true, Some(vb), Some(sk)) => Some(self.make_skin(vb, &v, &sk, (key.skin >> 1).max(1) as usize)),
                    _ => None,
                };
                self.meshes.insert(id, GpuMesh { key, vb, groups, skin });
            }
            if replaced {
                self.mesh_epoch += 1;
            }
            self.stats.mesh_rebuilds += dirty.len() as u32;
        }
        let emptied = self.meshes.keys().any(|id| scene.obj(*id).is_some_and(|o| o.mesh.faces.is_empty()));
        if self.meshes.len() > scene.objects.len() || !dirty.is_empty() || emptied {
            let ids: HashSet<ObjId> = scene.objects.iter().filter(|o| o.is_mesh() && !o.mesh.faces.is_empty()).map(|o| o.id).collect();
            let before = self.meshes.len();
            self.meshes.retain(|id, _| ids.contains(id));
            if self.meshes.len() != before {
                self.mesh_epoch += 1;
            }
            self.overlays.retain(|id, _| scene.obj(*id).is_some());
        }
    }
    fn make_skin(&self, vb: &wgpu::Buffer, rest: &[Vertex], sk: &[SkinV], nj: usize) -> GpuSkin {
        let d = &self.g.device;
        let st = wgpu::BufferUsages::STORAGE;
        let r = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin rest"),
            contents: bytemuck::cast_slice(rest),
            usage: st,
        });
        let k = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin w"),
            contents: bytemuck::cast_slice(sk),
            usage: st,
        });
        let mats = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skin mats"),
            size: (nj * 64) as u64,
            usage: st | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skinbg"),
            layout: &self.bgl_skin,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: r.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: k.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: mats.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: vb.as_entire_binding() },
            ],
        });
        GpuSkin { _rest: r, _sk: k, mats, bg, n: sk.len() as u32, hash: 0 }
    }
    fn run_skins(&mut self, scene: &BuildScene) {
        if !self.meshes.values().any(|m| m.skin.is_some()) {
            return;
        }
        let key = (scene.xgen, scene.sgen, self.mesh_epoch);
        if key == self.skin_key {
            return;
        }
        self.skin_key = key;
        let mut enc: Option<wgpu::CommandEncoder> = None;
        for (i, o) in scene.objects.iter().enumerate() {
            let Some(gs) = self.meshes.get_mut(&o.id).and_then(|g| g.skin.as_mut()) else { continue };
            let Some(m) = scene.skin_matrices(i, &self.world) else { continue };
            let flat: Vec<[f32; 16]> = m.iter().map(|x| x.to_cols_array()).collect();
            let mut h = 0u64;
            for f in flat.iter().flatten() {
                hash64(&mut h, f.to_bits() as u64);
            }
            let h = h | 1;
            if gs.hash == h {
                continue;
            }
            gs.hash = h;
            if flat.len() as u64 * 64 > gs.mats.size() {
                continue;
            }
            self.g.queue.write_buffer(&gs.mats, 0, bytemuck::cast_slice(&flat));
            let e = enc.get_or_insert_with(|| self.g.device.create_command_encoder(&Default::default()));
            let mut cp = e.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.cs_skin);
            cp.set_bind_group(0, &gs.bg, &[]);
            let groups = gs.n.div_ceil(256).max(1);
            let (gx, gy) = if groups > 65535 { (65535, groups.div_ceil(65535)) } else { (groups, 1) };
            cp.dispatch_workgroups(gx, gy, 1);
        }
        if let Some(e) = enc {
            self.g.queue.submit([e.finish()]);
        }
    }

    fn ensure_overlay(&mut self, o: &Object) {
        if self.overlays.get(&o.id).is_some_and(|ov| ov.rev == o.rev) {
            return;
        }
        let m = &*o.mesh;
        let topo = {
            let mut h = m.verts.len() as u64;
            for f in &m.faces {
                hash64(&mut h, f.v.len() as u64 + ((f.hidden as u64) << 40));
                for &v in &f.v {
                    hash64(&mut h, v as u64);
                }
            }
            for w in &m.wires {
                hash64(&mut h, ((w[0] as u64) << 32) | w[1] as u64 | (1 << 63));
            }
            h
        };
        let gone = super::model_ops::hidden_only(m);
        let place = |(i, p): (usize, &[f32; 3])| {
            if gone.contains(&(i as u32)) { [f32::MAX, f32::MAX, f32::MAX, 0.0] } else { [p[0], p[1], p[2], 0.0] }
        };
        if let Some(ov) = self.overlays.get_mut(&o.id) {
            if ov.topo == topo && ov.nv as usize == m.verts.len() {
                let vpos: Vec<[f32; 4]> = m.verts.iter().enumerate().map(place).collect();
                if !vpos.is_empty() {
                    self.g.queue.write_buffer(&ov.vpos, 0, bytemuck::cast_slice(&vpos));
                }
                ov.rev = o.rev;
                return;
            }
        }
        let d = &self.g.device;
        let vpos: Vec<[f32; 4]> = m.verts.iter().enumerate().map(place).collect();
        let et = super::emesh::EdgeTable::build(m);
        let lost = |i: usize| {
            let pair = et.faces[i];
            m.faces.get(pair[0] as usize).is_some_and(|f| f.hidden)
                && (pair[1] == u32::MAX || m.faces.get(pair[1] as usize).is_some_and(|f| f.hidden))
        };
        let mut edges: Vec<[u32; 2]> = et.edges.iter().enumerate().map(|(i, e)| if lost(i) { [e.0, e.0] } else { [e.0, e.1] }).collect();
        let loose: Vec<(u32, u32)> = m.wire_edges().collect();
        edges.extend(loose.iter().map(|e| [e.0, e.1]));
        let mut edge_list = et.edges;
        edge_list.extend(loose);
        let tris: Vec<[u32; 4]> = m.visible_triangles().into_iter().map(|(f, a, b, c)| [a, b, c, f]).collect();
        let mk = |data: &[u8], n: usize| {
            let mut v = data.to_vec();
            if v.is_empty() {
                v = vec![0; n.max(4)];
            }
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ovbuf"),
                contents: &v,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            })
        };
        let (nv, ne, nt) = (vpos.len() as u32, edges.len() as u32, tris.len() as u32);
        let (vb, eb, tb) = (mk(bytemuck::cast_slice(&vpos), 16), mk(bytemuck::cast_slice(&edges), 8), mk(bytemuck::cast_slice(&tris), 16));
        let (vf, ef, ff) = (mk(&[], 4), mk(&vec![0u8; ne as usize * 4], 4), mk(&vec![0u8; m.faces.len() * 4], 4));
        let vf = if nv > 0 { mk(&vec![0u8; nv as usize * 4], 4) } else { vf };
        let ubuf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ovu"),
            size: std::mem::size_of::<OvU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ovbg"),
            layout: &self.bgl_ov,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: vb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: vf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: eb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: ef.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: tb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: ff.as_entire_binding() },
            ],
        });
        self.overlays.insert(
            o.id,
            Overlay {
                rev: o.rev,
                topo,
                nv,
                ne,
                nt,
                vpos: vb,
                _edges: eb,
                _tris: tb,
                vflag: vf,
                eflag: ef,
                fflag: ff,
                ubuf,
                bg,
                edge_list,
                edge_index: None,
                flag_key: (0, 255, 255),
            },
        );
    }
    fn fill_flags(&mut self, o: &Object, sel: &Sel, purpose: u8) {
        let q = self.g.queue.clone();
        let Some(ov) = self.overlays.get_mut(&o.id) else { return };
        let key = (sel.rev, sel.mode as u8, purpose);
        if ov.flag_key == key {
            return;
        }
        ov.flag_key = key;
        let m = &*o.mesh;
        if purpose > 0 {
            let f = vec![purpose as u32; ov.ne as usize];
            q.write_buffer(&ov.eflag, 0, bytemuck::cast_slice(&f));
            return;
        }
        let mut vf = vec![0u32; ov.nv as usize];
        let mut ef = vec![0u32; ov.ne as usize];
        let mut ff = vec![0u32; m.faces.len()];
        let verts = sel.sel_verts(m);
        for &v in &verts {
            if let Some(x) = vf.get_mut(v as usize) {
                *x = 1;
            }
        }
        let edges: HashSet<Edge2> = match sel.mode {
            Mode::Edge => sel.edges.clone(),
            Mode::Face => super::emesh::edges_of_faces(m, &sel.faces),
            _ => HashSet::new(),
        };
        if !edges.is_empty() {
            if ov.edge_index.is_none() {
                ov.edge_index = Some(ov.edge_list.iter().enumerate().map(|(i, e)| (*e, i as u32)).collect());
            }
            let idx = ov.edge_index.as_ref().unwrap();
            for e in &edges {
                if let Some(&i) = idx.get(e) {
                    ef[i as usize] = 1;
                }
            }
        }
        if sel.mode == Mode::Face {
            for &f in &sel.faces {
                if let Some(x) = ff.get_mut(f) {
                    *x = 1;
                }
            }
        }
        if !vf.is_empty() {
            q.write_buffer(&ov.vflag, 0, bytemuck::cast_slice(&vf));
        }
        if !ef.is_empty() {
            q.write_buffer(&ov.eflag, 0, bytemuck::cast_slice(&ef));
        }
        if !ff.is_empty() {
            q.write_buffer(&ov.fflag, 0, bytemuck::cast_slice(&ff));
        }
    }
    fn write_ov_uniform(&self, id: ObjId, model: Mat4, p0: [f32; 4], hov: [u32; 4]) {
        if let Some(ov) = self.overlays.get(&id) {
            self.g.queue.write_buffer(&ov.ubuf, 0, bytemuck::bytes_of(&OvU { model: model.to_cols_array(), p0, hov }));
        }
    }

    pub fn select_slot(&mut self, i: usize) {
        if i == self.slot {
            return;
        }
        while self.slots.len() <= i.max(self.slot) {
            self.slots.push((None, None));
        }
        self.slots[self.slot] = (self.target.take(), self.tex_id.take());
        let (t, id) = std::mem::take(&mut self.slots[i]);
        self.target = t;
        self.tex_id = id;
        self.slot = i;
    }
    pub fn forget_frame(&mut self) {
        for key in self.frame_keys.iter_mut() {
            *key = 0;
        }
    }
    pub fn read_pixels(&self) -> Option<(u32, u32, Vec<u8>)> {
        let t = self.target.as_ref()?;
        let tex = crate::gpu::GpuTex { tex: t.resolve.clone(), view: t.resolve_view.clone(), w: t.w, h: t.h };
        Some((t.w, t.h, self.g.read_tex(&tex, 4)))
    }
    fn ensure_target(&mut self, w: u32, h: u32, msaa: u32, filter: wgpu::FilterMode) {
        if self.target.as_ref().is_some_and(|t| t.w == w && t.h == h && t.msaa == msaa) && self.tex_filter == filter {
            return;
        }
        let d = &self.g.device;
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = |fmt, samples, usage| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some("viewport"),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage,
                view_formats: &[],
            })
        };
        let resolve = tex(
            COLOR_FMT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let resolve_view = resolve.create_view(&Default::default());
        let msaa_view = if msaa > 1 {
            Some(tex(COLOR_FMT, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()))
        } else {
            None
        };
        let depth_view = tex(DEPTH_FMT, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let mut r = self.rs.renderer.write();
        match self.tex_id {
            Some(id) => r.update_egui_texture_from_wgpu_texture(d, &resolve_view, filter, id),
            None => self.tex_id = Some(r.register_native_texture(d, &resolve_view, filter)),
        }
        drop(r);
        self.tex_filter = filter;
        self.target = Some(Target { w, h, msaa, msaa_view, resolve, resolve_view, depth_view });
    }
    #[cfg(test)]
    pub fn target_texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|t| &t.resolve)
    }

    pub fn render(&mut self, fp: &FrameParams) -> Option<egui::TextureId> {
        let scene = fp.scene;
        let view = fp.view;
        let (pw, ph) = fp.px;
        if pw < 4 || ph < 4 {
            return self.tex_id;
        }
        let (tw, th) = if view.psx {
            let s = (view.psx_res as f32 / pw as f32).min(1.0);
            (((pw as f32 * s) as u32).max(8), ((ph as f32 * s) as u32).max(8))
        } else {
            (pw, ph)
        };
        let msaa = if view.psx { 1 } else { 4 };
        self.ensure_target(tw, th, msaa, if view.psx { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear });
        let edit_obj = if fp.sel.mode != Mode::Object {
            fp.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh() && o.mesh.has_geometry())
        } else {
            None
        };
        self.sync_materials(scene, fp.shared);
        self.sync_meshes(scene, fp.shared, view, edit_obj.map(|o| o.id));
        let fk = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (scene.sgen, scene.xgen, self.mat_sig, self.mesh_epoch, tw, th, fp.sel.rev, fp.sel.mode as u8, fp.work_y.to_bits())
                .hash(&mut h);
            for f in fp.cam.view_proj(tw as f32 / th as f32).to_cols_array().iter().chain(fp.cam.eye().to_array().iter()) {
                f.to_bits().hash(&mut h);
            }
            (
                view.shading,
                view.psx,
                view.psx_res,
                view.grid,
                view.wire,
                view.game,
                view.colors_on,
                view.xray,
                view.helpers,
                view.colliders,
                view.transparent,
            )
                .hash(&mut h);
            (fp.hover.vert, fp.hover.edge, fp.hover.face).hash(&mut h);
            let t = fp.transient;
            for v in [&t.lines, &t.tris, &t.lines_top, &t.tris_top] {
                v.len().hash(&mut h);
                bytemuck::cast_slice::<HVert, u8>(v).hash(&mut h);
            }
            format!("{:?}", scene.env).hash(&mut h);
            h.finish()
        };
        while self.frame_keys.len() <= self.slot {
            self.frame_keys.push(0);
        }
        if self.frame_keys[self.slot] == fk && !self.x.animating && view.active_filter().is_none() && self.tex_id.is_some() {
            return self.tex_id;
        }
        self.frame_keys[self.slot] = fk;
        let changed_struct = self.inst_key.0 != scene.sgen;
        let changed_xf = self.inst_key.1 != scene.xgen;
        if changed_struct || changed_xf || self.world.len() != scene.objects.len() {
            self.world = scene.world_matrices();
            if changed_struct || self.vis.len() != scene.objects.len() {
                self.vis = scene.effective_visible();
            }
            let insts: Vec<Inst> = self
                .world
                .par_iter()
                .map(|m| {
                    let n = m.inverse().transpose();
                    Inst { model: m.to_cols_array(), nrm: n.to_cols_array() }
                })
                .collect();
            if insts.len() > self.inst_cap || self.g0.is_none() {
                self.inst_cap = insts.len().max(1).next_power_of_two();
                self.inst = self.g.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("inst"),
                    size: (self.inst_cap * 128) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.g0 = None;
                self.inst_epoch += 1;
            }
            if !insts.is_empty() {
                self.g.queue.write_buffer(&self.inst, 0, bytemuck::cast_slice(&insts));
            }
            self.lights = scene
                .objects
                .iter()
                .enumerate()
                .filter(|(i, o)| o.kind == ObjKind::Light && self.vis[*i])
                .take(MAX_LIGHTS)
                .map(|(i, o)| {
                    let l = o.light.clone().unwrap_or_default();
                    let m = self.world[i];
                    let p = m.transform_point3(Vec3::ZERO);
                    let dir = m.transform_vector3(-Vec3::Z).normalize_or_zero();
                    let c = lin3(l.color);
                    let kind = match l.kind {
                        LightKind::Spot => 1.0,
                        _ => 0.0,
                    };
                    (
                        [p.x, p.y, p.z, l.range],
                        [c[0] * l.energy * 6.0, c[1] * l.energy * 6.0, c[2] * l.energy * 6.0, kind],
                        [dir.x, dir.y, dir.z, l.angle.to_radians().cos()],
                    )
                })
                .collect();
            self.inst_key = (scene.sgen, scene.xgen);
        }
        self.run_skins(scene);
        let aspect = tw as f32 / th as f32;
        let vp = fp.cam.view_proj(aspect);
        let eye = fp.cam.eye();
        let env = &scene.env;
        // Top, Front and Side stay evenly lit: their eye sits 500 units out, so game fog would hide everything.
        let game = view.game && !fp.cam.is_axis_view();
        let headlight = (eye + Vec3::new(1.0, 2.0, 0.5) * if fp.cam.is_ortho() { 20.0 } else { 1.0 } - fp.cam.target).normalize_or_zero();
        let sun = (-env.sun_dir()).normalize_or_zero();
        let sunl = if env.sun.on { env.sun.energy * 1.4 } else { 0.0 };
        let sc = lin3(env.sun.color);
        let ac = lin3(env.ambient);
        let fc = lin3(env.fog.color);
        let f = &env.fog;
        let v = &env.vol;
        let (fog_on, fog_mode, fog_density) = (f.on, f.exp as u32 as f32, f.density);
        let fc = fc;
        let fe = f.light_energy;
        let vol_on = game && v.on;
        let (va, ve) = (lin3(v.albedo), lin3(v.emission));
        let sun_pi = if env.sun.on { env.sun.energy * std::f32::consts::PI } else { 0.0 };
        let xo = &env.extra;
        let g_ = crate::godot_props::get;
        let post2 = {
            let adj = g_(xo, "Environment", "adjustment_enabled", 0.0) > 0.5;
            [
                g_(xo, "Environment", "tonemap_exposure", 1.0),
                if adj { g_(xo, "Environment", "adjustment_brightness", 1.0) } else { 1.0 },
                if adj { g_(xo, "Environment", "adjustment_contrast", 1.0) } else { 1.0 },
                if adj { g_(xo, "Environment", "adjustment_saturation", 1.0) } else { 1.0 },
            ]
        };
        let bg = {
            let m = g_(xo, "Environment", "background_mode", 2.0) as i32;
            if m == 2 {
                [g_(xo, "Environment", "background_energy_multiplier", 1.0), 0.0, 0.0, 0.0]
            } else {
                let c = xo.get("Environment.background_color").copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
                [c[0], c[1], c[2], 1.0]
            }
        };
        let mut fv = FogWalls::default();
        for (i, o) in scene.objects.iter().enumerate() {
            let Some(w) = &o.fog else { continue };
            if fv.n >= 8 || !self.vis.get(i).copied().unwrap_or(false) || o.mesh.verts.is_empty() {
                continue;
            }
            let (mn, mx) = BuildScene::local_bounds(o);
            let unit = self.world[i] * Mat4::from_translation((mn + mx) * 0.5) * Mat4::from_scale((mx - mn).max(Vec3::splat(0.001)));
            let (c, e) = (lin3(w.color), lin3(w.emission));
            let k = fv.n;
            fv.inv[k] = unit.inverse().to_cols_array();
            fv.col[k] = [c[0], c[1], c[2], w.density];
            fv.emi[k] = [e[0], e[1], e[2], w.kind() as f32];
            fv.ext[k] = [w.height_falloff, w.edge, self.world[i].w_axis.y, 0.0];
            fv.n += 1;
        }
        let mut gl = Globals {
            view_proj: vp.to_cols_array(),
            inv_view_proj: vp.inverse().to_cols_array(),
            eye: [eye.x, eye.y, eye.z, fp.cam.is_ortho() as u32 as f32],
            psx: [view.psx as u32 as f32, tw as f32 * 0.5, th as f32 * 0.5, view.shading as f32],
            screen: [
                tw as f32,
                th as f32,
                scene.grid.max(0.0625),
                match fp.cam.view {
                    ViewName::Front | ViewName::Back => 2.0,
                    ViewName::Left | ViewName::Right => 0.0,
                    _ => 1.0,
                },
            ],
            sun_dir: if game { [sun.x, sun.y, sun.z, 1.0] } else { [headlight.x, headlight.y, headlight.z, 0.0] },
            sun_col: [sc[0] * sunl, sc[1] * sunl, sc[2] * sunl, 0.0],
            amb_col: [ac[0] * env.ambient_energy * 1.6, ac[1] * env.ambient_energy * 1.6, ac[2] * env.ambient_energy * 1.6, 0.0],
            fog_col: [fc[0] * fe, fc[1] * fe, fc[2] * fe, (game && fog_on) as u32 as f32],
            fog_p: [env.fog.near, env.fog.far, fog_density, fog_mode],
            counts: [
                if game { self.lights.len() as f32 } else { 0.0 },
                (view.grid && view.helpers) as u32 as f32,
                fp.work_y,
                view.wire as u32 as f32,
            ],
            fog2: [f.sun_scatter, f.aerial, f.sky_affect, f.strength],
            fog3: [f.height, f.height_density, f.curve, fv.n as f32],
            vol0: [va[0], va[1], va[2], if vol_on { v.density } else { 0.0 }],
            vol1: [ve[0] * v.emission_energy, ve[1] * v.emission_energy, ve[2] * v.emission_energy, v.length],
            vol2: [v.anisotropy, v.ambient_inject, v.sky_affect, vol_on as u32 as f32],
            vol3: [sc[0] * sun_pi, sc[1] * sun_pi, sc[2] * sun_pi, 0.0],
            fv_inv: fv.inv,
            fv_col: fv.col,
            fv_emi: fv.emi,
            fv_ext: fv.ext,
            post2,
            bg,
            lp: [[0.0; 4]; MAX_LIGHTS],
            lc: [[0.0; 4]; MAX_LIGHTS],
            ld: [[0.0; 4]; MAX_LIGHTS],
            post: [tone_mode(&env.tonemap), if game && env.glow { env.glow_intensity } else { 0.0 }, 0.0, 0.0],
            sky_top: [env.sky.top[0], env.sky.top[1], env.sky.top[2], 0.0],
            sky_hor: [env.sky.horizon[0], env.sky.horizon[1], env.sky.horizon[2], 0.0],
            sky_gnd: [env.sky.ground[0], env.sky.ground[1], env.sky.ground[2], 0.0],
            view: fp.cam.view_matrix().to_cols_array(),
            proj: fp.cam.proj_matrix(aspect).to_cols_array(),
            sh: self.sh,
        };
        for (i, (p, c, d)) in self.lights.iter().enumerate() {
            gl.lp[i] = *p;
            gl.lc[i] = *c;
            gl.ld[i] = *d;
        }
        self.g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));
        self.update_dyn(env, game);
        if self.g0.as_ref().map(|g| g.1 != view.psx).unwrap_or(true) {
            let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("g0bg"),
                layout: &self.bgl0,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.inst.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(if view.psx { &self.samp_near } else { &self.samp_mip }),
                    },
                ],
            });
            self.g0 = Some((bg, view.psx));
        }
        self.checker_on = view.checker;
        if view.checker && self.checker_mat.is_none() {
            let picture = crate::modules::SharedTex {
                id: u32::MAX,
                name: "checker".into(),
                w: 512,
                h: 512,
                rgba: std::sync::Arc::new(super::uv_tools::checker_pixels(512)),
                rev: 1,
                tags: Default::default(),
            };
            let tg = self.upload_texture(&picture);
            self.checker_mat = Some(self.make_mat(&Material::new(0, "checker", Some(u32::MAX)), Some(&tg), [1.0; 3]));
        }
        let key =
            (scene.sgen, self.mat_sig, msaa, self.mesh_epoch, self.inst_epoch, view.psx, self.x.mat_gen ^ ((view.checker as u64) << 62));
        if self.bundle.is_none() || self.bundle_key != key {
            self.ensure_custom_pipes(msaa);
            self.record_bundle(scene, msaa);
            self.bundle_key = key;
            self.stats.bundle_rebuilds += 1;
        }
        let hk = (scene.sgen, scene.xgen, fp.sel.rev, view.colliders);
        if hk != self.help_key {
            let selset: HashSet<ObjId> = fp.sel.objs.iter().copied().collect();
            let geo = build_helpers(scene, &self.world, &self.vis, &selset, view.colliders);
            self.hb[0].upload(&self.g, &geo.lines);
            self.hb[1].upload(&self.g, &geo.tris);
            self.hb[2].upload(&self.g, &geo.lines_top);
            self.hb[3].upload(&self.g, &geo.tris_top);
            self.help_key = hk;
        }
        let t = fp.transient;
        self.tb[0].upload(&self.g, &t.lines);
        self.tb[1].upload(&self.g, &t.tris);
        self.tb[2].upload(&self.g, &t.lines_top);
        self.tb[3].upload(&self.g, &t.tris_top);
        self.update_outlines(scene, fp.sel);
        let mut edit_model = None;
        if let Some(o) = edit_obj {
            if let Some(i) = scene.idx(o.id) {
                self.ensure_overlay(o);
                self.fill_flags(o, fp.sel, 0);
                let h = fp.hover;
                let hv = [
                    h.vert.map(|v| v + 1).unwrap_or(0),
                    h.edge.and_then(|e| self.overlays[&o.id].edge_index_lookup(e)).map(|i| i + 1).unwrap_or(0),
                    h.face.map(|f| f + 1).unwrap_or(0),
                    0,
                ];
                self.write_ov_uniform(
                    o.id,
                    self.world[i],
                    [if fp.sel.mode == Mode::Vertex { 7.0 } else { 4.5 }, 1.8, if view.xray { 0.0 } else { -0.0004 }, 0.0],
                    hv,
                );
                edit_model = Some(o.id);
            }
        }
        let filter = view.active_filter().cloned();
        if filter.is_some() {
            self.ensure_post(tw, th);
        }
        let tgt = self.target.as_ref().unwrap();
        let pi = if msaa > 1 { 1 } else { 0 };
        let p = &self.pipes[pi];
        let bg_col = if game {
            let c = env.sky.horizon;
            [c[0] as f64, c[1] as f64, c[2] as f64]
        } else {
            let c = crate::theme::BAR;
            [c.r(), c.g(), c.b()].map(|v| v as f64 / 255.0)
        };
        let needs_sky = game || gl.fog3[3] > 0.0;
        let (color_view, resolve) = match &tgt.msaa_view {
            Some(m) => (m, Some(&tgt.resolve_view)),
            None => (&tgt.resolve_view, None),
        };
        let g0 = &self.g0.as_ref().unwrap().0;
        let mut enc = self.g.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("build"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if view.transparent {
                            wgpu::Color::TRANSPARENT
                        } else {
                            wgpu::Color { r: bg_col[0], g: bg_col[1], b: bg_col[2], a: 1.0 }
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tgt.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: if filter.is_some() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if view.transparent {
            } else if let (true, Some(mg)) = (game, &self.pano_mat) {
                pass.set_pipeline(&p.pano);
                pass.set_bind_group(0, g0, &[]);
                pass.set_bind_group(1, &mg.bg, &[]);
                pass.draw(0..3, 0..1);
            } else if needs_sky {
                pass.set_pipeline(&p.sky);
                pass.set_bind_group(0, g0, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(b) = &self.bundle {
                pass.execute_bundles([b]);
            }
            if filter.is_none() {
                self.draw_top(&mut pass, pi, view, fp, edit_model);
            }
        }
        if let (Some(stack), Some(post)) = (&filter, self.post.as_mut()) {
            static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let time = T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
            post.fx.record(&mut enc, stack, &tgt.resolve_view, (tw, th), time, &post.view, false, false);
            let post = self.post.as_ref().unwrap();
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("build top"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tgt.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit[pi]);
            pass.set_bind_group(0, &post.bg, &[]);
            pass.draw(0..3, 0..1);
            self.draw_top(&mut pass, pi, view, fp, edit_model);
        }
        self.g.queue.submit([enc.finish()]);
        self.tex_id
    }
    fn draw_top(&self, pass: &mut wgpu::RenderPass<'_>, pi: usize, view: &ViewOpts, fp: &FrameParams, edit_model: Option<ObjId>) {
        let p = &self.pipes[pi];
        let g0 = &self.g0.as_ref().unwrap().0;
        pass.set_bind_group(0, g0, &[]);
        if view.grid && view.helpers {
            pass.set_pipeline(&p.grid);
            pass.draw(0..3, 0..1);
        }
        let draw_h = |pass: &mut wgpu::RenderPass, bufs: &[HBuf; 4], top: bool| {
            let (li, ti) = if top { (2, 3) } else { (0, 1) };
            for (k, pipe) in [(li, &p.h_lines[!top as usize]), (ti, &p.h_tris[!top as usize])] {
                if let (Some(b), n) = (&bufs[k].buf, bufs[k].n) {
                    if n > 0 {
                        pass.set_pipeline(pipe);
                        pass.set_vertex_buffer(0, b.slice(..));
                        pass.draw(0..n, 0..1);
                    }
                }
            }
        };
        if view.helpers {
            draw_h(pass, &self.hb, false);
        }
        draw_h(pass, &self.tb, false);
        if view.helpers {
            self.draw_outlines(pass, pi);
        }
        if let Some(id) = edit_model {
            let ov = &self.overlays[&id];
            let dt = !view.xray as usize;
            pass.set_bind_group(1, &ov.bg, &[]);
            if fp.sel.mode == Mode::Face || fp.hover.face.is_some() {
                if ov.nt > 0 {
                    pass.set_pipeline(&p.ov_tri[dt]);
                    pass.draw(0..ov.nt * 3, 0..1);
                }
            }
            if ov.ne > 0 {
                pass.set_pipeline(&p.ov_ln[dt]);
                pass.draw(0..6, 0..ov.ne);
            }
            if ov.nv > 0 {
                pass.set_pipeline(&p.ov_pt[dt]);
                pass.draw(0..6, 0..ov.nv);
            }
        }
        if view.helpers {
            draw_h(pass, &self.hb, true);
        }
        draw_h(pass, &self.tb, true);
    }
    fn ensure_post(&mut self, w: u32, h: u32) {
        if self.post.as_ref().is_some_and(|p| p.w == w && p.h == h) {
            return;
        }
        let fx = self.post.take().map(|p| p.fx).unwrap_or_else(|| crate::screenfx::render::FxRenderer::new(&self.g));
        let tex = self.g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("view filter"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::screenfx::render::FX_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blitbg"),
            layout: &self.bgl_blit,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp_near) },
            ],
        });
        self.post = Some(Post { fx, _tex: tex, view, w, h, bg });
    }

    fn record_bundle(&mut self, scene: &BuildScene, msaa: u32) {
        let mut enc = self.g.device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
            label: Some("scene"),
            color_formats: &[Some(COLOR_FMT)],
            depth_stencil: Some(wgpu::RenderBundleDepthStencil { format: DEPTH_FMT, depth_read_only: false, stencil_read_only: true }),
            sample_count: msaa,
            multiview: None,
        });
        let p = &self.pipes[if msaa > 1 { 1 } else { 0 }];
        let g0 = &self.g0.as_ref().unwrap().0;
        enc.set_bind_group(0, g0, &[]);
        let mut groups = 0u32;
        let mut tris = 0u64;
        for pass in 0..3 {
            for (i, o) in scene.objects.iter().enumerate() {
                if !self.vis[i] || !o.is_mesh() || o.collision.role() == 2 || o.fog.is_some() || o.cutter {
                    continue;
                }
                let Some(gm) = self.meshes.get(&o.id) else { continue };
                let Some(vb) = &gm.vb else { continue };
                let mut bound = false;
                for gr in &gm.groups {
                    let mg = if let (true, Some(c)) = (self.checker_on, self.checker_mat.as_ref()) {
                        c
                    } else {
                        gr.mat.and_then(|m| self.mats.get(&m)).unwrap_or(self.default_mat.as_ref().unwrap())
                    };
                    let class = if mg.alpha == AlphaMode::Blend {
                        2
                    } else if mg.double {
                        1
                    } else {
                        0
                    };
                    if class != pass {
                        continue;
                    }
                    if !bound {
                        enc.set_vertex_buffer(0, vb.slice(..));
                        bound = true;
                    }
                    let custom = mg.custom.as_ref().and_then(|c| self.x.custom_pipes.get(&(c.src.clone(), c.alpha, c.cull_none, msaa)));
                    enc.set_pipeline(custom.unwrap_or(
                        &p.scene[match class {
                            0 => 0,
                            1 => 2,
                            _ => 3,
                        }],
                    ));
                    enc.set_bind_group(1, &mg.bg, &[]);
                    enc.draw(gr.start..gr.start + gr.count, i as u32..i as u32 + 1);
                    if pass == 0 || true {
                        groups += 1;
                        tris += gr.count as u64 / 3;
                    }
                }
            }
        }
        self.stats.draw_groups = groups;
        self.stats.tris = tris / 1;
        self.bundle = Some(enc.finish(&wgpu::RenderBundleDescriptor { label: Some("scene") }));
    }

    pub fn pick_element(
        &mut self,
        scene: &BuildScene,
        obj: ObjId,
        kind: PickKind,
        cam: &Cam,
        px: (u32, u32),
        cursor: Vec2,
        rad: f32,
        xray: bool,
    ) -> Option<u32> {
        let i = scene.idx(obj)?;
        let o = &scene.objects[i];
        if !o.is_mesh() || !o.mesh.has_geometry() {
            return None;
        }
        self.ensure_overlay(o);
        let world = scene.world_of(obj);
        let (w, h) = (px.0.max(8), px.1.max(8));
        let aspect = w as f32 / h as f32;
        self.ensure_id_tex(w, h);
        let d = &self.g.device;
        let vp = cam.view_proj(aspect);
        let mut gl: Globals = bytemuck::Zeroable::zeroed();
        gl.view_proj = vp.to_cols_array();
        gl.inv_view_proj = vp.inverse().to_cols_array();
        gl.screen = [w as f32, h as f32, 1.0, 1.0];
        let gbuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("idg"),
            contents: bytemuck::bytes_of(&gl),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let g0 = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl0,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gbuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.inst.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.samp_near) },
            ],
        });
        self.write_ov_uniform(obj, world, [20.0, 12.0, -0.0004, 0.0], [0; 4]);
        let ov = &self.overlays[&obj];
        let (ct, cv, dv, _, _) = self.id_tex.as_ref().unwrap();
        let r = rad.ceil() as u32;
        let (cx, cy) = (cursor.x.round() as i32, cursor.y.round() as i32);
        let (x0, y0) = ((cx - r as i32).max(0) as u32, (cy - r as i32).max(0) as u32);
        let (x1, y1) = (((cx + r as i32 + 1).max(0) as u32).min(w), ((cy + r as i32 + 1).max(0) as u32).min(h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let attempts: &[bool] = if xray { &[true, false] } else { &[true] };
        for &use_depth in attempts {
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("idpass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: cv,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: dv,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_bind_group(0, &g0, &[]);
                pass.set_bind_group(1, &ov.bg, &[]);
                if use_depth && ov.nt > 0 {
                    pass.set_pipeline(&self.id_depth);
                    pass.draw(0..ov.nt * 3, 0..1);
                }
                match kind {
                    PickKind::Vert => {
                        if ov.nv > 0 {
                            pass.set_pipeline(&self.id_pt);
                            pass.draw(0..6, 0..ov.nv);
                        }
                    }
                    PickKind::Edge => {
                        if ov.ne > 0 {
                            pass.set_pipeline(&self.id_ln);
                            pass.draw(0..6, 0..ov.ne);
                        }
                    }
                }
            }
            let (bw, bh) = (x1 - x0, y1 - y0);
            let bpr = (bw * 4 + 255) / 256 * 256;
            let rb = d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (bpr * bh) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: ct,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &rb,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(bh) },
                },
                wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
            );
            self.g.queue.submit([enc.finish()]);
            let ids = self.read_u32(&rb, bpr, bw, bh);
            let mut cand: HashSet<u32> = HashSet::new();
            for v in ids {
                if v != 0 {
                    cand.insert(v - 1);
                }
            }
            let size = Vec2::new(w as f32, h as f32);
            let mesh = &o.mesh;
            let proj = |p: [f32; 3]| cam.project(world.transform_point3(Vec3::from(p)), size).0;
            let ov = &self.overlays[&obj];
            let best = cand
                .into_iter()
                .filter_map(|c| {
                    let dist = match kind {
                        PickKind::Vert => (proj(*mesh.verts.get(c as usize)?) - cursor).length(),
                        PickKind::Edge => {
                            let e = ov.edge_list.get(c as usize)?;
                            let (a, b) = (proj(mesh.verts[e.0 as usize]), proj(mesh.verts[e.1 as usize]));
                            let ab = b - a;
                            let t = ((cursor - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                            (a + ab * t - cursor).length()
                        }
                    };
                    if dist <= rad { Some((c, dist)) } else { None }
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|x| x.0);
            if best.is_some() {
                return best;
            }
        }
        None
    }
    pub fn edge_of(&self, obj: ObjId, idx: u32) -> Option<(u32, u32)> {
        self.overlays.get(&obj)?.edge_list.get(idx as usize).copied()
    }

    fn read_u32(&self, rb: &wgpu::Buffer, bpr: u32, bw: u32, bh: u32) -> Vec<u32> {
        let slice = rb.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.g.device.poll(wgpu::PollType::wait_indefinitely());
        let _ = rx.recv();
        let data = slice.get_mapped_range().unwrap();
        let mut out = Vec::with_capacity((bw * bh) as usize);
        for y in 0..bh as usize {
            let row = &data[y * bpr as usize..y * bpr as usize + bw as usize * 4];
            out.extend(bytemuck::pod_collect_to_vec::<u8, u32>(row));
        }
        drop(data);
        rb.unmap();
        out
    }

    pub fn box_select(&mut self, scene: &BuildScene, obj: ObjId, cam: &Cam, px: (u32, u32), rect_px: [f32; 4]) -> Vec<bool> {
        let Some(i) = scene.idx(obj) else { return vec![] };
        let o = &scene.objects[i];
        let n = o.mesh.verts.len();
        if n == 0 {
            return vec![];
        }
        self.ensure_overlay(o);
        let world = scene.world_of(obj);
        let d = &self.g.device;
        let aspect = px.0 as f32 / px.1 as f32;
        let mvp = cam.view_proj(aspect) * world;
        let (nx0, nx1) = (rect_px[0] / px.0 as f32 * 2.0 - 1.0, rect_px[2] / px.0 as f32 * 2.0 - 1.0);
        let (ny0, ny1) = (1.0 - rect_px[3] / px.1 as f32 * 2.0, 1.0 - rect_px[1] / px.1 as f32 * 2.0);
        let u = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&BoxU {
                mvp: mvp.to_cols_array(),
                rect: [nx0.min(nx1), ny0.min(ny1), nx0.max(nx1), ny0.max(ny1)],
                n: [n as u32, 0, 0, 0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let out = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let rb = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let ov = &self.overlays[&obj];
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_cs,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: ov.vpos.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: out.as_entire_binding() },
            ],
        });
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.cs_box);
            cp.set_bind_group(0, &bg, &[]);
            let groups = (n as u32).div_ceil(256);
            let x = groups.min(32768);
            let y = groups.div_ceil(x);
            cp.dispatch_workgroups(x, y, 1);
        }
        enc.copy_buffer_to_buffer(&out, 0, &rb, 0, (n * 4) as u64);
        self.g.queue.submit([enc.finish()]);
        let slice = rb.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = d.poll(wgpu::PollType::wait_indefinitely());
        let _ = rx.recv();
        let data = slice.get_mapped_range().unwrap();
        let res: Vec<bool> = bytemuck::pod_collect_to_vec::<u8, u32>(&data).iter().map(|v| *v != 0).collect();
        drop(data);
        rb.unmap();
        res
    }
    #[cfg(test)]
    pub fn read_viewport(&self) -> Option<(u32, u32, Vec<u8>)> {
        let t = self.target.as_ref()?;
        let (w, h) = (t.w, t.h);
        let bpr = (w * 4 + 255) / 256 * 256;
        let d = &self.g.device;
        let rb = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (bpr * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            t.resolve.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &rb,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.g.queue.submit([enc.finish()]);
        let px = self.read_u32(&rb, bpr, w, h);
        Some((w, h, bytemuck::cast_slice::<u32, u8>(&px).to_vec()))
    }
}
impl Overlay {
    fn edge_index_lookup(&self, e: Edge2) -> Option<u32> {
        match &self.edge_index {
            Some(m) => m.get(&e).copied(),
            None => self.edge_list.binary_search(&e).ok().map(|i| i as u32),
        }
    }
}

fn morph_sig(o: &Object) -> u64 {
    let mut h = 0u64;
    for (i, m) in o.morphs.iter().enumerate() {
        if m.weight != 0.0 && m.verts.len() == o.mesh.verts.len() {
            hash64(&mut h, i as u64 + 1);
            hash64(&mut h, m.weight.to_bits() as u64);
        }
    }
    h
}
fn morphed(o: &Object) -> Option<Vec<[f32; 3]>> {
    let m = &*o.mesh;
    let act: Vec<&Morph> = o.active_morphs().collect();
    if act.is_empty() {
        return None;
    }
    Some(
        m.verts
            .par_iter()
            .enumerate()
            .map(|(i, b)| {
                let mut p = *b;
                for k in &act {
                    for c in 0..3 {
                        p[c] += k.weight * (k.verts[i][c] - b[c]);
                    }
                }
                p
            })
            .collect(),
    )
}
fn corner_sources(o: &Object) -> Vec<u32> {
    let m = &*o.mesh;
    let mut order: Vec<u32> = (0..m.faces.len() as u32).collect();
    order.par_sort_by_key(|&f| m.faces[f as usize].m.map(|x| x as i64).unwrap_or(-1));
    let mut out = Vec::new();
    for &fi in &order {
        let f = &m.faces[fi as usize];
        for i in 1..f.v.len().saturating_sub(1) {
            out.push(f.v[0]);
            out.push(f.v[i]);
            out.push(f.v[i + 1]);
        }
    }
    out
}
fn newell(verts: &[[f32; 3]], f: &super::emesh::Face) -> [f32; 3] {
    let mut n = Vec3::ZERO;
    let l = f.v.len();
    for i in 0..l {
        let (a, b) = (Vec3::from(verts[f.v[i] as usize]), Vec3::from(verts[f.v[(i + 1) % l] as usize]));
        n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    n.try_normalize().unwrap_or(Vec3::Y).to_array()
}
fn build_vertices(
    o: &Object,
    texel: f32,
    size_fn: &(dyn Fn(Option<u32>) -> (u32, u32) + Sync),
    colors: bool,
    world: &Mat4,
) -> (Vec<Vertex>, Vec<Group>) {
    let m = &*o.mesh;
    let mut order: Vec<u32> = (0..m.faces.len() as u32).collect();
    order.par_sort_by_key(|&f| m.faces[f as usize].m.map(|x| x as i64).unwrap_or(-1));
    let counts: Vec<usize> = order
        .iter()
        .map(|&f| {
            let f = &m.faces[f as usize];
            if f.hidden { 0 } else { f.v.len().saturating_sub(2) * 3 }
        })
        .collect();
    let total: usize = counts.iter().sum();
    let mut groups: Vec<Group> = vec![];
    let mut at = 0usize;
    for (k, &f) in order.iter().enumerate() {
        let mt = m.faces[f as usize].m;
        if groups.last().map(|g| g.mat != mt).unwrap_or(true) {
            groups.push(Group { mat: mt, start: at as u32, count: 0 });
        }
        groups.last_mut().unwrap().count += counts[k] as u32;
        at += counts[k];
    }
    let disp = morphed(o);
    let mut verts: Vec<Vertex> = vec![bytemuck::Zeroable::zeroed(); total];
    let sm =
        if o.smooth { Some(super::emesh::SmoothNormals::with_cos(disp.as_deref().unwrap_or(&m.verts), m, o.smooth_cos)) } else { None };
    let mut slices: Vec<&mut [Vertex]> = Vec::with_capacity(order.len());
    let mut rest: &mut [Vertex] = &mut verts;
    for &c in &counts {
        let (a, b) = rest.split_at_mut(c);
        slices.push(a);
        rest = b;
    }
    slices.par_iter_mut().zip(order.par_iter()).for_each(|(out, &fi)| {
        if out.is_empty() {
            return;
        }
        let f = &m.faces[fi as usize];
        let n = match &disp {
            Some(d) => newell(d, f),
            None => f.normal_for(m),
        };
        let uv = if f.tx.auto {
            let (w, h) = size_fn(f.m);
            super::emesh::project_face_w(m, f, o.scl, Some(world), w, h, texel)
        } else {
            f.uv.clone()
        };
        let corner = |c: usize| {
            let p = match &disp {
                Some(d) => d[f.v[c] as usize],
                None => m.verts[f.v[c] as usize],
            };
            let n = match &sm {
                Some(sn) => sn.corner(fi as usize, f.v[c], n),
                None => n,
            };
            let col = if colors { f.c.as_ref().map(|c2| c2[c]).unwrap_or([1.0; 3]) } else { [1.0; 3] };
            Vertex {
                pos: p,
                nrm: n,
                uv: {
                    let u = uv.get(c).copied().unwrap_or([0.0; 2]);
                    [u[0], 1.0 - u[1]]
                },
                col,
            }
        };
        for i in 1..f.v.len() - 1 {
            let k = (i - 1) * 3;
            out[k] = corner(0);
            out[k + 1] = corner(i);
            out[k + 2] = corner(i + 1);
        }
    });
    (verts, groups)
}
trait FaceNormal {
    fn normal_for(&self, m: &super::emesh::EMesh) -> [f32; 3];
}
impl FaceNormal for super::emesh::Face {
    fn normal_for(&self, m: &super::emesh::EMesh) -> [f32; 3] {
        m.face_normal(self).to_array()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/render/skin_tests.rs"]
mod skin_tests;
