use super::{
    anim::Graph,
    lab::{AnimDraw, FMT, Lab, LabTex},
    ui::ACCENT,
};
use eframe::{
    egui,
    egui_wgpu::RenderState,
    wgpu::{self, util::DeviceExt},
};
use egui::{Color32, pos2, vec2};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CubeU {
    ro: [f32; 4],
    fw: [f32; 4],
    rt: [f32; 4],
    up: [f32; 4],
    p: [f32; 4],
    size: [f32; 4],
}

struct Pipe {
    pipe: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    near: wgpu::Sampler,
    lin: wgpu::Sampler,
}
#[derive(Clone, Copy)]
pub struct CubeOpts {
    pub reps: u32,
    pub nearest: bool,
    pub spin: bool,
    pub t: f32,
}
impl Default for CubeOpts {
    fn default() -> Self {
        CubeOpts { reps: 2, nearest: true, spin: true, t: 0.0 }
    }
}

pub struct CubePreview {
    pipe: Option<Pipe>,
    tgt: Option<LabTex>,
    id: Option<egui::TextureId>,
    tile: Option<LabTex>,
    pub yaw: f32,
    pub pitch: f32,
}
impl Default for CubePreview {
    fn default() -> Self {
        CubePreview { pipe: None, tgt: None, id: None, tile: None, yaw: 0.6, pitch: 0.35 }
    }
}

fn mk(lab: &Lab) -> Pipe {
    let d = &lab.gpu.device;
    let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cube"),
        source: wgpu::ShaderSource::Wgsl(include_str!("cube.wgsl").into()),
    });
    let e = |b: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
        binding: b,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cube"),
        entries: &[
            e(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            e(
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            e(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            e(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("cube"),
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });
    let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cube"),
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
    let samp = |f| {
        d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: f,
            min_filter: f,
            ..Default::default()
        })
    };
    Pipe { pipe, bgl, near: samp(wgpu::FilterMode::Nearest), lin: samp(wgpu::FilterMode::Linear) }
}
fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    [v[0] / l, v[1] / l, v[2] / l]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn camera_in_cube_space(yaw: f32, pitch: f32, aspect: f32) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    let eye = [1.95f32, 1.35, 2.45];
    let f = norm([-eye[0], -eye[1], -eye[2]]);
    let r = norm(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    let th = (20.0f32).to_radians().tan();
    let rot = |v: [f32; 3]| {
        let (sy, cy) = (-yaw).sin_cos();
        let a = [cy * v[0] + sy * v[2], v[1], -sy * v[0] + cy * v[2]];
        let (sx, cx) = (-pitch).sin_cos();
        [a[0], cx * a[1] - sx * a[2], sx * a[1] + cx * a[2]]
    };
    (rot(eye), rot(f), rot([r[0] * th * aspect, r[1] * th * aspect, r[2] * th * aspect]), rot([u[0] * th, u[1] * th, u[2] * th]))
}

impl CubePreview {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rs: &RenderState,
        lab: &Lab,
        src: &LabTex,
        o: &CubeOpts,
        graph: Option<&Graph>,
        w_pts: f32,
    ) -> egui::Response {
        let ppp = ui.ctx().pixels_per_point();
        let h_pts = (w_pts * 0.65).round();
        let (px, py) = ((w_pts * ppp).round().clamp(16.0, 2048.0) as u32, (h_pts * ppp).round().clamp(16.0, 2048.0) as u32);
        let (rect, resp) = ui.allocate_exact_size(vec2(px as f32 / ppp, py as f32 / ppp), egui::Sense::click_and_drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            self.yaw += d.x * 0.01;
            self.pitch = (self.pitch + d.y * 0.01).clamp(-1.2, 1.2);
        } else if o.spin {
            self.yaw += ui.input(|i| i.stable_dt).min(0.1) * 0.7;
        }
        if o.spin || resp.dragged() || graph.is_some() {
            ui.ctx().request_repaint();
        }
        if self.pipe.is_none() {
            self.pipe = Some(mk(lab));
        }
        if self.tgt.as_ref().map_or(true, |t| t.w != px || t.h != py) {
            let t = LabTex::new(&lab.gpu, px, py);
            let mut r = rs.renderer.write();
            if let Some(old) = self.id.take() {
                r.free_texture(&old);
            }
            self.id = Some(r.register_native_texture(&lab.gpu.device, &t.view, wgpu::FilterMode::Linear));
            self.tgt = Some(t);
        }
        let animated = graph.is_some_and(|g| g.compile().is_some());
        if animated {
            let s = src.w.min(src.h).clamp(16, 256);
            if self.tile.as_ref().map_or(true, |t| t.w != s) {
                self.tile = Some(LabTex::new(&lab.gpu, s, s));
            }
            let t = self.tile.as_ref().unwrap();
            lab.draw_anim(
                src,
                &t.view,
                &AnimDraw { rect: [0.0, 0.0, s as f32, s as f32], reps: 1.0, t: o.t, layout: 0, rot: 0.0, raw: true, load: false },
                graph,
            );
        }
        let tile_view = if animated { &self.tile.as_ref().unwrap().view } else { &src.view };
        let (ro, fw, rt, up) = camera_in_cube_space(self.yaw, self.pitch, px as f32 / py as f32);
        let u = CubeU {
            ro: [ro[0], ro[1], ro[2], 0.0],
            fw: [fw[0], fw[1], fw[2], 0.0],
            rt: [rt[0], rt[1], rt[2], 0.0],
            up: [up[0], up[1], up[2], 0.0],
            p: [o.reps.max(1) as f32, o.nearest as u32 as f32, 0.7, 0.0],
            size: [px as f32, py as f32, 0.0, 0.0],
        };
        let g = &lab.gpu;
        let pipe = self.pipe.as_ref().unwrap();
        let ub = g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(tile_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&pipe.near) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&pipe.lin) },
            ],
        });
        let tv = &self.tgt.as_ref().unwrap().view;
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cube"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: tv,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&pipe.pipe);
            p.set_bind_group(0, &bg, &[]);
            p.draw(0..3, 0..1);
        }
        g.queue.submit([enc.finish()]);
        ui.painter().image(self.id.unwrap(), rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.5, ACCENT), egui::StrokeKind::Outside);
        resp
    }
    pub fn column(
        &mut self,
        ui: &mut egui::Ui,
        rs: &RenderState,
        lab: &Lab,
        src: &LabTex,
        graph: Option<&Graph>,
        t: f32,
        o: &mut CubeOpts,
        w: f32,
    ) {
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.weak("3D CUBE - drag to rotate");
            o.t = t;
            self.show(ui, rs, lab, src, o, graph, w);
            cube_controls(ui, o);
        });
    }
    #[cfg(test)]
    pub fn free(&mut self, rs: &RenderState) {
        if let Some(id) = self.id.take() {
            rs.renderer.write().free_texture(&id);
        }
        self.tgt = None;
    }
}

pub fn cube_controls(ui: &mut egui::Ui, o: &mut CubeOpts) {
    ui.horizontal(|ui| {
        ui.label("repeat");
        egui::ComboBox::from_id_salt("cube_reps").selected_text(format!("x{}", o.reps)).width(50.0).show_ui(ui, |ui| {
            for n in [1u32, 2, 3, 4, 6] {
                ui.selectable_value(&mut o.reps, n, format!("x{n}"));
            }
        });
        ui.checkbox(&mut o.nearest, "nearest");
        ui.checkbox(&mut o.spin, "spin");
    });
}
