//! Brush dabs on the picture of a model, painted on the graphics card.
use crate::{gpu::Gpu, modules::SharedTex};
use eframe::wgpu;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Dab {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
}
impl Dab {
    pub fn brush(x: f32, y: f32, size: f32, strength: f32, round: bool) -> Dab {
        let n = size.max(1.0).round();
        let (cx, cy) = if n as i32 % 2 == 1 { (x.floor() + 0.5, y.floor() + 0.5) } else { (x.round(), y.round()) };
        Dab { a: [cx, cy, n * 0.5 + 1e-3, if round { 2.0 } else { 0.0 }], b: [0.0; 4], c: [0.0, 0.0, strength, 0.0] }
    }
    pub fn tri(p: [[f32; 2]; 3], strength: f32) -> Dab {
        Dab { a: [0.0, 0.0, 0.0, 1.0], b: [p[0][0], p[0][1], p[1][0], p[1][1]], c: [p[2][0], p[2][1], strength, 0.0] }
    }
    fn bbox(&self) -> [f32; 4] {
        if self.a[3] == 1.0 {
            let xs = [self.b[0], self.b[2], self.c[0]];
            let ys = [self.b[1], self.b[3], self.c[1]];
            [
                xs.iter().cloned().fold(1e9, f32::min) - 1.0,
                ys.iter().cloned().fold(1e9, f32::min) - 1.0,
                xs.iter().cloned().fold(-1e9, f32::max) + 1.0,
                ys.iter().cloned().fold(-1e9, f32::max) + 1.0,
            ]
        } else {
            [self.a[0] - self.a[2] - 1.0, self.a[1] - self.a[2] - 1.0, self.a[0] + self.a[2] + 1.0, self.a[1] + self.a[2] + 1.0]
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PU {
    dims: [u32; 4],
    color: [f32; 4],
    region: [u32; 4],
    mode: [u32; 4],
}

pub struct PaintPipe {
    pipe: wgpu::ComputePipeline,
    bgl: wgpu::BindGroupLayout,
}
impl PaintPipe {
    pub fn new(g: &Gpu) -> Self {
        let d = &g.device;
        let cs = wgpu::ShaderStages::COMPUTE;
        let e = |b: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: cs,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint"),
            entries: &[
                e(0, wgpu::BufferBindingType::Uniform),
                e(1, wgpu::BufferBindingType::Storage { read_only: true }),
                e(2, wgpu::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/paint.wgsl").into()),
        });
        let pl =
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let pipe = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("paint"),
            layout: Some(&pl),
            module: &m,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        PaintPipe { pipe, bgl }
    }
}

pub struct PaintCanvas {
    pub tex_id: u32,
    pub rev: u32,
    pub w: u32,
    pub h: u32,
    pitch: u32,
    buf: wgpu::Buffer,
    tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub dabs_applied: u64,
    pub blend: u32,
}
impl PaintCanvas {
    pub fn new(g: &Gpu, t: &SharedTex) -> Self {
        let (w, h) = (t.w.max(1), t.h.max(1));
        let pitch = w.div_ceil(64) * 64;
        let d = &g.device;
        let mut data = vec![0u8; (pitch * h * 4) as usize];
        for y in 0..h as usize {
            let s = y * w as usize * 4;
            data[y * pitch as usize * 4..y * pitch as usize * 4 + w as usize * 4].copy_from_slice(&t.rgba[s..s + w as usize * 4]);
        }
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("paintbuf"),
            contents: &data,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        });
        let tex = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("painttex"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        g.queue.write_texture(
            tex.as_image_copy(),
            &t.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&Default::default());
        PaintCanvas { tex_id: t.id, rev: t.rev, w, h, pitch, buf, tex, view, dabs_applied: 0, blend: 0 }
    }
    pub fn apply(&mut self, g: &Gpu, pp: &PaintPipe, dabs: &[Dab], rgb: [f32; 3], erase: bool) {
        if dabs.is_empty() {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (1e9f32, 1e9f32, -1e9f32, -1e9f32);
        for d in dabs {
            let b = d.bbox();
            x0 = x0.min(b[0]);
            y0 = y0.min(b[1]);
            x1 = x1.max(b[2]);
            y1 = y1.max(b[3]);
        }
        let (rx0, ry0) = (x0.floor().max(0.0) as u32, y0.floor().max(0.0) as u32);
        let (rx1, ry1) = ((x1.ceil().max(0.0) as u32).min(self.w), (y1.ceil().max(0.0) as u32).min(self.h));
        if rx1 <= rx0 || ry1 <= ry0 {
            return;
        }
        let d = &g.device;
        let u = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&PU {
                dims: [self.w, self.h, self.pitch, dabs.len() as u32],
                color: [rgb[0], rgb[1], rgb[2], 1.0],
                region: [rx0, ry0, rx1, ry1],
                mode: [erase as u32, self.blend, 0, 0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let db = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(dabs),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pp.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: db.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.buf.as_entire_binding() },
            ],
        });
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&pp.pipe);
            cp.set_bind_group(0, &bg, &[]);
            cp.dispatch_workgroups((rx1 - rx0).div_ceil(8), (ry1 - ry0).div_ceil(8), 1);
        }
        enc.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: (ry0 * self.pitch + rx0) as u64 * 4,
                    bytes_per_row: Some(self.pitch * 4),
                    rows_per_image: Some(ry1 - ry0),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x: rx0, y: ry0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d { width: rx1 - rx0, height: ry1 - ry0, depth_or_array_layers: 1 },
        );
        g.queue.submit([enc.finish()]);
        self.dabs_applied += dabs.len() as u64;
    }
    pub fn read_back(&self, g: &Gpu) -> Vec<u8> {
        let d = &g.device;
        let size = (self.pitch * self.h * 4) as u64;
        let rb = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.buf, 0, &rb, 0, size);
        g.queue.submit([enc.finish()]);
        crate::gfx::gpu::without_padding(&g.read_buffer(&rb), self.pitch * 4, self.w * 4)
    }
}
