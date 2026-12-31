//! The renderer of every 3D view outside Forge's own. It draws any scene that implements `Scene`, and knows nothing of
//! the module it is in.
use super::{camera::*, lines::*, view::ViewOpts};
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu, wgpu};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

const COLOR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MAX_LIGHTS: usize = 16;
mod cage;
mod custom;
mod frame;
pub mod material;
mod materials;
mod mips;
pub mod paint;
mod scene;
mod surfaces;
use cage::Overlay;
use frame::{Post, Target};
use material::{AlphaMode, Material};
use materials::{MatGpu, TexGpu};
pub use scene::*;
use surfaces::GpuMesh;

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

const BLIT_WGSL: &str = "@group(0) @binding(0) var t: texture_2d<f32>;\n@group(0) @binding(1) var s: sampler;\nstruct VO { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> };\n@vertex fn vs(@builtin(vertex_index) i: u32) -> VO { let x = f32((i << 1u) & 2u); let y = f32(i & 2u); var o: VO; o.p = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0); o.uv = vec2<f32>(x, y); return o; }\n@fragment fn fs(v: VO) -> @location(0) vec4<f32> { return vec4<f32>(textureSampleLevel(t, s, v.uv, 0.0).rgb, 1.0); }\n";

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

static WARNINGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub fn take_warnings() -> Vec<String> {
    WARNINGS.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default()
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
    packed: HashMap<u32, (u64, TexGpu)>,
    checker_mat: Option<MatGpu>,
    checker_on: bool,
    pano_mat: Option<MatGpu>,
    dummy_tex: wgpu::TextureView,
    textures: HashMap<u32, TexGpu>,
    mats: HashMap<u32, MatGpu>,
    default_mat: Option<MatGpu>,
    mats_valid: bool,
    mat_sig: u64,
    meshes: HashMap<u32, GpuMesh>,
    mesh_epoch: u32,
    overlays: HashMap<u32, Overlay>,
    bundle: Option<wgpu::RenderBundle>,
    bundle_key: (u64, u64, u32, u32, u32, bool, u64),
    inst_key: (u64, u64),
    shown_key: u64,
    pl_scene: wgpu::PipelineLayout,
    x: custom::Ext,
    world: Vec<Mat4>,
    vis: Vec<bool>,
    lights: Vec<([f32; 4], [f32; 4], [f32; 4])>,
    help_key: Option<(u64, u64, u64, bool)>,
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
    skin_key: ((u64, u64), u32),
    skin_warned: HashSet<u32>,
    frame_keys: Vec<u64>,
}
#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub mesh_rebuilds: u32,
    pub bundle_rebuilds: u32,
    pub draw_groups: u32,
    pub tris: u64,
}

pub fn hash64(h: &mut u64, v: u64) {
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
        let x = custom::Ext::new(g, &bgl0);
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
            meshes: HashMap::new(),
            mesh_epoch: 0,
            overlays: HashMap::new(),
            bundle: None,
            bundle_key: (0, 0, 0, 0, 0, false, 0),
            inst_key: (0, 0),
            shown_key: 0,
            pl_scene: pl_scene.clone(),
            x,
            world: vec![],
            vis: vec![],
            lights: vec![],
            slot: 0,
            slots: vec![],
            help_key: None,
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
            skin_key: ((0, 0), 0),
            skin_warned: HashSet::new(),
        };
        r.default_mat = Some(r.make_mat(&Material { color: [0.82, 0.8, 0.76], ..Material::new(0, None) }, None));
        r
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
    #[cfg(test)]
    pub fn target_texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|t| &t.resolve)
    }

    #[cfg(test)]
    pub fn read_viewport(&self) -> Option<(u32, u32, Vec<u8>)> {
        let t = self.target.as_ref()?;
        let (w, h) = (t.w, t.h);
        Some((w, h, self.g.read_texture(&t.resolve, (w, h), 4)))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/render/skin_tests.rs"]
mod skin_tests;
