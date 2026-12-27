use super::*;
use eframe::wgpu;
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

pub const MAX_PRIMS: usize = 384;
pub const MAX_MASKS: usize = 8;
pub const MAX_PTS: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg(test)]
pub struct Prim {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub r0: f32,
    pub r1: f32,
    pub k: f32,
}
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct LiquidStyle {
    pub color: [f32; 3],
    pub opacity: f32,
    pub gloss: f32,
    pub edge_dark: f32,
    pub blend: f32,
}
#[derive(Clone, Debug)]
pub struct MaskShape {
    pub pts: Vec<([f32; 2], bool)>,
    pub kind: u8,
    pub radius: f32,
    pub feather: f32,
    pub mode: u8,
    pub invert: bool,
    pub new_stack: bool,
}

pub struct Procs {
    pub g: Gpu,
    #[cfg(test)]
    liquid: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    pattern: wgpu::RenderPipeline,
    bgl_u: wgpu::BindGroupLayout,
    bgl_pat: wgpu::BindGroupLayout,
    samp: wgpu::Sampler,
}
static PROCS: OnceLock<Procs> = OnceLock::new();
pub fn init(g: &Gpu) {
    PROCS.get_or_init(|| Procs::new(g));
}
pub fn get() -> Option<&'static Procs> {
    PROCS.get()
}

pub fn target(g: &Gpu, w: u32, h: u32, format: wgpu::TextureFormat) -> GpuTex {
    let tex = g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    GpuTex { tex, view, w: w.max(1), h: h.max(1) }
}
pub fn rgba_target(g: &Gpu, w: u32, h: u32) -> GpuTex {
    target(g, w, h, wgpu::TextureFormat::Rgba8Unorm)
}
pub fn is_target(t: &GpuTex) -> bool {
    t.tex.usage().contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
}

fn f32b(out: &mut Vec<u8>, v: &[f32]) {
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
}
fn u32b(out: &mut Vec<u8>, v: &[u32]) {
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
}

impl Procs {
    fn new(g: &Gpu) -> Self {
        let d = &g.device;
        let ubuf = |vis| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let bgl_u =
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[ubuf(wgpu::ShaderStages::FRAGMENT)] });
        let bgl_pat = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                ubuf(wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let mk = |src: &str, bgl: &wgpu::BindGroupLayout, fmt: wgpu::TextureFormat| {
            let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.into()) });
            let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(bgl)],
                immediate_size: 0,
            });
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &sm,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        #[cfg(test)]
        let liquid = mk(include_str!("liquid.wgsl"), &bgl_u, wgpu::TextureFormat::Rgba8Unorm);
        let mask = mk(include_str!("mask.wgsl"), &bgl_u, wgpu::TextureFormat::R8Unorm);
        let pattern = mk(include_str!("pattern.wgsl"), &bgl_pat, wgpu::TextureFormat::Rgba8Unorm);
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            g: g.clone(),
            #[cfg(test)]
            liquid,
            mask,
            pattern,
            bgl_u,
            bgl_pat,
            samp,
        }
    }
    fn pass(&self, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, view: &wgpu::TextureView) {
        let mut enc = self.g.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        }
        self.g.queue.submit([enc.finish()]);
    }
    fn ubuf(&self, bytes: &[u8]) -> wgpu::Buffer {
        self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    }

    #[cfg(test)]
    pub fn render_liquid(&self, t: &GpuTex, prims: &[Prim], st: &LiquidStyle) {
        let n = prims.len().min(MAX_PRIMS);
        let mut b = Vec::with_capacity(48 + 768 * 16);
        f32b(&mut b, &[t.w as f32, t.h as f32]);
        u32b(&mut b, &[n as u32, 0]);
        f32b(&mut b, &[st.color[0], st.color[1], st.color[2], st.opacity]);
        f32b(&mut b, &[st.gloss, st.edge_dark, st.blend, 0.0]);
        for p in prims.iter().take(n) {
            f32b(&mut b, &[p.a[0], p.a[1], p.b[0], p.b[1], p.r0, p.r1, p.k, 0.0]);
        }
        b.resize(48 + 768 * 16, 0);
        let ub = self.ubuf(&b);
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_u,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }],
        });
        self.pass(&self.liquid, &bg, &t.view);
    }
    pub fn render_mask(&self, t: &GpuTex, shapes: &[MaskShape]) {
        let mut heads: Vec<[f32; 4]> = vec![];
        let mut heads2: Vec<[f32; 4]> = vec![];
        let mut pts: Vec<[f32; 4]> = vec![];
        for s in shapes.iter().take(MAX_MASKS) {
            if pts.len() + s.pts.len() > MAX_PTS {
                break;
            }
            heads.push([pts.len() as f32, s.pts.len() as f32, s.kind as f32, s.feather]);
            heads2.push([s.radius, s.mode as f32, s.invert as u32 as f32, s.new_stack as u32 as f32]);
            for (p, brk) in &s.pts {
                pts.push([p[0], p[1], *brk as u32 as f32, 0.0]);
            }
        }
        let n = heads.len();
        let mut b = Vec::with_capacity(16 + 8 * 32 + MAX_PTS * 16);
        f32b(&mut b, &[t.w as f32, t.h as f32]);
        u32b(&mut b, &[n as u32, 0]);
        heads.resize(MAX_MASKS, [0.0; 4]);
        heads2.resize(MAX_MASKS, [0.0; 4]);
        pts.resize(MAX_PTS, [0.0; 4]);
        for h in heads.iter().chain(heads2.iter()).chain(pts.iter()) {
            f32b(&mut b, h);
        }
        let ub = self.ubuf(&b);
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_u,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }],
        });
        self.pass(&self.mask, &bg, &t.view);
    }
    pub fn render_pattern(&self, t: &GpuTex, src: &GpuTex, scale: f32, rot_deg: f32, off: [f32; 2], tint: [f32; 3], opacity: f32) {
        let mut b = Vec::with_capacity(64);
        f32b(
            &mut b,
            &[
                t.w as f32,
                t.h as f32,
                src.w as f32,
                src.h as f32,
                scale,
                rot_deg.to_radians(),
                off[0],
                off[1],
                tint[0],
                tint[1],
                tint[2],
                opacity,
            ],
        );
        let ub = self.ubuf(&b);
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_pat,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&src.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.samp) },
            ],
        });
        self.pass(&self.pattern, &bg, &t.view);
    }
}
