use super::def::ShaderDef;
use super::{
    geom,
    wgsl::{self, Alpha, Wgsl},
};
use crate::{
    gpu::{Gpu, GpuTex},
    tabs::SharedTex,
};
use eframe::{egui, egui_wgpu, wgpu};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const COLOR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const CLEAR: [f64; 3] = [0x14 as f64 / 255.0, 0x11 as f64 / 255.0, 0x0e as f64 / 255.0];
const FOG_COLOR: [f32; 3] = [0x3a as f32 / 255.0, 0x31 as f32 / 255.0, 0x28 as f32 / 255.0];
const FOG_NEAR: f32 = 2.5;
const FOG_FAR: f32 = 8.0;

fn look_at(eye: Vec3) -> Mat4 {
    let f = (-eye).normalize();
    let s = f.cross(Vec3::Y).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        glam::Vec4::new(s.x, u.x, -f.x, 0.0),
        glam::Vec4::new(s.y, u.y, -f.y, 0.0),
        glam::Vec4::new(s.z, u.z, -f.z, 0.0),
        glam::Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}
fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov / 2.0).tan();
    Mat4::from_cols(
        glam::Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, f, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, far / (near - far), -1.0),
        glam::Vec4::new(0.0, 0.0, near * far / (near - far), 0.0),
    )
}

pub struct View {
    pub shape: usize,
    pub fog: bool,
    pub vcdemo: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub angle: f32,
    pub time: f32,
    pub size: (u32, u32),
}

struct GpuMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    n: u32,
}
struct Target {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    size: (u32, u32),
    id: egui::TextureId,
}
struct Pipe {
    key: String,
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    floats: usize,
    bg: Option<wgpu::BindGroup>,
}

pub struct Preview {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    meshes: Vec<GpuMesh>,
    floor: GpuMesh,
    bgl: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    samp: wgpu::Sampler,
    floor_pipe: wgpu::RenderPipeline,
    floor_ubuf: wgpu::Buffer,
    floor_bg: wgpu::BindGroup,
    pipe: Option<Pipe>,
    target: Option<Target>,
    tex: GpuTex,
    tex_key: Option<(u32, u32)>,
    checker: GpuTex,
    pub builds: u32,
}

const FLOOR_WGSL: &str = "
struct FB { proj: mat4x4<f32>, mv: mat4x4<f32>, color: vec4<f32>, fogc: vec4<f32>, fogp: vec4<f32> };
@group(0) @binding(0) var<uniform> F: FB;
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) d: f32 };
@vertex fn vs(@location(0) p: vec3<f32>) -> VOut { let mv4 = F.mv * vec4<f32>(p, 1.0); var o: VOut; o.clip = F.proj * mv4; o.d = -mv4.z; return o; }
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
  var rgb = F.color.rgb;
  if (F.fogc.w > 0.5) { rgb = mix(rgb, F.fogc.rgb, smoothstep(F.fogp.x, F.fogp.y, i.d)); }
  return vec4<f32>(rgb, 1.0);
}";

fn vbuf_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];
    wgpu::VertexBufferLayout { array_stride: (geom::STRIDE * 4) as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &A }
}
fn checker_px() -> Vec<u8> {
    let mut px = vec![255u8; 32 * 32 * 4];
    for j in 0..32 {
        for i in 0..32 {
            let c: [u8; 3] = if ((i / 4) + (j / 4)) & 1 == 1 { [0xc9, 0xb9, 0x8f] } else { [0x6a, 0x5a, 0x46] };
            let o = (j * 32 + i) * 4;
            px[o..o + 3].copy_from_slice(&c);
        }
    }
    px
}
fn upload(g: &Gpu, m: &geom::Mesh) -> GpuMesh {
    GpuMesh {
        vb: g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sl-vb"),
            contents: bytemuck::cast_slice(&m.verts),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        ib: g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sl-ib"),
            contents: bytemuck::cast_slice(&m.idx),
            usage: wgpu::BufferUsages::INDEX,
        }),
        n: m.idx.len() as u32,
    }
}
fn depth_state(write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FMT,
        depth_write_enabled: Some(write),
        depth_compare: Some(wgpu::CompareFunction::Less),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

impl Preview {
    pub fn new(g: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let d = &g.device;
        let entry = |binding, ty, vis| wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sl-bgl"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    wgpu::ShaderStages::FRAGMENT,
                ),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let layout =
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let meshes = [geom::sphere(), geom::cube(), geom::plane(), geom::torus_knot()].iter().map(|m| upload(g, m)).collect();
        let floor = upload(g, &geom::grid_plane(40.0, 1));
        let fbgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(
                0,
                wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                wgpu::ShaderStages::VERTEX_FRAGMENT,
            )],
        });
        let fl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&fbgl)],
            immediate_size: 0,
        });
        let fm = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sl-floor"),
            source: wgpu::ShaderSource::Wgsl(FLOOR_WGSL.into()),
        });
        let floor_pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sl-floor"),
            layout: Some(&fl),
            vertex: wgpu::VertexState {
                module: &fm,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vbuf_layout())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(depth_state(true)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fm,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FMT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let floor_ubuf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sl-floor-u"),
            size: 17 * 4 * 4,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let floor_bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &fbgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: floor_ubuf.as_entire_binding() }],
        });
        let checker = GpuTex::rgba8(g, 32, 32, &checker_px());
        let tex = GpuTex::rgba8(g, 1, 1, &[255; 4]);
        Self {
            gpu: g.clone(),
            rs: rs.clone(),
            meshes,
            floor,
            bgl,
            layout,
            samp,
            floor_pipe,
            floor_ubuf,
            floor_bg,
            pipe: None,
            target: None,
            tex,
            tex_key: None,
            checker,
            builds: 0,
        }
    }

    fn build_pipe(&mut self, w: &Wgsl) {
        let d = &self.gpu.device;
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sl-stack"),
            source: wgpu::ShaderSource::Wgsl(w.src.as_str().into()),
        });
        let blend = match w.alpha {
            Alpha::Blend => Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            Alpha::Add => Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            _ => None,
        };
        let transparent = matches!(w.alpha, Alpha::Blend | Alpha::Add);
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sl-stack"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vbuf_layout())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: if w.cull_none { None } else { Some(wgpu::Face::Back) }, ..Default::default() },
            depth_stencil: Some(depth_state(!transparent)),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: COLOR_FMT, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let floats = w.floats();
        let ubuf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sl-u"),
            size: (floats * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.pipe = Some(Pipe { key: w.key(), pipe, ubuf, floats, bg: None });
        self.builds += 1;
    }

    fn ensure_target(&mut self, size: (u32, u32)) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let d = &self.gpu.device;
        let ext = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
        let color = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("sl-color"),
            size: ext,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("sl-depth"),
            size: ext,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let mut r = self.rs.renderer.write();
        if let Some(t) = self.target.take() {
            r.free_texture(&t.id);
        }
        let id = r.register_native_texture(d, &color_view, wgpu::FilterMode::Linear);
        self.target = Some(Target { color, color_view, depth_view, size, id });
    }

    pub fn render(&mut self, def: &ShaderDef, v: &View, tex: Option<&SharedTex>) -> egui::TextureId {
        let size = (v.size.0.clamp(16, 4096), v.size.1.clamp(16, 4096));
        self.ensure_target(size);
        let w = wgsl::build_wgsl(def);
        let key_changed = self.pipe.as_ref().is_none_or(|p| p.key != w.key());
        if key_changed {
            self.build_pipe(&w);
        }
        let want = tex.map(|t| (t.id, t.rev));
        let mut tex_changed = false;
        if want != self.tex_key || (want.is_none() && self.tex_key.is_none() && false) {
            if let Some(t) = tex {
                self.tex = GpuTex::rgba8(&self.gpu, t.w.max(1), t.h.max(1), &t.rgba);
            }
            self.tex_key = want;
            tex_changed = true;
        }
        let pipe = self.pipe.as_mut().unwrap();
        if key_changed || tex_changed || pipe.bg.is_none() {
            let view = if want.is_some() { &self.tex.view } else { &self.checker.view };
            pipe.bg = Some(self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: pipe.ubuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.samp) },
                ],
            }));
        }
        let aspect = size.0 as f32 / size.1 as f32;
        let dist = v.dist * (1.0 / aspect).max(1.0);
        let eye = Vec3::new(v.yaw.sin() * v.pitch.cos() * dist, v.pitch.sin() * dist, v.yaw.cos() * v.pitch.cos() * dist);
        let view = look_at(eye);
        let proj = perspective(45f32.to_radians(), aspect, 0.1, 50.0);
        let model = Mat4::from_rotation_y(v.angle);
        let mut u = vec![0f32; pipe.floats];
        u[0..16].copy_from_slice(&proj.to_cols_array());
        u[16..32].copy_from_slice(&(view * model).to_cols_array());
        u[32..48].copy_from_slice(&model.to_cols_array());
        u[48..52].copy_from_slice(&[1.0; 4]);
        u[52..56].copy_from_slice(&[FOG_COLOR[0], FOG_COLOR[1], FOG_COLOR[2], if v.fog { 1.0 } else { 0.0 }]);
        u[56..60].copy_from_slice(&[v.time, FOG_NEAR, FOG_FAR, if v.vcdemo { 1.0 } else { 0.0 }]);
        w.write_params(&mut u);
        self.gpu.queue.write_buffer(&pipe.ubuf, 0, bytemuck::cast_slice(&u));
        let mut fu = [0f32; 17 * 4];
        fu[0..16].copy_from_slice(&proj.to_cols_array());
        fu[16..32].copy_from_slice(&(view * Mat4::from_translation(Vec3::new(0.0, -1.3, 0.0))).to_cols_array());
        fu[32..36].copy_from_slice(&[0x24 as f32 / 255.0, 0x1e as f32 / 255.0, 0x18 as f32 / 255.0, 1.0]);
        fu[36..40].copy_from_slice(&[FOG_COLOR[0], FOG_COLOR[1], FOG_COLOR[2], if v.fog { 1.0 } else { 0.0 }]);
        fu[40..44].copy_from_slice(&[FOG_NEAR, FOG_FAR, 0.0, 0.0]);
        self.gpu.queue.write_buffer(&self.floor_ubuf, 0, bytemuck::cast_slice(&fu));

        let t = self.target.as_ref().unwrap();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sl-frame") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sl-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: CLEAR[0], g: CLEAR[1], b: CLEAR[2], a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.floor_pipe);
            pass.set_bind_group(0, &self.floor_bg, &[]);
            pass.set_vertex_buffer(0, self.floor.vb.slice(..));
            pass.set_index_buffer(self.floor.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.floor.n, 0, 0..1);
            let m = &self.meshes[v.shape.min(self.meshes.len() - 1)];
            pass.set_pipeline(&pipe.pipe);
            pass.set_bind_group(0, pipe.bg.as_ref(), &[]);
            pass.set_vertex_buffer(0, m.vb.slice(..));
            pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.n, 0, 0..1);
        }
        self.gpu.queue.submit([enc.finish()]);
        let _ = &t.color;
        t.id
    }
}
