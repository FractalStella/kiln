use super::{anim::Graph, defs};
use crate::gpu::{Gpu, GpuTex};
use eframe::wgpu::{self, util::DeviceExt};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

pub const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct LabTex {
    pub tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub w: u32,
    pub h: u32,
}
impl LabTex {
    pub fn new(g: &Gpu, w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let tex = g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lab"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        Self { tex, view, w, h }
    }
    pub fn from_rgba(g: &Gpu, w: u32, h: u32, rgba: &[u8]) -> Self {
        let t = Self::new(g, w, h);
        g.queue.write_texture(
            t.tex.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        t
    }
    pub fn upload(&self, g: &Gpu, rgba: &[u8]) {
        g.queue.write_texture(
            self.tex.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.w * 4), rows_per_image: Some(self.h) },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
    }
    pub fn upload_rect(&self, g: &Gpu, rgba: &[u8], x: u32, y: u32, w: u32, h: u32) {
        let (w, h) = (w.min(self.w.saturating_sub(x)), h.min(self.h.saturating_sub(y)));
        if w == 0 || h == 0 {
            return;
        }
        let off = ((y * self.w + x) * 4) as usize;
        g.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[off..],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    pub fn read(&self, g: &Gpu) -> Vec<u8> {
        g.read_tex(&GpuTex { tex: self.tex.clone(), view: self.view.clone(), w: self.w, h: self.h }, 4)
    }
}

struct Pipe {
    pipe: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GenU {
    ids: [u32; 4],
    f: [f32; 4],
    p: [f32; 24],
    c: [f32; 20],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FiltU {
    ids: [u32; 4],
    dst: [u32; 4],
    p: [f32; 12],
    c: [f32; 12],
    pal: [f32; 128],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct AnimU {
    rect: [f32; 4],
    src: [f32; 4],
    cfg: [f32; 4],
    fb: [f32; 4],
    glow: [f32; 4],
    p: [f32; 256],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Gen,
    Pat,
}
#[derive(Clone, Copy)]
pub struct AnimDraw {
    pub rect: [f32; 4],
    pub reps: f32,
    pub t: f32,
    pub layout: u32,
    pub rot: f32,
    pub raw: bool,
    pub load: bool,
}

pub struct Lab {
    pub gpu: Gpu,
    genp: OnceLock<Pipe>,
    pat: OnceLock<Pipe>,
    filt: OnceLock<Pipe>,
    anim_bgl: OnceLock<wgpu::BindGroupLayout>,
    anim: Mutex<HashMap<String, Arc<wgpu::RenderPipeline>>>,
}
fn tex_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 1,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
fn ubo_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

impl Lab {
    pub fn global(g: &Gpu) -> Arc<Lab> {
        static L: OnceLock<Arc<Lab>> = OnceLock::new();
        L.get_or_init(|| {
            Arc::new(Lab {
                gpu: g.clone(),
                genp: OnceLock::new(),
                pat: OnceLock::new(),
                filt: OnceLock::new(),
                anim_bgl: OnceLock::new(),
                anim: Mutex::new(HashMap::new()),
            })
        })
        .clone()
    }
    #[cfg(test)]
    pub fn new_uncached(g: &Gpu) -> Lab {
        Lab {
            gpu: g.clone(),
            genp: OnceLock::new(),
            pat: OnceLock::new(),
            filt: OnceLock::new(),
            anim_bgl: OnceLock::new(),
            anim: Mutex::new(HashMap::new()),
        }
    }

    fn make(&self, label: &str, src: &str, with_tex: bool) -> Pipe {
        let d = &self.gpu.device;
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let mut e = vec![ubo_entry()];
        if with_tex {
            e.push(tex_entry());
        }
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &e });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: FMT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Pipe { pipe, bgl }
    }
    fn gen_pipe(&self) -> &Pipe {
        self.genp.get_or_init(|| self.make("gen", &format!("{}\n{}", include_str!("common.wgsl"), include_str!("gen.wgsl")), false))
    }
    fn pat_pipe(&self) -> &Pipe {
        self.pat.get_or_init(|| {
            self.make(
                "pat",
                &format!("{}\n{}\n{}\n{}", include_str!("common.wgsl"), defs::stamp_wgsl(), defs::bitmaps_wgsl(), include_str!("pat.wgsl")),
                false,
            )
        })
    }
    fn filt_pipe(&self) -> &Pipe {
        self.filt.get_or_init(|| self.make("filt", include_str!("filt.wgsl"), true))
    }

    fn submit_pass(&self, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, dst: &wgpu::TextureView, rect: Option<[f32; 4]>, load: bool) {
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lab"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if load { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            if let Some(r) = rect {
                p.set_viewport(r[0], r[1], r[2], r[3], 0.0, 1.0);
                p.set_scissor_rect(r[0] as u32, r[1] as u32, r[2] as u32, r[3] as u32);
            }
            p.draw(0..3, 0..1);
        }
        self.gpu.queue.submit([enc.finish()]);
    }
    fn ubuf<T: bytemuck::Pod>(&self, v: &T) -> wgpu::Buffer {
        self.gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(v),
            usage: wgpu::BufferUsages::UNIFORM,
        })
    }

    pub fn render_gen(&self, fam: Family, kind: u32, seed: u32, p: &[f32], c: &[[u8; 3]], dst: &LabTex) {
        let pipe = if fam == Family::Gen { self.gen_pipe() } else { self.pat_pipe() };
        let mut u = GenU { ids: [seed, kind, dst.w, dst.h], f: [0.0; 4], p: [0.0; 24], c: [0.0; 20] };
        for (i, v) in p.iter().take(24).enumerate() {
            u.p[i] = *v;
        }
        for (i, col) in c.iter().take(5).enumerate() {
            for k in 0..3 {
                u.c[i * 4 + k] = col[k] as f32 / 255.0;
            }
        }
        let b = self.ubuf(&u);
        let bg = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }],
        });
        self.submit_pass(&pipe.pipe, &bg, &dst.view, None, false);
    }
    pub fn filter(&self, kind: u32, p: &[f32], c: &[[u8; 3]], pal: &[[u8; 3]], seed: u32, src: &LabTex, dst: &LabTex) {
        let pipe = self.filt_pipe();
        let mut u = FiltU {
            ids: [kind, src.w, src.h, seed],
            dst: [dst.w, dst.h, pal.len().min(32) as u32, 0],
            p: [0.0; 12],
            c: [0.0; 12],
            pal: [0.0; 128],
        };
        for (i, v) in p.iter().take(12).enumerate() {
            u.p[i] = *v;
        }
        for (i, col) in c.iter().take(3).enumerate() {
            for k in 0..3 {
                u.c[i * 4 + k] = col[k] as f32 / 255.0;
            }
        }
        for (i, col) in pal.iter().take(32).enumerate() {
            for k in 0..3 {
                u.pal[i * 4 + k] = col[k] as f32 / 255.0;
            }
        }
        let b = self.ubuf(&u);
        let bg = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&src.view) },
            ],
        });
        self.submit_pass(&pipe.pipe, &bg, &dst.view, None, false);
    }

    fn anim_pipe(&self, eval: &str) -> Arc<wgpu::RenderPipeline> {
        let mut cache = self.anim.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = cache.get(eval) {
            return p.clone();
        }
        if cache.len() > 48 {
            cache.clear();
        }
        let d = &self.gpu.device;
        let bgl = self.anim_bgl.get_or_init(|| {
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("anim"), entries: &[ubo_entry(), tex_entry()] })
        });
        let src = include_str!("anim.wgsl").replace("__EVAL__", eval);
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("anim"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("anim"),
            bind_group_layouts: &[Some(bgl)],
            immediate_size: 0,
        });
        let pipe = Arc::new(d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("anim"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: FMT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        }));
        cache.insert(eval.to_string(), pipe.clone());
        pipe
    }
    pub fn draw_anim(&self, src: &LabTex, dst: &wgpu::TextureView, o: &AnimDraw, graph: Option<&Graph>) {
        const IDLE: &str = "fn eval_graph(t: f32) -> Outs { return Outs(0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0); }\n";
        let compiled = graph.and_then(|g| g.compile());
        let (eval, params) = match &compiled {
            Some((s, p)) => (s.as_str(), Some(p)),
            None => (IDLE, None),
        };
        let pipe = self.anim_pipe(eval);
        let mut u = AnimU {
            rect: o.rect,
            src: [src.w as f32, src.h as f32, o.reps, o.t],
            cfg: [o.layout as f32, o.rot, o.raw as u32 as f32, params.is_some() as u32 as f32],
            fb: [1.0, 1.0, 0.0, 0.0],
            glow: [1.0, 0.8, 0.4, 0.0],
            p: [0.0; 256],
        };
        if let (Some(g), Some(p)) = (graph, params) {
            u.p.copy_from_slice(&p[..256]);
            u.fb = [g.cols.max(1) as f32, g.rows.max(1) as f32, 0.0, 0.0];
            u.glow = [g.glow[0] as f32 / 255.0, g.glow[1] as f32 / 255.0, g.glow[2] as f32 / 255.0, 0.0];
        }
        let b = self.ubuf(&u);
        let bgl = self.anim_bgl.get().unwrap();
        let bg = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&src.view) },
            ],
        });
        self.submit_pass(&pipe, &bg, dst, Some(o.rect), o.load);
    }
    pub fn bake_flipbook(&self, src: &LabTex, g: &Graph, cols: u32, rows: u32, fpx: u32, duration: f32) -> LabTex {
        let sheet = LabTex::new(&self.gpu, cols * fpx, rows * fpx);
        let n = cols * rows;
        for i in 0..n {
            let (cx, cy) = (i % cols, i / cols);
            self.draw_anim(
                src,
                &sheet.view,
                &AnimDraw {
                    rect: [(cx * fpx) as f32, (cy * fpx) as f32, fpx as f32, fpx as f32],
                    reps: 1.0,
                    t: i as f32 / n as f32 * duration,
                    layout: 0,
                    rot: 0.0,
                    raw: true,
                    load: i > 0,
                },
                Some(g),
            );
        }
        sheet
    }
    pub fn sync(&self) {
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }
}
