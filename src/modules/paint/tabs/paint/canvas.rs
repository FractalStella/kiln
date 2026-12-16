use super::buf::PixBuf;
use eframe::{egui, egui_wgpu, wgpu};
use egui_wgpu::CallbackTrait;
use wgpu::util::DeviceExt;

pub struct GpuDoc {
    pub tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub w: i32,
    pub h: i32,
    pub uploaded_bytes: u64,
}
impl GpuDoc {
    fn make(dev: &wgpu::Device, w: i32, h: i32) -> (wgpu::Texture, wgpu::TextureView) {
        let tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint doc"),
            size: wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        (tex, view)
    }
    pub fn new(dev: &wgpu::Device, w: i32, h: i32) -> Self {
        let (tex, view) = Self::make(dev, w, h);
        Self { tex, view, w, h, uploaded_bytes: 0 }
    }
    pub fn sync(&mut self, dev: &wgpu::Device, q: &wgpu::Queue, b: &mut PixBuf) {
        if b.resized || b.w != self.w || b.h != self.h {
            let (t, v) = Self::make(dev, b.w, b.h);
            self.tex = t;
            self.view = v;
            self.w = b.w;
            self.h = b.h;
            b.resized = false;
            b.dirty = Some(b.full());
        }
        let Some(r) = b.dirty.take() else { return };
        let r = r.clip(b.w, b.h);
        if r.is_empty() {
            return;
        }
        let start = ((r.y * b.w + r.x) * 4) as usize;
        let end = (((r.y + r.h - 1) * b.w + r.x + r.w) * 4) as usize;
        q.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x: r.x as u32, y: r.y as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &b.px[start..end],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((b.w * 4) as u32), rows_per_image: Some(r.h as u32) },
            wgpu::Extent3d { width: r.w as u32, height: r.h as u32, depth_or_array_layers: 1 },
        );
        self.uploaded_bytes += (r.w * r.h * 4) as u64;
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct U {
    pub canvas_origin: [f32; 2],
    pub zoom: f32,
    pub ppp: f32,
    pub tex_size: [f32; 2],
    pub flags: u32,
    pub mode: u32,
    pub adj: [f32; 4],
    pub sel: [f32; 4],
    pub m: [f32; 4],
    pub p0: [f32; 4],
    pub p1: [f32; 4],
    pub glow_col: [f32; 4],
    pub area: [f32; 4],
    pub reps: [f32; 4],
    /// The view's turn as cos, sin (QA-0143), 1, 0 when upright.
    pub turn: [f32; 4],
}
pub const F_TILE: u32 = 1;
pub const F_GRID: u32 = 2;
pub const F_SRGB: u32 = 4;
/// The view mirrored left to right (QA-0055): only the drawing on screen, not the pixels.
pub const F_FLIP_X: u32 = 16;
/// The texture is premultiplied by alpha (the GPU layer stack's picture).
pub const F_PREMUL: u32 = 32;

pub struct Pipes {
    pipe: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    groups: Vec<Option<wgpu::BindGroup>>,
}
impl Pipes {
    pub fn new(dev: &wgpu::Device, fmt: wgpu::TextureFormat) -> Self {
        let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint canvas"),
            source: wgpu::ShaderSource::Wgsl(include_str!("canvas.wgsl").into()),
        });
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipe = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paint canvas"),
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
        });
        Self { pipe, bgl, groups: vec![None, None] }
    }
}

pub struct DrawCb {
    pub slot: usize,
    pub u: U,
    pub view: wgpu::TextureView,
}
impl CallbackTrait for DrawCb {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _q: &wgpu::Queue,
        _s: &egui_wgpu::ScreenDescriptor,
        _e: &mut wgpu::CommandEncoder,
        res: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let p = res.get_mut::<Pipes>().expect("paint pipes");
        let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&self.u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &p.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.view) },
            ],
        });
        if p.groups.len() <= self.slot {
            p.groups.resize(self.slot + 1, None);
        }
        p.groups[self.slot] = Some(bg);
        vec![]
    }
    fn paint(&self, _i: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let p = res.get::<Pipes>().expect("paint pipes");
        if let Some(Some(bg)) = p.groups.get(self.slot) {
            rp.set_pipeline(&p.pipe);
            rp.set_bind_group(0, bg, &[]);
            rp.draw(0..3, 0..1);
        }
    }
}
