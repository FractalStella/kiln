//! Kiln's 2D layer compositor on the GPU (`Compositor`, layer.wgsl), shared by Rig 2D and Paint's canvas: layers
//! with blend modes, masks, clipping and groups mixed in half-float targets.
//! Paint's rules it follows so Paint's GPU and CPU pictures agree: `DrawLayer::tint_as_colour` is Paint's layer
//! colour (layers::tinted), and Dissolve's `dissolve_roll` must stay identical to Paint's `layers::dissolve_roll`
//! (Rig 2D's Dissolve uses the same pattern).
use crate::gfx::colour_map::Map;
use crate::gfx::rig2d::model::Blend;
use eframe::wgpu;
use std::sync::Arc;
use wgpu::util::DeviceExt;
#[cfg(test)]
#[path = "../../../tests/unit/gfx/gpu/blend_test.rs"]
pub(crate) mod blend_test;
#[cfg(test)]
#[path = "../../../tests/unit/gfx/gpu/group_test.rs"]
mod group_test;
pub mod liq2;
#[cfg(test)]
#[path = "../../../tests/unit/gfx/gpu/mask_fx_test.rs"]
mod mask_fx_test;
pub mod maskmix;
pub mod procs;

#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

pub struct GpuTex {
    pub tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub w: u32,
    pub h: u32,
}
impl GpuTex {
    pub fn rgba8(g: &Gpu, w: u32, h: u32, data: &[u8]) -> Self {
        Self::make(g, w, h, wgpu::TextureFormat::Rgba8Unorm, 4, data)
    }
    /// Replaces every pixel of an RGBA8 texture of the same size.
    pub fn write_rgba8(&self, g: &Gpu, data: &[u8]) {
        g.queue.write_texture(
            self.tex.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.w * 4), rows_per_image: Some(self.h) },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
    }
    /// Copies rectangle `rect` (x, y, width, height) of RGBA8 pixels `px`, rows `row_w` pixels wide, into the same
    /// place of this texture.
    pub fn write_rgba8_rect(&self, g: &Gpu, px: &[u8], row_w: u32, rect: [u32; 4]) {
        write_rgba8_rect(&g.queue, &self.tex, px, row_w, rect);
    }
    pub fn r8(g: &Gpu, w: u32, h: u32, data: &[u8]) -> Self {
        Self::make(g, w, h, wgpu::TextureFormat::R8Unorm, 1, data)
    }
    fn make(g: &Gpu, w: u32, h: u32, format: wgpu::TextureFormat, bpp: u32, data: &[u8]) -> Self {
        let tex = g.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        g.queue.write_texture(
            tex.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&Default::default());
        Self { tex, view, w, h }
    }
}

/// Copies rectangle `rect` (x, y, width, height) of RGBA8 pixels `px`, rows `row_w` pixels wide, into the same place
/// of `tex` (for textures held outside a `GpuTex`, like Paint's canvas).
pub fn write_rgba8_rect(queue: &wgpu::Queue, tex: &wgpu::Texture, px: &[u8], row_w: u32, rect: [u32; 4]) {
    let [x, y, w, h] = rect;
    if w == 0 || h == 0 {
        return;
    }
    let start = ((y * row_w + x) * 4) as usize;
    let end = (((y + h - 1) * row_w + x + w) * 4) as usize;
    write_rect(queue, tex, &px[start..end], row_w * 4, rect);
}
impl Gpu {
    /// Copies rectangle `rect` of the RGBA8 pixels `px`, rows `row_w` pixels wide, into the same place of a smaller
    /// copy (mipmap) of `tex`, or into itself with `level` 0.
    pub fn write_mip(&self, tex: &wgpu::Texture, level: u32, px: &[u8], row_w: u32, [x, y, w, h]: [u32; 4]) {
        if w == 0 || h == 0 {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: level,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &px[((y * row_w + x) * 4) as usize..],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}
/// The part of box `a` inside box `b` (both [x0, y0, x1, y1]), None when they do not meet.
pub fn cut(a: [u32; 4], b: [u32; 4]) -> Option<[u32; 4]> {
    let c = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (c[0] < c[2] && c[1] < c[3]).then_some(c)
}

/// Copies `data`, which starts at the rectangle's first pixel and has `bytes_per_row` bytes per row, into rectangle
/// `rect` (x, y, width, height) of `tex`.
pub fn write_rect(queue: &wgpu::Queue, tex: &wgpu::Texture, data: &[u8], bytes_per_row: u32, [x, y, w, h]: [u32; 4]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

pub struct GpuMask {
    pub tex: GpuTex,
    pub x: i32,
    pub y: i32,
    pub init: f32,
}

pub struct LayerGeo {
    pub pos: wgpu::Buffer,
    pub uv: wgpu::Buffer,
    pub idx: wgpu::Buffer,
    pub n_idx: u32,
    pub n_vert: u32,
    pub cols: u32,
    pub rows: u32,
}
impl LayerGeo {
    pub fn new(g: &Gpu, cols: u32, rows: u32) -> Self {
        Self::with_cells(g, cols, rows, &[])
    }
    pub fn from_mesh(g: &Gpu, uv: &[f32], idx: &[u32], cols: u32, rows: u32) -> Self {
        let nv = uv.len() / 2;
        let mk = |data: &[u8], usage| g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: data, usage });
        Self {
            pos: g.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (nv.max(1) * 8) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            uv: mk(bytemuck::cast_slice(uv), wgpu::BufferUsages::VERTEX),
            idx: mk(bytemuck::cast_slice(if idx.is_empty() { &[0u32, 0, 0][..] } else { idx }), wgpu::BufferUsages::INDEX),
            n_idx: if idx.is_empty() { 0 } else { idx.len() as u32 },
            n_vert: nv as u32,
            cols,
            rows,
        }
    }
    pub fn with_cells(g: &Gpu, cols: u32, rows: u32, keep: &[bool]) -> Self {
        let (cols, rows) = (cols.max(1), rows.max(1));
        let keep = if keep.len() == (cols * rows) as usize && keep.iter().any(|k| *k) { keep } else { &[][..] };
        let nv = ((cols + 1) * (rows + 1)) as usize;
        let mut uv: Vec<f32> = Vec::with_capacity(nv * 2);
        for j in 0..=rows {
            for i in 0..=cols {
                uv.push(i as f32 / cols as f32);
                uv.push(j as f32 / rows as f32);
            }
        }
        let mut idx: Vec<u32> = Vec::new();
        for j in 0..rows {
            for i in 0..cols {
                if !keep.is_empty() && !keep[(j * cols + i) as usize] {
                    continue;
                }
                let a = j * (cols + 1) + i;
                let (b, c, d) = (a + 1, a + cols + 1, a + cols + 2);
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        let mk = |data: &[u8], usage| g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: data, usage });
        Self {
            pos: g.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (nv * 8) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            uv: mk(bytemuck::cast_slice(&uv), wgpu::BufferUsages::VERTEX),
            idx: mk(bytemuck::cast_slice(&idx), wgpu::BufferUsages::INDEX),
            n_idx: idx.len() as u32,
            n_vert: nv as u32,
            cols,
            rows,
        }
    }
}
pub const GRP_BEGIN: u8 = 1;
pub const GRP_END: u8 = 2;
pub struct DrawLayer<'a> {
    pub shade: [f32; 4],
    pub color: &'a GpuTex,
    pub geo: &'a LayerGeo,
    pub positions: Vec<[f32; 2]>,
    /// `geo` bends the picture: it is read between its pixels by their alpha, or paint would get dark edges where it
    /// meets clear pixels.
    pub smooth: bool,
    pub src: [f32; 4],
    pub opacity: f32,
    pub blend: Blend,
    pub tint: [f32; 3],
    /// Tint as Paint's layer colour (dark parts take `tint`, light parts fade to white) instead of multiplying by it.
    pub tint_as_colour: bool,
    pub masks: Vec<&'a GpuMask>,
    pub clip: Option<(&'a GpuTex, [f32; 4])>,
    pub rt_masks: Vec<Arc<GpuMask>>,
    pub fx: Option<crate::screenfx::FxPass>,
    pub grp: u8,
    /// Not a picture: what is under it goes through this map, and `color` is its `Map::table`. Opacity, masks, clip
    /// and blend mode act on the corrected colours.
    pub correct: Option<&'a Map>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerU {
    rect: [f32; 4],
    stage: [f32; 2],
    opacity: f32,
    mode: u32,
    tint: [f32; 4],
    m0: [f32; 4],
    m1: [f32; 4],
    m2: [f32; 4],
    mi: [f32; 4],
    clip: [f32; 4],
    flags: [u32; 4],
    shade: [f32; 4],
    map: [[f32; 4]; 3],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BgU {
    color: [f32; 4],
    transparent: u32,
    linear: u32,
    _p: [u32; 2],
}

struct Tgt {
    stage: GpuTex,
    scratch: wgpu::Texture,
    back_view: wgpu::TextureView,
    bg1: wgpu::BindGroup,
}
pub struct Compositor {
    g: Gpu,
    pipe: wgpu::RenderPipeline,
    display_pipe: wgpu::RenderPipeline,
    bgl0: wgpu::BindGroupLayout,
    bgl1: wgpu::BindGroupLayout,
    bgl_disp: wgpu::BindGroupLayout,
    samp: wgpu::Sampler,
    dummy_r8: GpuTex,
    dummy_rgba: GpuTex,
    fxr: Option<crate::screenfx::render::FxRenderer>,
    mmix: Option<maskmix::MaskMix>,
    pub size: (u32, u32),
    /// Blend layers in linear light (Paint's default, card 238): layer colours are decoded from sRGB as they are
    /// read, the stage holds linear premultiplied values (it is 16-bit float, so shadows keep their steps) and the
    /// display encodes back to sRGB. False blends the sRGB numbers, as Rig 2D does.
    pub linear: bool,
    pool: Vec<Tgt>,
    full_geo: LayerGeo,
    pub display: Option<wgpu::Texture>,
    pub display_view: Option<wgpu::TextureView>,
    /// A transparent tile copied over targets to clear part of them (`compose_in`); never written.
    zero: Option<wgpu::Texture>,
}
/// The side of `Compositor::zero`: clearing a part of a target copies it in tiles of this size.
const ZERO_TILE: u32 = 256;
const STAGE_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DISPLAY_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Compositor {
    pub fn new(g: &Gpu) -> Self {
        let d = &g.device;
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("layer"),
            source: wgpu::ShaderSource::Wgsl(include_str!("layer.wgsl").into()),
        });
        let tex_entry = |b: u32, vis: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: vis,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let mut e0 = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
        ];
        for b in 2..=8 {
            e0.push(tex_entry(b, wgpu::ShaderStages::FRAGMENT));
        }
        let bgl0 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &e0 });
        let bgl1 = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[tex_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let bgl_disp = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                tex_entry(0, wgpu::ShaderStages::FRAGMENT),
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
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl0), Some(&bgl1)],
            immediate_size: 0,
        });
        let pl_d = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl_disp)],
            immediate_size: 0,
        });
        let tgt = |f| [Some(wgpu::ColorTargetState { format: f, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("layer"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &sm,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 8,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 8,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![1 => Float32x2],
                    }),
                ],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &tgt(STAGE_FMT),
            }),
            multiview_mask: None,
            cache: None,
        });
        let display_pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("display"),
            layout: Some(&pl_d),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_display"),
                compilation_options: Default::default(),
                targets: &tgt(DISPLAY_FMT),
            }),
            multiview_mask: None,
            cache: None,
        });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let dummy_r8 = GpuTex::r8(g, 1, 1, &[255]);
        let dummy_rgba = GpuTex::rgba8(g, 1, 1, &[255, 255, 255, 255]);
        Self {
            g: g.clone(),
            pipe,
            display_pipe,
            bgl0,
            bgl1,
            bgl_disp,
            samp,
            dummy_r8,
            dummy_rgba,
            fxr: None,
            mmix: None,
            size: (0, 0),
            pool: vec![],
            full_geo: LayerGeo::from_mesh(g, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[0, 2, 1, 1, 2, 3], 1, 1),
            display: None,
            display_view: None,
            zero: None,
            linear: false,
        }
    }

    fn target(&self, w: u32, h: u32, format: wgpu::TextureFormat, extra: wgpu::TextureUsages) -> wgpu::Texture {
        self.g.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | extra,
            view_formats: &[],
        })
    }
    /// Lets go of the stage, group and display targets (the next `resize` makes them again), for a user that stops
    /// drawing for a while.
    pub fn free_targets(&mut self) {
        self.pool.clear();
        self.display = None;
        self.display_view = None;
        self.zero = None;
    }
    pub fn resize(&mut self, w: u32, h: u32) -> bool {
        if self.size == (w, h) && !self.pool.is_empty() {
            return false;
        }
        self.size = (w, h);
        self.pool.clear();
        let t = self.new_tgt();
        self.pool.push(t);
        let disp = self.target(w, h, DISPLAY_FMT, wgpu::TextureUsages::empty());
        self.display_view = Some(disp.create_view(&Default::default()));
        self.display = Some(disp);
        true
    }

    fn draw_layer(
        &self,
        enc: &mut wgpu::CommandEncoder,
        fxr: &mut crate::screenfx::render::FxRenderer,
        t: &Tgt,
        l: &DrawLayer,
        bb: [u32; 4],
        premul: bool,
    ) {
        let (w, h) = self.size;
        let d = &self.g.device;
        let [x0, y0, x1, y1] = bb;
        self.g.queue.write_buffer(&l.geo.pos, 0, bytemuck::cast_slice(&l.positions));
        let all: Vec<(&GpuMask, bool)> = l.masks.iter().map(|m| (*m, false)).chain(l.rt_masks.iter().map(|m| (&**m, true))).collect();
        let mm = |i: usize| -> Option<(&GpuMask, bool)> { if all.len() > i { Some(all[all.len() - 1 - i]) } else { None } };
        let m = |i: usize| -> Option<&GpuMask> { mm(i).map(|x| x.0) };
        let stage_space = |i: usize| mm(i).is_some_and(|x| x.1) as u32;
        let mrect = |m: Option<&GpuMask>| m.map(|m| [m.x as f32, m.y as f32, m.tex.w as f32, m.tex.h as f32]).unwrap_or([0.0; 4]);
        let refr = liq2::refraction_for(l.color);
        let (m0, m1, m2) = (m(0), m(1), m(2));
        let mut flags = 0u32;
        if m0.is_some() {
            flags |= 1
        }
        if m1.is_some() {
            flags |= 2
        }
        if m2.is_some() {
            flags |= 4
        }
        if l.clip.is_some() {
            flags |= 8
        }
        if l.smooth {
            flags |= 16
        }
        let u = LayerU {
            rect: l.src,
            stage: [w as f32, h as f32],
            opacity: l.opacity,
            mode: l.blend.index(),
            tint: [l.tint[0], l.tint[1], l.tint[2], refr.as_ref().map_or(0.0, |r| r.strength)],
            m0: mrect(m0),
            m1: mrect(m1),
            m2: mrect(m2),
            mi: [m0.map_or(1.0, |m| m.init), m1.map_or(1.0, |m| m.init), m2.map_or(1.0, |m| m.init), 0.0],
            clip: l.clip.map(|c| c.1).unwrap_or([0.0; 4]),
            flags: [
                flags,
                stage_space(0) | stage_space(1) << 1 | stage_space(2) << 2,
                refr.is_some() as u32
                    | (refr.as_ref().is_some_and(|r| r.screen) as u32) << 1
                    | (l.tint_as_colour as u32) << 2
                    | (self.linear as u32) << 3
                    | l.correct.map_or(0, |m| 1 << 4 | m.index() << 5),
                premul as u32,
            ],
            shade: l.shade,
            map: l.correct.map_or([[0.0; 4]; 3], Map::uniform),
        };
        let ub = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let rv = refr.as_ref().map(|r| &r.refr.view).unwrap_or(&self.dummy_rgba.view);
        let gv = refr.as_ref().map(|r| &r.glow.view).unwrap_or(&self.dummy_rgba.view);
        let fx_view = l.fx.as_ref().map(|fp| fxr.layer(enc, fp, l.color));
        let dummy = &self.dummy_r8.view;
        let cv = l.clip.map(|c| &c.0.view).unwrap_or(&self.dummy_rgba.view);
        let bg0 = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl0,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(fx_view.as_ref().unwrap_or(&l.color.view)),
                },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(pick(m0, dummy)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(pick(m1, dummy)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(pick(m2, dummy)) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(cv) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(rv) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(gv) },
            ],
        });
        let ext = wgpu::Extent3d { width: x1 - x0, height: y1 - y0, depth_or_array_layers: 1 };
        let at = wgpu::Origin3d { x: x0, y: y0, z: 0 };
        enc.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { texture: &t.stage.tex, mip_level: 0, origin: at, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: &t.scratch, mip_level: 0, origin: at, aspect: wgpu::TextureAspect::All },
            ext,
        );
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.stage.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, &bg0, &[]);
        p.set_bind_group(1, &t.bg1, &[]);
        p.set_vertex_buffer(0, l.geo.pos.slice(..));
        p.set_vertex_buffer(1, l.geo.uv.slice(..));
        p.set_index_buffer(l.geo.idx.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..l.geo.n_idx, 0, 0..1);
    }

    fn new_tgt(&self) -> Tgt {
        let (w, h) = self.size;
        let tex = self.target(w, h, STAGE_FMT, wgpu::TextureUsages::empty());
        let view = tex.create_view(&Default::default());
        let scratch = self.target(w, h, STAGE_FMT, wgpu::TextureUsages::empty());
        let back_view = scratch.create_view(&Default::default());
        let bg1 = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl1,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&back_view) }],
        });
        Tgt { stage: GpuTex { tex, view, w, h }, scratch, back_view, bg1 }
    }
    fn layer_bbox(&self, l: &DrawLayer) -> Option<[u32; 4]> {
        let (w, h) = self.size;
        if l.fx.as_ref().is_some_and(|f| matches!(f.kind, crate::screenfx::PassKind::Adjust { .. })) {
            return Some([0, 0, w, h]);
        }
        if l.positions.len() != l.geo.n_vert as usize || l.positions.is_empty() {
            return None;
        }
        let (mut mnx, mut mny, mut mxx, mut mxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &l.positions {
            mnx = mnx.min(p[0]);
            mny = mny.min(p[1]);
            mxx = mxx.max(p[0]);
            mxy = mxy.max(p[1]);
        }
        let (x0, y0) = (mnx.floor().max(0.0) as u32, mny.floor().max(0.0) as u32);
        let (x1, y1) = ((mxx.ceil().min(w as f32)).max(0.0) as u32, (mxy.ceil().min(h as f32)).max(0.0) as u32);
        if x1 <= x0 || y1 <= y0 { None } else { Some([x0, y0, x1, y1]) }
    }
    fn group_info(&self, layers: &[DrawLayer]) -> Vec<(usize, Option<[u32; 4]>)> {
        let mut info = vec![(0usize, None); layers.len()];
        let mut stack: Vec<usize> = vec![];
        let union = |a: Option<[u32; 4]>, b: Option<[u32; 4]>| match (a, b) {
            (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
            (a, None) => a,
            (None, b) => b,
        };
        for (i, l) in layers.iter().enumerate() {
            match l.grp {
                GRP_BEGIN => {
                    info[i] = (layers.len(), None);
                    stack.push(i);
                }
                GRP_END => {
                    if let Some(b) = stack.pop() {
                        info[b].0 = i;
                        if let Some(&p) = stack.last() {
                            info[p].1 = union(info[p].1, info[b].1);
                        }
                    }
                }
                _ => {
                    if let (Some(bb), Some(&p)) = (self.layer_bbox(l), stack.last()) {
                        info[p].1 = union(info[p].1, Some(bb));
                    }
                }
            }
        }
        info
    }
    /// Clears `area` of `t`'s stage: a clear pass for the whole target, otherwise copies of the zero tile (a
    /// render pass clear always clears the whole texture, and queue writes would land before earlier passes).
    fn clear_area(&mut self, enc: &mut wgpu::CommandEncoder, t: &Tgt, area: [u32; 4]) {
        if area == [0, 0, self.size.0, self.size.1] {
            Self::clear_pass(enc, &t.stage.view);
            return;
        }
        if self.zero.is_none() {
            self.zero = Some(self.g.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("zero tile"),
                size: wgpu::Extent3d { width: ZERO_TILE, height: ZERO_TILE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: STAGE_FMT,
                usage: wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }));
        }
        let Some(zero) = &self.zero else { return };
        let [x0, y0, x1, y1] = area;
        for y in (y0..y1).step_by(ZERO_TILE as usize) {
            for x in (x0..x1).step_by(ZERO_TILE as usize) {
                let ext = wgpu::Extent3d { width: (x1 - x).min(ZERO_TILE), height: (y1 - y).min(ZERO_TILE), depth_or_array_layers: 1 };
                enc.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: zero,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: &t.stage.tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    ext,
                );
            }
        }
    }
    fn clear_pass(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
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
    }

    pub fn compose<'a>(&mut self, layers: &[DrawLayer<'a>], bg: [f32; 3], transparent: bool) {
        self.compose_in(layers, bg, transparent, None);
    }
    /// `compose`, drawing again only inside `area` ([x0, y0, x1, y1]; None = everything): the rest of the display
    /// keeps the last picture, so a brush dab on a big canvas costs its own size (B2). The whole picture is drawn
    /// when the targets are new or a layer runs a screen effect (those read the whole texture).
    pub fn compose_in<'a>(&mut self, layers: &[DrawLayer<'a>], bg: [f32; 3], transparent: bool, area: Option<[u32; 4]>) {
        let (w, h) = self.size;
        let full = [0, 0, w, h];
        let mut pool = std::mem::take(&mut self.pool);
        let area = match area {
            Some(a) if !pool.is_empty() && self.display.is_some() && !layers.iter().any(|l| l.fx.is_some()) => match cut(a, full) {
                Some(a) => a,
                None => {
                    self.pool = pool;
                    return;
                }
            },
            _ => full,
        };
        if pool.is_empty() {
            pool.push(self.new_tgt());
        }
        let mut enc = self.g.device.create_command_encoder(&Default::default());
        let mut fxr = self.fxr.take().unwrap_or_else(|| crate::screenfx::render::FxRenderer::new(&self.g));
        self.clear_area(&mut enc, &pool[0], area);
        let info = self.group_info(layers);
        let mut open: Vec<usize> = vec![];
        let mut deepest = 0;
        let mut i = 0;
        while i < layers.len() {
            let l = &layers[i];
            i += 1;
            let depth = open.len();
            match l.grp {
                GRP_BEGIN => {
                    let Some(_) = info[i - 1].1.and_then(|bb| cut(bb, area)) else {
                        i = info[i - 1].0 + 1;
                        continue;
                    };
                    open.push(i - 1);
                    deepest = deepest.max(open.len());
                    while pool.len() <= open.len() {
                        pool.push(self.new_tgt());
                    }
                    self.clear_area(&mut enc, &pool[open.len()], area);
                    continue;
                }
                GRP_END => {
                    let Some(b) = open.pop() else { continue };
                    let Some(bb) = info[b].1.and_then(|bb| cut(bb, area)) else { continue };
                    let begin = &layers[b];
                    let (wf, hf) = (w as f32, h as f32);
                    let gl = DrawLayer {
                        smooth: false,
                        correct: None,
                        shade: [0.0; 4],
                        color: &pool[open.len() + 1].stage,
                        geo: &self.full_geo,
                        positions: vec![[0.0, 0.0], [wf, 0.0], [0.0, hf], [wf, hf]],
                        src: [0.0, 0.0, wf, hf],
                        opacity: begin.opacity,
                        blend: begin.blend,
                        tint: [1.0; 3],
                        tint_as_colour: false,
                        masks: vec![],
                        clip: None,
                        rt_masks: vec![],
                        fx: None,
                        grp: 0,
                    };
                    self.draw_layer(&mut enc, &mut fxr, &pool[open.len()], &gl, bb, true);
                    continue;
                }
                _ => {}
            }
            let t = &pool[depth];
            if let Some(fp) = l.fx.as_ref().filter(|f| matches!(f.kind, crate::screenfx::PassKind::Adjust { .. })) {
                fxr.adjust(&mut enc, &t.stage.tex, &t.scratch, &t.stage.view, &t.back_view, fp, l.opacity, l.blend.index());
                if let Some(m) = l.rt_masks.first() {
                    let g = self.g.clone();
                    self.mmix.get_or_insert_with(|| maskmix::MaskMix::new(&g)).apply(&g, &mut enc, &t.stage.tex, &t.scratch, m);
                }
                continue;
            }
            let Some(bb) = self.layer_bbox(l).and_then(|bb| cut(bb, area)) else { continue };
            self.draw_layer(&mut enc, &mut fxr, t, l, bb, false);
        }
        let d = &self.g.device;
        let sv = &pool[0].stage.view;
        let disp = self.display.as_ref().unwrap().create_view(&Default::default());
        let bgu = BgU { color: [bg[0], bg[1], bg[2], 1.0], transparent: transparent as u32, linear: self.linear as u32, _p: [0; 2] };
        let bb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&bgu),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bgd = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_disp,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(sv) },
                wgpu::BindGroupEntry { binding: 1, resource: bb.as_entire_binding() },
            ],
        });
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("display"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &disp,
                    depth_slice: None,
                    resolve_target: None,
                    // Outside `area` the display keeps the last picture.
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_scissor_rect(area[0], area[1], area[2] - area[0], area[3] - area[1]);
            p.set_pipeline(&self.display_pipe);
            p.set_bind_group(0, &bgd, &[]);
            p.draw(0..3, 0..1);
        }
        self.g.queue.submit([enc.finish()]);
        self.fxr = Some(fxr);
        // Targets for deeper groups than this picture has are let go: each is two full-size 16-bit textures (B15).
        // A partial redraw only met some groups, so it keeps the rest for the next one.
        if area == full {
            pool.truncate(deepest + 1);
        }
        self.pool = pool;
    }

    pub fn read_display(&self) -> Vec<u8> {
        self.g.read_texture(self.display.as_ref().unwrap(), self.size, 4)
    }
}
#[cfg(test)]
pub fn arc<T>(t: T) -> Arc<T> {
    Arc::new(t)
}

fn pick<'x>(m: Option<&'x GpuMask>, d: &'x wgpu::TextureView) -> &'x wgpu::TextureView {
    m.map(|m| &m.tex.view).unwrap_or(d)
}

impl Gpu {
    pub fn read_tex(&self, t: &GpuTex, bpp: u32) -> Vec<u8> {
        self.read_texture(&t.tex, (t.w, t.h), bpp)
    }

    /// The pixels of a texture, `bpp` bytes each, row after row without padding. Waits for the GPU.
    pub fn read_texture(&self, tex: &wgpu::Texture, (w, h): (u32, u32), bpp: u32) -> Vec<u8> {
        let stride = (w * bpp).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        without_padding(&self.read_buffer(&buf), stride, w * bpp)
    }

    /// All bytes of a buffer made for reading (MAP_READ), once the work already submitted is done.
    pub fn read_buffer(&self, buf: &wgpu::Buffer) -> Vec<u8> {
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        // A lost GPU stops here instead of handing back an empty picture that could be saved over a good one.
        rx.recv().expect("the GPU answers").expect("the GPU's memory can be read");
        let bytes = slice.get_mapped_range().expect("the buffer was just mapped").to_vec();
        buf.unmap();
        bytes
    }
}

/// Rows of `width` bytes out of rows padded to `stride` bytes.
pub fn without_padding(bytes: &[u8], stride: u32, width: u32) -> Vec<u8> {
    bytes.chunks_exact(stride as usize).flat_map(|row| &row[..width as usize]).copied().collect()
}
