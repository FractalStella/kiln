use super::*;
use crate::gfx::scene3d::emesh::EdgeTable;
use crate::gfx::scene3d::modelpaint::{Dab, PaintCanvas, PaintPipe};
use crate::gfx::shaderdef::{self as shaders, ShaderDef, WgslAlpha};
use crate::texgen::anim as tanim;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) struct Custom {
    pub src: String,
    pub alpha: u8,
    pub cull_none: bool,
}
pub(super) struct DynU {
    pub kind: u8,
    pub tint: [f32; 4],
}
struct OlBuf {
    _edges: wgpu::Buffer,
    _u: wgpu::Buffer,
    bg: wgpu::BindGroup,
    n: u32,
}

pub(super) struct Ext {
    pub t0: Instant,
    pub animating: bool,
    pub mat_gen: u64,
    shader_ver: u64,
    shader_list: Arc<Vec<ShaderDef>>,
    anim_poll: Instant,
    anim_sigs: HashMap<u32, String>,
    anim_graphs: HashMap<u32, Arc<tanim::Graph>>,
    anim_ver: u64,
    pub custom_pipes: HashMap<(String, u8, bool, u32), wgpu::RenderPipeline>,
    paint_pipe: PaintPipe,
    paint: Option<PaintCanvas>,
    bgl_ol: wgpu::BindGroupLayout,
    ol_pipe: [wgpu::RenderPipeline; 2],
    ol: Option<OlBuf>,
    ol_key: (u64, u64, u64),
    bgl_flag: wgpu::BindGroupLayout,
    ob_pre: wgpu::RenderPipeline,
    ob_flag: [wgpu::RenderPipeline; 2],
}

pub fn transform_shader(src: &str) -> String {
    let mut s = src.replace("@group(0) @binding(0) var<uniform> U: UBlock;\n@group(0) @binding(1) var t_map: texture_2d<f32>;\n@group(0) @binding(2) var t_samp: sampler;",
        "@group(1) @binding(0) var<uniform> UM: UBlock;\n@group(1) @binding(1) var t_map: texture_2d<f32>;\nvar<private> U: UBlock;");
    s = s.replace("t_samp", "samp");
    s = s.replace("struct VIn { ", "struct VIn { @builtin(instance_index) ii: u32, ");
    s = s.replace(
        "fn vs(v: VIn) -> VOut {\n",
        "fn vs(v: VIn) -> VOut {\n  U = UM; let mdl = insts[v.ii].model; U.model = mdl; U.mv = g.view * mdl; U.proj = g.proj;\n",
    );
    s = s.replace(
        "fn fs(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {\n",
        "fn fs(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {\n  U = UM;\n",
    );
    s.replace("  return vec4<f32>(rgb, ", "  return vec4<f32>(srgb_enc(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0))), ")
}
pub fn anim_scene_src(eval: &str) -> String {
    let scene = include_str!("../shaders/scene.wgsl");
    let head = "struct Outs { offx: f32, offy: f32, scale: f32, rotate: f32, bright: f32, glow: f32, alpha: f32, frame: f32 };\nfn k_hash(v: f32) -> f32 { return fract(sin(v * 127.1) * 43758.5453); }\nfn k_noise(x: f32) -> f32 { let i = floor(x); var f = fract(x); f = f * f * (3.0 - 2.0 * f); return mix(k_hash(i), k_hash(i + 1.0), f); }\n";
    let eval = eval.replace("A.p[", "mat.p[");
    let sample = "let ao = eval_graph(mat.tm.x); var auv = uv;
  if (mat.fb.x * mat.fb.y > 1.0) { let n = mat.fb.x * mat.fb.y; let f = floor(ao.frame); let fi = f - n * floor(f / n); let cell = vec2<f32>(fi - mat.fb.x * floor(fi / mat.fb.x), floor(fi / mat.fb.x)); let fq = uv - floor(uv); auv = (fq + cell) / vec2<f32>(mat.fb.x, mat.fb.y); }
  else { let ang = ao.rotate * 6.28318530718; let sc = max(ao.scale, 0.0001); let q = (uv - vec2<f32>(0.5)) / sc; auv = vec2<f32>(cos(ang) * q.x - sin(ang) * q.y, sin(ang) * q.x + cos(ang) * q.y) + vec2<f32>(0.5) + vec2<f32>(ao.offx, ao.offy); }
  var t = textureSample(tex, samp, auv); t = vec4<f32>(t.rgb * ao.bright + mat.glow.rgb * ao.glow, t.a * clamp(ao.alpha, 0.0, 1.0));";
    let s = scene
        .replace("maps: vec4<f32> };", "maps: vec4<f32>, tm: vec4<f32>, fb: vec4<f32>, glow: vec4<f32>, p: array<vec4<f32>, 64> };")
        .replace("let t = textureSample(tex, samp, uv);", sample);
    format!("{head}{eval}\n{s}")
}

fn blend_for(alpha: u8) -> Option<wgpu::BlendState> {
    match alpha {
        2 => Some(wgpu::BlendState {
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
        }),
        3 => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        _ => None,
    }
}

impl Ext {
    pub(super) fn new(g: &Gpu, bgl0: &wgpu::BindGroupLayout) -> Self {
        let d = &g.device;
        let common = include_str!("../shaders/common.wgsl");
        let sm = |name: &str, src: &str| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(format!("{common}\n{src}").into()),
            })
        };
        let pl = |bgls: &[&wgpu::BindGroupLayout]| {
            let v: Vec<Option<&wgpu::BindGroupLayout>> = bgls.iter().map(|b| Some(*b)).collect();
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &v, immediate_size: 0 })
        };
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let bgl_ol = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ol"),
            entries: &[
                bgl_entry(0, wgpu::ShaderStages::VERTEX, buf_ty(wgpu::BufferBindingType::Uniform)),
                bgl_entry(1, wgpu::ShaderStages::VERTEX, buf_ty(ro)),
            ],
        });
        let bgl_flag = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("flag"),
            entries: &[bgl_entry(0, wgpu::ShaderStages::FRAGMENT, buf_ty(wgpu::BufferBindingType::Storage { read_only: false }))],
        });
        let m_ol = sm("outline", include_str!("../shaders/outline.wgsl"));
        let m_ob = sm("objpick", include_str!("../shaders/objpick.wgsl"));
        let pl_ol = pl(&[bgl0, &bgl_ol]);
        let alpha_blend = blend_for(2);
        let ol_pipe = [1u32, 4].map(|samples| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("outline"),
                layout: Some(&pl_ol),
                vertex: wgpu::VertexState {
                    module: &m_ol,
                    entry_point: Some("vs_ol"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &m_ol,
                    entry_point: Some("fs_ol"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: COLOR_FMT, blend: alpha_blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        let pl_ob = pl(&[bgl0, &bgl_flag]);
        let vattr = wgpu::vertex_attr_array![0 => Float32x3];
        let ob = |frag: &str, write: bool, cmp: wgpu::CompareFunction| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("objpick"),
                layout: Some(&pl_ob),
                vertex: wgpu::VertexState {
                    module: &m_ob,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 44,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &vattr,
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(cmp),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &m_ob,
                    entry_point: Some(frag),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let ob_pre = ob("fs_pre", true, wgpu::CompareFunction::Less);
        let ob_flag = [ob("fs_flag", false, wgpu::CompareFunction::LessEqual), ob("fs_flag", false, wgpu::CompareFunction::Always)];
        Ext {
            t0: Instant::now(),
            animating: false,
            mat_gen: 0,
            shader_ver: u64::MAX,
            shader_list: Arc::new(vec![]),
            anim_poll: Instant::now() - Duration::from_secs(5),
            anim_sigs: HashMap::new(),
            anim_graphs: HashMap::new(),
            anim_ver: 0,
            custom_pipes: HashMap::new(),
            paint_pipe: PaintPipe::new(g),
            paint: None,
            bgl_ol,
            ol_pipe,
            ol: None,
            ol_key: (0, 0, 0),
            bgl_flag,
            ob_pre,
            ob_flag,
        }
    }
}

impl Renderer {
    pub(super) fn refresh_sources(&mut self, scene: &BuildScene) -> u64 {
        let (ver, list) = shaders::published_shaders();
        if ver != self.x.shader_ver {
            self.x.shader_ver = ver;
            self.x.shader_list = list;
        }
        if self.x.anim_poll.elapsed() > Duration::from_millis(500) {
            self.x.anim_poll = Instant::now();
            let mut seen = HashSet::new();
            for m in &scene.materials {
                let Some(t) = m.tex else { continue };
                if !seen.insert(t) {
                    continue;
                }
                match tanim::store_get(t) {
                    Some(gr) => {
                        let sig = serde_json::to_string(&gr).unwrap_or_default();
                        if self.x.anim_sigs.get(&t) != Some(&sig) {
                            self.x.anim_sigs.insert(t, sig);
                            self.x.anim_graphs.insert(t, Arc::new(gr));
                            self.x.anim_ver += 1;
                        }
                    }
                    None => {
                        if self.x.anim_sigs.remove(&t).is_some() {
                            self.x.anim_graphs.remove(&t);
                            self.x.anim_ver += 1;
                        }
                    }
                }
            }
        }
        self.x.shader_ver.wrapping_mul(0x9e3779b97f4a7c15) ^ self.x.anim_ver.wrapping_mul(0xc2b2ae3d27d4eb4f)
    }

    pub(super) fn make_custom_mat(&mut self, m: &Material, tex: Option<&TexGpu>) -> Option<MatGpu> {
        let view = tex.map(|t| t.view.clone()).unwrap_or_else(|| self.dummy_tex.clone());
        let d = &self.g.device;
        let bump = m.normal_map().and_then(|t| self.textures.get(&t)).map(|t| t.view.clone());
        let strength = if bump.is_some() { m.normal_strength().max(0.0) } else { 0.0 };
        let bump = bump.unwrap_or_else(|| self.dummy_tex.clone());
        let mk = |data: &[f32]| -> (wgpu::Buffer, wgpu::BindGroup) {
            let mut bytes: Vec<u8> = bytemuck::cast_slice(data).to_vec();
            while bytes.len() % 16 != 0 {
                bytes.push(0);
            }
            let ubuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("custom mat"),
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("custom matbg"),
                layout: &self.bgl_mat,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&bump) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.dummy_tex) },
                ],
            });
            (ubuf, bg)
        };
        if let Some(def) = m.shader_id.as_ref().and_then(|sid| self.x.shader_list.iter().find(|s| &s.id == sid)) {
            let w = shaders::build_wgsl(def);
            let mut data = vec![0f32; w.floats()];
            w.write_params(&mut data);
            let c = lin3(m.color);
            data[48..52].copy_from_slice(&[c[0], c[1], c[2], 1.0]);
            let (ubuf, bg) = mk(&data);
            let alpha = match w.alpha {
                WgslAlpha::Opaque => 0,
                WgslAlpha::Cutout => 1,
                WgslAlpha::Blend => 2,
                WgslAlpha::Add => 3,
            };
            return Some(MatGpu {
                ubuf,
                bg,
                alpha: if alpha >= 2 { AlphaMode::Blend } else { AlphaMode::Opaque },
                double: w.cull_none,
                custom: Some(Custom { src: transform_shader(&w.src), alpha, cull_none: w.cull_none }),
                dynu: Some(DynU { kind: 1, tint: [c[0], c[1], c[2], 1.0] }),
            });
        }
        if let Some(gr) = m.tex.and_then(|t| self.x.anim_graphs.get(&t)).cloned() {
            if let Some((eval, params)) = gr.compile() {
                let (c, e) = (lin3(m.color), lin3(m.emissive));
                let glow = lin3([gr.glow[0] as f32 / 255.0, gr.glow[1] as f32 / 255.0, gr.glow[2] as f32 / 255.0]);
                let mut data = vec![0f32; 36 + 256];
                data[0..4].copy_from_slice(&[c[0], c[1], c[2], m.cutoff]);
                data[4..8].copy_from_slice(&[
                    e[0] * m.emissive_strength,
                    e[1] * m.emissive_strength,
                    e[2] * m.emissive_strength,
                    match m.alpha {
                        AlphaMode::Opaque => 0.0,
                        AlphaMode::Cutout => 1.0,
                        AlphaMode::Blend => 2.0,
                    },
                ]);
                data[8..12].copy_from_slice(&[m.unlit as u32 as f32, strength, m.roughness, m.metallic]);
                let shine = lin3(m.coat.specular_tint);
                data[12..16].copy_from_slice(&[m.coat.clearcoat, m.coat.clearcoat_rough, m.coat.transmission, m.coat.ior]);
                data[16..20].copy_from_slice(&[shine[0], shine[1], shine[2], m.coat.specular]);
                data[28..32].copy_from_slice(&[gr.cols.max(1) as f32, gr.rows.max(1) as f32, 0.0, 0.0]);
                data[32..36].copy_from_slice(&[glow[0], glow[1], glow[2], 0.0]);
                for (i, p) in params.iter().take(256).enumerate() {
                    data[36 + i] = *p;
                }
                let (ubuf, bg) = mk(&data);
                return Some(MatGpu {
                    ubuf,
                    bg,
                    alpha: m.alpha,
                    double: m.double_sided,
                    custom: Some(Custom {
                        src: anim_scene_src(&eval),
                        alpha: match m.alpha {
                            AlphaMode::Opaque => 0,
                            AlphaMode::Cutout => 1,
                            AlphaMode::Blend => 2,
                        },
                        cull_none: m.double_sided,
                    }),
                    dynu: Some(DynU { kind: 2, tint: [0.0; 4] }),
                });
            }
        }
        None
    }

    pub(super) fn ensure_custom_pipes(&mut self, msaa: u32) {
        let keys: Vec<(String, u8, bool)> =
            self.mats.values().filter_map(|m| m.custom.as_ref().map(|c| (c.src.clone(), c.alpha, c.cull_none))).collect();
        for (src, alpha, cull_none) in keys {
            let key = (src, alpha, cull_none, msaa);
            if self.x.custom_pipes.contains_key(&key) {
                continue;
            }
            let d = &self.g.device;
            let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("custom material"),
                source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", include_str!("../shaders/common.wgsl"), key.0).into()),
            });
            let vattr = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];
            let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("custom material"),
                layout: Some(&self.pl_scene),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 44,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &vattr,
                    })],
                },
                primitive: wgpu::PrimitiveState { cull_mode: if cull_none { None } else { Some(wgpu::Face::Back) }, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FMT,
                    depth_write_enabled: Some(alpha < 2),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: msaa, mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FMT,
                        blend: blend_for(alpha),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            self.x.custom_pipes.insert(key, pipe);
        }
        if self.x.custom_pipes.len() > 64 {
            let live: HashSet<(String, u8, bool)> =
                self.mats.values().filter_map(|m| m.custom.as_ref().map(|c| (c.src.clone(), c.alpha, c.cull_none))).collect();
            self.x.custom_pipes.retain(|k, _| live.contains(&(k.0.clone(), k.1, k.2)));
        }
    }

    pub(super) fn update_dyn(&self, env: &Env, game: bool) {
        let t = self.x.t0.elapsed().as_secs_f32();
        let fc = lin3(env.fog.color);
        for m in self.mats.values() {
            let Some(d) = &m.dynu else { continue };
            if d.kind == 1 {
                let v = [
                    d.tint[0],
                    d.tint[1],
                    d.tint[2],
                    d.tint[3],
                    fc[0],
                    fc[1],
                    fc[2],
                    (game && env.fog.on) as u32 as f32,
                    t,
                    env.fog.near,
                    env.fog.far,
                    1.0,
                ];
                self.g.queue.write_buffer(&m.ubuf, 192, bytemuck::cast_slice(&v));
            } else {
                self.g.queue.write_buffer(&m.ubuf, 96, bytemuck::cast_slice(&[t, 0.0, 0.0, 0.0]));
            }
        }
    }

    pub(super) fn update_outlines(&mut self, scene: &BuildScene, sel: &Sel) {
        let key = (sel.rev, scene.sgen, (sel.mode == Mode::Object) as u64);
        if self.x.ol_key == key {
            return;
        }
        self.x.ol_key = key;
        if sel.mode != Mode::Object || sel.objs.is_empty() {
            self.x.ol = None;
            return;
        }
        let active = sel.active().and_then(|i| scene.idx(i)).unwrap_or(usize::MAX);
        let idxs: Vec<usize> = sel
            .objs
            .iter()
            .filter_map(|id| scene.idx(*id))
            .filter(|&i| scene.objects[i].is_mesh() && !scene.objects[i].mesh.faces.is_empty() && self.vis.get(i).copied().unwrap_or(false))
            .collect();
        let chunks: Vec<Vec<[f32; 4]>> = idxs
            .par_iter()
            .map(|&i| {
                let d = crate::gfx::scene3d::modifiers::shown(&scene.objects[i], false, false);
                let m = &*d.mesh;
                let et = EdgeTable::build(m);
                let mut v = Vec::with_capacity(et.edges.len() * 2);
                for e in &et.edges {
                    let (a, b) = (m.verts[e.0 as usize], m.verts[e.1 as usize]);
                    v.push([a[0], a[1], a[2], f32::from_bits(i as u32)]);
                    v.push([b[0], b[1], b[2], 0.0]);
                }
                v
            })
            .collect();
        let mut all: Vec<[f32; 4]> = Vec::with_capacity(chunks.iter().map(|c| c.len()).sum());
        for c in chunks {
            all.extend(c);
        }
        let n = (all.len() / 2).min(4_000_000);
        all.truncate(n * 2);
        if n == 0 {
            self.x.ol = None;
            return;
        }
        let d = &self.g.device;
        let edges = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("outline edges"),
            contents: bytemuck::cast_slice(&all),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let mut raw = [0u32; 8];
        raw[..4].copy_from_slice(&[1.6f32.to_bits(), (-0.0004f32).to_bits(), 0, 0]);
        raw[4] = active as u32;
        let u = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("outline u"),
            contents: bytemuck::cast_slice(&raw),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("olbg"),
            layout: &self.x.bgl_ol,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: edges.as_entire_binding() },
            ],
        });
        self.x.ol = Some(OlBuf { _edges: edges, _u: u, bg, n: n as u32 });
    }
    pub(super) fn draw_outlines(&self, pass: &mut wgpu::RenderPass<'_>, pi: usize) {
        if let Some(o) = &self.x.ol {
            pass.set_pipeline(&self.x.ol_pipe[pi]);
            pass.set_bind_group(1, &o.bg, &[]);
            pass.draw(0..6, 0..o.n);
        }
    }
    pub fn outline_edges(&self) -> u32 {
        self.x.ol.as_ref().map(|o| o.n).unwrap_or(0)
    }
    pub fn animating(&self) -> bool {
        self.x.animating
    }

    pub(super) fn ensure_id_tex(&mut self, w: u32, h: u32) {
        if self.id_tex.as_ref().map(|t| t.3 == w && t.4 == h).unwrap_or(false) {
            return;
        }
        let d = &self.g.device;
        let mk = |fmt, usage| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some("id"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage,
                view_formats: &[],
            })
        };
        let c = mk(wgpu::TextureFormat::R32Uint, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let dp = mk(DEPTH_FMT, wgpu::TextureUsages::RENDER_ATTACHMENT);
        self.id_tex = Some((c.clone(), c.create_view(&Default::default()), dp.create_view(&Default::default()), w, h));
    }

    pub fn box_select_objects(&mut self, scene: &BuildScene, cam: &Cam, px: (u32, u32), rect_px: [f32; 4], xray: bool) -> Vec<bool> {
        let n = scene.objects.len();
        if n == 0 {
            return vec![];
        }
        let (w, h) = (px.0.max(8), px.1.max(8));
        self.ensure_id_tex(w, h);
        let (x0, y0) = (
            rect_px[0].min(rect_px[2]).floor().clamp(0.0, w as f32 - 1.0) as u32,
            rect_px[1].min(rect_px[3]).floor().clamp(0.0, h as f32 - 1.0) as u32,
        );
        let (x1, y1) = (
            (rect_px[0].max(rect_px[2]).ceil().clamp(1.0, w as f32) as u32).max(x0 + 1),
            (rect_px[1].max(rect_px[3]).ceil().clamp(1.0, h as f32) as u32).max(y0 + 1),
        );
        let d = &self.g.device;
        let vp = cam.view_proj(w as f32 / h as f32);
        let mut gl: Globals = bytemuck::Zeroable::zeroed();
        gl.view_proj = vp.to_cols_array();
        gl.inv_view_proj = vp.inverse().to_cols_array();
        gl.screen = [w as f32, h as f32, 1.0, 1.0];
        let gbuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("objg"),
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
        let flags = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("objflags"),
            contents: &vec![0u8; n * 4],
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let g1 = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.x.bgl_flag,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: flags.as_entire_binding() }],
        });
        let rb = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let (_, cv, dv, _, _) = self.id_tex.as_ref().unwrap();
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("objpick"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: cv,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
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
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.set_bind_group(0, &g0, &[]);
            pass.set_bind_group(1, &g1, &[]);
            let draw_all = |pass: &mut wgpu::RenderPass| {
                for (i, o) in scene.objects.iter().enumerate() {
                    if !o.is_mesh() || !self.vis.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    let Some(gm) = self.meshes.get(&o.id) else { continue };
                    let Some(vb) = &gm.vb else { continue };
                    let total: u32 = gm.groups.iter().map(|g| g.count).sum();
                    if total == 0 {
                        continue;
                    }
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.draw(0..total, i as u32..i as u32 + 1);
                }
            };
            if !xray {
                pass.set_pipeline(&self.x.ob_pre);
                draw_all(&mut pass);
            }
            pass.set_pipeline(&self.x.ob_flag[xray as usize]);
            draw_all(&mut pass);
        }
        enc.copy_buffer_to_buffer(&flags, 0, &rb, 0, (n * 4) as u64);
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

    pub fn paint_begin(&mut self, t: &crate::modules::SharedTex) {
        let c = PaintCanvas::new(&self.g, t);
        self.textures.insert(t.id, TexGpu { rev: t.rev, w: t.w, h: t.h, view: c.view.clone() });
        self.x.paint = Some(c);
        self.mats_valid = false;
    }
    pub fn paint_blend(&mut self, mode: u32) {
        if let Some(c) = &mut self.x.paint {
            c.blend = mode;
        }
    }
    pub fn painting_tex(&self) -> Option<u32> {
        self.x.paint.as_ref().map(|c| c.tex_id)
    }
    pub fn paint_apply(&mut self, dabs: &[Dab], rgb: [f32; 3], erase: bool) {
        if let Some(c) = &mut self.x.paint {
            c.apply(&self.g, &self.x.paint_pipe, dabs, rgb, erase);
        }
    }
    pub fn paint_end(&mut self) -> Option<(u32, u32, u32, Vec<u8>)> {
        let c = self.x.paint.take()?;
        let px = c.read_back(&self.g);
        Some((c.tex_id, c.w, c.h, px))
    }
    #[cfg(test)]
    pub fn paint_dabs_applied(&self) -> u64 {
        self.x.paint.as_ref().map(|c| c.dabs_applied).unwrap_or(0)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/scene3d/render/ext/tests.rs"]
mod tests;
