use super::{
    lang,
    lib::PKind,
    stack::{FxItem, FxStack},
};
use crate::gpu::{Gpu, GpuTex};
use eframe::wgpu;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

pub const FX_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uni {
    res: [f32; 2],
    time: f32,
    amount: f32,
    light: [f32; 2],
    pad: [f32; 2],
    bm: [f32; 4],
    col: [[f32; 4]; 2],
    p: [[f32; 4]; 6],
}

pub fn pack(it: &FxItem, res: (u32, u32), time: f32, in_straight: bool, out_straight: bool) -> Uni {
    let mut u = Uni {
        res: [res.0 as f32, res.1 as f32],
        time: it.eff_time(time),
        amount: it.amount,
        light: it.light_pos(),
        pad: [if it.tloop > 0.01 { it.tloop } else { 0.0 }, 0.0],
        bm: [it.blend as f32, it.mask as f32, in_straight as u32 as f32, out_straight as u32 as f32],
        col: [[0.0; 4]; 2],
        p: [[0.0; 4]; 6],
    };
    if let Some(t) = it.template() {
        let (mut fi, mut ci) = (0usize, 0usize);
        for p in t.params {
            match p.kind {
                PKind::Color => {
                    if ci < 2 {
                        let c = it.color(p.key);
                        u.col[ci] = [c[0], c[1], c[2], 1.0];
                    }
                    ci += 1;
                }
                _ => {
                    if fi < 24 {
                        u.p[fi / 4][fi % 4] = it.param(p.key);
                    }
                    fi += 1;
                }
            }
        }
    }
    u
}

struct Slot {
    #[cfg(test)]
    tex: wgpu::Texture,
    view: wgpu::TextureView,
}
pub struct FxRenderer {
    g: Gpu,
    bgl: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    samp: wgpu::Sampler,
    pipes: HashMap<(String, bool), wgpu::RenderPipeline>,
    pool: HashMap<(u32, u32, u8), Slot>,
    dummy: wgpu::TextureView,
    present: Option<wgpu::RenderPipeline>,
    present_bgl: wgpu::BindGroupLayout,
    pub builds: u32,
}
const PRESENT: &str = r#"
struct B { color: vec4<f32>, flag: vec4<f32> };
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var<uniform> bg: B;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0)); return vec4<f32>(p[i], 0.0, 1.0); }
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let c = textureLoad(t, vec2<i32>(pos.xy), 0);
  var b = bg.color.rgb;
  if (bg.flag.x > 0.5) { let k = f32((i32(pos.x) / 16 + i32(pos.y) / 16) % 2); b = b * (0.75 + 0.25 * k); }
  return vec4<f32>(c.rgb + b * (1.0 - c.a), 1.0);
}"#;

impl FxRenderer {
    pub fn new(g: &Gpu) -> Self {
        let d = &g.device;
        let tex = |b: u32| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex(2),
                tex(3),
            ],
        });
        let layout =
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let present_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let dt = d.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FX_FMT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy = dt.create_view(&Default::default());
        Self { g: g.clone(), bgl, layout, samp, pipes: HashMap::new(), pool: HashMap::new(), dummy, present: None, present_bgl, builds: 0 }
    }
    fn pipe(&mut self, tpl: &str, comp: bool) -> &wgpu::RenderPipeline {
        let key = (tpl.to_string(), comp);
        if !self.pipes.contains_key(&key) {
            let src = lang::wgsl_module(super::lib::find(tpl));
            let sm = self
                .g
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(tpl), source: wgpu::ShaderSource::Wgsl(src.into()) });
            let p = self.g.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(tpl),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &sm,
                    entry_point: Some(if comp { "fs_comp" } else { "fs" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: FX_FMT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            });
            self.builds += 1;
            self.pipes.insert(key.clone(), p);
        }
        &self.pipes[&key]
    }
    pub fn slot(&mut self, w: u32, h: u32, n: u8) -> wgpu::TextureView {
        if self.pool.len() > 24 {
            self.pool.clear();
        }
        let d = &self.g.device;
        self.pool
            .entry((w, h, n))
            .or_insert_with(|| {
                let tex = d.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FX_FMT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = tex.create_view(&Default::default());
                Slot {
                    #[cfg(test)]
                    tex,
                    view,
                }
            })
            .view
            .clone()
    }
    #[cfg(test)]
    pub fn slot_tex(&self, w: u32, h: u32, n: u8) -> Option<&wgpu::Texture> {
        self.pool.get(&(w, h, n)).map(|s| &s.tex)
    }

    fn pass(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        tpl: &str,
        comp: bool,
        u: &Uni,
        src: &wgpu::TextureView,
        base: &wgpu::TextureView,
        dst: &wgpu::TextureView,
    ) {
        let ub = self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let _ = self.pipe(tpl, comp);
        let p = &self.pipes[&(tpl.to_string(), comp)];
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(base) },
            ],
        });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fx"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(p);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }

    pub fn record(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        stack: &FxStack,
        input: &wgpu::TextureView,
        size: (u32, u32),
        time: f32,
        dst: &wgpu::TextureView,
        in_straight: bool,
        out_straight: bool,
    ) {
        let items: Vec<&FxItem> = stack.items.iter().filter(|i| i.active()).collect();
        if items.is_empty() {
            let u = pack(&FxItem::new(0, "_id"), size, time, in_straight, out_straight);
            self.pass(enc, "_id", false, &u, input, input, dst);
            return;
        }
        let (a, b) = (self.slot(size.0, size.1, 0), self.slot(size.0, size.1, 1));
        let n = items.len();
        for (i, it) in items.iter().enumerate() {
            let src = if i == 0 {
                input
            } else if (i - 1) % 2 == 0 {
                &a
            } else {
                &b
            };
            let out = if i == n - 1 {
                dst
            } else if i % 2 == 0 {
                &a
            } else {
                &b
            };
            let u = pack(it, size, time, in_straight && i == 0, out_straight && i == n - 1);
            self.pass(enc, &it.tpl, false, &u, src, input, out);
        }
    }
    pub fn composite(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        base: &wgpu::TextureView,
        fx: &wgpu::TextureView,
        size: (u32, u32),
        opacity: f32,
        blend: u32,
        alpha_mask: bool,
        dst: &wgpu::TextureView,
    ) {
        let mut it = FxItem::new(0, "_id");
        it.amount = opacity;
        it.blend = blend as u8;
        it.mask = alpha_mask as u8;
        let u = pack(&it, size, 0.0, false, false);
        self.pass(enc, "_id", true, &u, fx, base, dst);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn adjust(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        stage: &wgpu::Texture,
        scratch: &wgpu::Texture,
        stage_view: &wgpu::TextureView,
        scratch_view: &wgpu::TextureView,
        fp: &super::FxPass,
        opacity: f32,
        layer_blend: u32,
    ) {
        let (w, h) = (stage.width(), stage.height());
        let alpha_mask = matches!(fp.kind, super::PassKind::Adjust { alpha_mask: true });
        enc.copy_texture_to_texture(
            stage.as_image_copy(),
            scratch.as_image_copy(),
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let out = self.slot(w, h, 2);
        self.record(enc, &fp.stack, scratch_view, (w, h), fp.time, &out, false, false);
        self.composite(
            enc,
            scratch_view,
            &out,
            (w, h),
            opacity.clamp(0.0, 1.0),
            lang::blend_from_layer(layer_blend),
            alpha_mask,
            stage_view,
        );
    }
    pub fn layer(&mut self, enc: &mut wgpu::CommandEncoder, fp: &super::FxPass, color: &GpuTex) -> wgpu::TextureView {
        let dst = self.slot(color.w, color.h, 3);
        self.record(enc, &fp.stack, &color.view, (color.w, color.h), fp.time, &dst, true, true);
        dst
    }
    #[cfg(test)]
    pub fn render(&mut self, stack: &FxStack, input: &GpuTex, time: f32) -> wgpu::Texture {
        let (w, h) = (input.w, input.h);
        let tex = self.g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fx-out"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FX_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let mut enc = self.g.device.create_command_encoder(&Default::default());
        self.record(&mut enc, stack, &input.view, (w, h), time, &view, true, false);
        self.g.queue.submit([enc.finish()]);
        tex
    }
    pub fn present(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
        bg: [f32; 3],
        checker: bool,
    ) {
        if self.present.is_none() {
            let sm = self.g.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("fx-present"),
                source: wgpu::ShaderSource::Wgsl(PRESENT.into()),
            });
            let pl = self.g.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&self.present_bgl)],
                immediate_size: 0,
            });
            self.present = Some(self.g.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("fx-present"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &sm,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            }));
        }
        let data: [f32; 8] = [bg[0], bg[1], bg[2], 1.0, checker as u32 as f32, 0.0, 0.0, 0.0];
        let ub = self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&data),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.present_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 1, resource: ub.as_entire_binding() },
            ],
        });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fx-present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(self.present.as_ref().unwrap());
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }
    #[allow(dead_code)]
    pub fn dummy(&self) -> &wgpu::TextureView {
        &self.dummy
    }
}
