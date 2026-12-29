//! Draws a booklet (`paper::Mesh`) into a texture egui can show.
use super::paper::{Mesh, Vertex};
use crate::gfx::gfx3d::camera::Cam;
use crate::gfx::gfx3d::target::{COLOR_FORMAT, DEPTH_FORMAT, Target};
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu, wgpu};
use wgpu::util::DeviceExt;

/// Edges are smoothed with this many samples a pixel; every graphics card has it for these formats.
const SAMPLES: u32 = 4;
/// Pages are looked at from the side, where a plain sampler blurs them.
const ANISOTROPY: u16 = 8;

/// A picture at every size it may be drawn, made off the interface thread: over white paper, the largest first.
pub struct Printed {
    levels: Vec<(u32, u32, Vec<u8>)>,
}

impl Printed {
    /// `rgba` made to fit in `side` x `side`; a smaller picture stays as it is.
    pub fn new(w: u32, h: u32, rgba: &[u8], side: u32) -> Option<Printed> {
        let paper: Vec<u8> = crate::imgfmt::over_white(rgba).chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let mut image = image::RgbaImage::from_raw(w, h, paper).filter(|_| w > 0 && h > 0)?;
        let scale = side as f32 / w.max(h) as f32;
        let to = |x: u32, by: f32| ((x as f32 * by).round() as u32).max(1);
        if scale < 1.0 {
            image = image::imageops::thumbnail(&image, to(w, scale), to(h, scale));
        }
        let mut levels = vec![];
        loop {
            let (w, h) = image.dimensions();
            let next = (w > 1 || h > 1).then(|| image::imageops::thumbnail(&image, (w / 2).max(1), (h / 2).max(1)));
            levels.push((w, h, image.into_raw()));
            match next {
                Some(n) => image = n,
                None => return Some(Printed { levels }),
            }
        }
    }
}

/// A picture on the graphics card.
pub struct Skin(wgpu::BindGroup);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    lamp: [f32; 4],
    table: [f32; 4],
    booklet: [f32; 4],
}

/// How the booklet and the table look.
#[derive(Clone, Copy)]
pub struct Look {
    pub table: egui::Color32,
    /// 0 for matt paper, 1 for glossy.
    pub gloss: f32,
}

/// The samples of each pixel, before they become the picture.
struct Samples {
    size: (u32, u32),
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    pages: wgpu::RenderPipeline,
    table: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    scene: wgpu::BindGroup,
    skins: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Paper with nothing on it.
    blank: Skin,
    samples: Option<Samples>,
    target: Option<Target>,
}

impl Renderer {
    pub fn new(gpu: &Gpu) -> Renderer {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("booklet"),
            source: wgpu::ShaderSource::Wgsl(include_str!("booklet.wgsl").into()),
        });
        let scene_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("booklet scene"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let skins = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("booklet page"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("booklet"),
            bind_group_layouts: &[Some(&scene_layout), Some(&skins)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32, 4 => Float32];
        let vertices = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let pipeline = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], topology, solid: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("booklet"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(solid),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pages = pipeline("vs", "fs", &vertices, wgpu::PrimitiveTopology::TriangleList, true);
        let table = pipeline("vs_table", "fs_table", &[], wgpu::PrimitiveTopology::TriangleStrip, false);
        let uniforms = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("booklet scene"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scene = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("booklet scene"),
            layout: &scene_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("booklet page"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let blank = skin_of(gpu, &skins, &sampler, &Printed { levels: vec![(1, 1, vec![255; 4])] });
        Renderer { pages, table, uniforms, scene, skins, sampler, blank, samples: None, target: None }
    }

    pub fn skin(&self, gpu: &Gpu, picture: &Printed) -> Skin {
        skin_of(gpu, &self.skins, &self.sampler, picture)
    }

    /// Draws the booklet as `cam` sees it, `size` pixels large. `skin` gives the picture of a page by its place in the
    /// list given to `pages::faces`; without one the page is blank.
    pub fn draw<'a>(
        &mut self,
        gpu: &Gpu,
        rs: &egui_wgpu::RenderState,
        size: (u32, u32),
        cam: &Cam,
        mesh: &Mesh,
        look: Look,
        skin: impl Fn(usize) -> Option<&'a Skin>,
    ) -> egui::TextureId {
        let size = (size.0.max(1), size.1.max(1));
        let linear = |c: u8| crate::util::color::srgb_to_linear(f32::from(c) / 255.0);
        let lamp = glam::Vec3::new(-0.35, 1.0, -0.45).normalize();
        let uniforms = Uniforms {
            view_proj: cam.view_proj(size.0 as f32 / size.1 as f32).to_cols_array_2d(),
            eye: cam.eye().extend(1.0).to_array(),
            lamp: lamp.extend(0.0).to_array(),
            table: [linear(look.table.r()), linear(look.table.g()), linear(look.table.b()), 1.0],
            booklet: [mesh.middle, mesh.half, super::paper::HEIGHT * 0.5, look.gloss],
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        Target::ensure(&mut self.target, &gpu.device, rs, size);
        if self.samples.as_ref().is_none_or(|s| s.size != size) {
            self.samples = Some(samples(gpu, size));
        }
        let buffer = |label, contents: &[u8], usage| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let vertices = buffer("booklet vertices", bytemuck::cast_slice(&mesh.vertices), wgpu::BufferUsages::VERTEX);
        let indices = buffer("booklet indices", bytemuck::cast_slice(&mesh.indices), wgpu::BufferUsages::INDEX);
        let (Some(target), Some(samples)) = (&self.target, &self.samples) else { unreachable!("both were just made") };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("booklet"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &samples.colour,
                    depth_slice: None,
                    resolve_target: Some(&target.color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(look.table.r()) / 255.0,
                            g: f64::from(look.table.g()) / 255.0,
                            b: f64::from(look.table.b()) / 255.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &samples.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.scene, &[]);
            pass.set_bind_group(1, &self.blank.0, &[]);
            pass.set_pipeline(&self.table);
            pass.draw(0..4, 0..1);
            if !mesh.indices.is_empty() {
                pass.set_pipeline(&self.pages);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                for piece in &mesh.pieces {
                    let skin = piece.picture.and_then(&skin).unwrap_or(&self.blank);
                    pass.set_bind_group(1, &skin.0, &[]);
                    pass.draw_indexed(piece.range.clone(), 0, 0..1);
                }
            }
        }
        gpu.queue.submit([encoder.finish()]);
        target.id
    }

    /// Gives the picture on screen back to egui; call it when the booklet is put away.
    pub fn free(&mut self, rs: &egui_wgpu::RenderState) {
        if let Some(t) = self.target.take() {
            rs.renderer.write().free_texture(&t.id);
        }
    }
}

fn samples(gpu: &Gpu, size: (u32, u32)) -> Samples {
    let make = |label, format| {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        texture.create_view(&Default::default())
    };
    Samples { size, colour: make("booklet samples", COLOR_FORMAT), depth: make("booklet depth", DEPTH_FORMAT) }
}

fn skin_of(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, picture: &Printed) -> Skin {
    let extent = |w, h| wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let (w, h) = picture.levels.first().map_or((1, 1), |l| (l.0, l.1));
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("booklet page"),
        size: extent(w, h),
        mip_level_count: picture.levels.len().max(1) as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // Read as light, so shading and shrinking mix it as light does.
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (k, (w, h, px)) in picture.levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: k as u32, ..texture.as_image_copy() },
            px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(*h) },
            extent(*w, *h),
        );
    }
    let view = texture.create_view(&Default::default());
    Skin(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("booklet page"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    }))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/booklet/render.rs"]
mod tests;
