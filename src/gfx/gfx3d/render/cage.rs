//! Points, edges and faces of the mesh that is edited: drawn over it, and picked by drawing their numbers.
use super::*;
use crate::gfx::gfx3d::mesh::Edge;

pub(super) struct Overlay {
    pub key: u64,
    pub shape: u64,
    pub nv: u32,
    pub ne: u32,
    pub nt: u32,
    pub nf: usize,
    pub vpos: wgpu::Buffer,
    pub _edges: wgpu::Buffer,
    pub _tris: wgpu::Buffer,
    pub vflag: wgpu::Buffer,
    pub eflag: wgpu::Buffer,
    pub fflag: wgpu::Buffer,
    pub ubuf: wgpu::Buffer,
    pub bg: wgpu::BindGroup,
    pub edge_list: Vec<Edge>,
    pub edge_index: Option<HashMap<Edge, u32>>,
    pub flag_key: Option<u64>,
}
impl Overlay {
    pub(super) fn edge_index_lookup(&self, e: Edge) -> Option<u32> {
        match &self.edge_index {
            Some(m) => m.get(&e).copied(),
            None => self.edge_list.binary_search(&e).ok().map(|i| i as u32),
        }
    }
}

impl Renderer {
    pub(super) fn ensure_overlay(&mut self, scene: &dyn Cages, i: usize) {
        let (id, key) = (scene.cage_id(i), scene.cage_key(i));
        if self.overlays.get(&id).is_some_and(|ov| ov.key == key) {
            return;
        }
        let shape = scene.cage_shape(i);
        let vpos = scene.cage_points(i);
        if let Some(ov) = self.overlays.get_mut(&id) {
            if ov.shape == shape && ov.nv as usize == vpos.len() {
                if !vpos.is_empty() {
                    self.g.queue.write_buffer(&ov.vpos, 0, bytemuck::cast_slice(&vpos));
                }
                ov.key = key;
                return;
            }
        }
        let d = &self.g.device;
        let Cage { edges: edge_list, hidden, triangles: tris, faces } = scene.cage(i);
        // A hidden edge keeps its number and is drawn from a point to itself.
        let edges: Vec<[u32; 2]> = edge_list.iter().zip(hidden).map(|(e, hidden)| if hidden { [e.0, e.0] } else { [e.0, e.1] }).collect();
        let mk = |data: &[u8], n: usize| {
            let mut v = data.to_vec();
            if v.is_empty() {
                v = vec![0; n.max(4)];
            }
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ovbuf"),
                contents: &v,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            })
        };
        let (nv, ne, nt) = (vpos.len() as u32, edges.len() as u32, tris.len() as u32);
        let (vb, eb, tb) = (mk(bytemuck::cast_slice(&vpos), 16), mk(bytemuck::cast_slice(&edges), 8), mk(bytemuck::cast_slice(&tris), 16));
        let (vf, ef, ff) = (mk(&[], 4), mk(&vec![0u8; ne as usize * 4], 4), mk(&vec![0u8; faces * 4], 4));
        let vf = if nv > 0 { mk(&vec![0u8; nv as usize * 4], 4) } else { vf };
        let ubuf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ovu"),
            size: std::mem::size_of::<OvU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ovbg"),
            layout: &self.bgl_ov,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: vb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: vf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: eb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: ef.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: tb.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: ff.as_entire_binding() },
            ],
        });
        self.overlays.insert(
            id,
            Overlay {
                key,
                shape,
                nv,
                ne,
                nt,
                nf: faces,
                vpos: vb,
                _edges: eb,
                _tris: tb,
                vflag: vf,
                eflag: ef,
                fflag: ff,
                ubuf,
                bg,
                edge_list,
                edge_index: None,
                flag_key: None,
            },
        );
    }

    pub(super) fn fill_flags(&mut self, scene: &dyn Scene, i: usize) {
        let q = self.g.queue.clone();
        let Some(ov) = self.overlays.get_mut(&scene.id(i)) else { return };
        let key = Some(scene.selection_key());
        if ov.flag_key == key {
            return;
        }
        ov.flag_key = key;
        let marks = scene.marks();
        let mut vf = vec![0u32; ov.nv as usize];
        let mut ef = vec![0u32; ov.ne as usize];
        let mut ff = vec![0u32; ov.nf];
        for v in marks.points {
            if let Some(x) = vf.get_mut(v as usize) {
                *x = 1;
            }
        }
        if !marks.edges.is_empty() {
            let numbers = || ov.edge_list.iter().enumerate().map(|(i, e)| (*e, i as u32)).collect();
            let index = ov.edge_index.get_or_insert_with(numbers);
            for i in marks.edges.iter().filter_map(|e| index.get(e)) {
                ef[*i as usize] = 1;
            }
        }
        for f in marks.faces {
            if let Some(x) = ff.get_mut(f) {
                *x = 1;
            }
        }
        if !vf.is_empty() {
            q.write_buffer(&ov.vflag, 0, bytemuck::cast_slice(&vf));
        }
        if !ef.is_empty() {
            q.write_buffer(&ov.eflag, 0, bytemuck::cast_slice(&ef));
        }
        if !ff.is_empty() {
            q.write_buffer(&ov.fflag, 0, bytemuck::cast_slice(&ff));
        }
    }

    pub(super) fn write_ov_uniform(&self, id: u32, model: Mat4, p0: [f32; 4], hov: [u32; 4]) {
        if let Some(ov) = self.overlays.get(&id) {
            self.g.queue.write_buffer(&ov.ubuf, 0, bytemuck::bytes_of(&OvU { model: model.to_cols_array(), p0, hov }));
        }
    }

    pub fn pick_element(
        &mut self,
        scene: &dyn Cages,
        i: usize,
        world: Mat4,
        kind: PickKind,
        cam: &Cam,
        px: (u32, u32),
        cursor: Vec2,
        rad: f32,
        xray: bool,
    ) -> Option<u32> {
        let obj = scene.cage_id(i);
        self.ensure_overlay(scene, i);
        let (w, h) = (px.0.max(8), px.1.max(8));
        let aspect = w as f32 / h as f32;
        self.ensure_id_tex(w, h);
        let d = &self.g.device;
        let vp = cam.view_proj(aspect);
        let mut gl: Globals = bytemuck::Zeroable::zeroed();
        gl.view_proj = vp.to_cols_array();
        gl.inv_view_proj = vp.inverse().to_cols_array();
        gl.screen = [w as f32, h as f32, 1.0, 1.0];
        let gbuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("idg"),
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
        self.write_ov_uniform(obj, world, [20.0, 12.0, -0.0004, 0.0], [0; 4]);
        let ov = &self.overlays[&obj];
        let (ct, cv, dv, _, _) = self.id_tex.as_ref().unwrap();
        let r = rad.ceil() as u32;
        let (cx, cy) = (cursor.x.round() as i32, cursor.y.round() as i32);
        let (x0, y0) = ((cx - r as i32).max(0) as u32, (cy - r as i32).max(0) as u32);
        let (x1, y1) = (((cx + r as i32 + 1).max(0) as u32).min(w), ((cy + r as i32 + 1).max(0) as u32).min(h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let attempts: &[bool] = if xray { &[true, false] } else { &[true] };
        for &use_depth in attempts {
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("idpass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: cv,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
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
                pass.set_bind_group(0, &g0, &[]);
                pass.set_bind_group(1, &ov.bg, &[]);
                if use_depth && ov.nt > 0 {
                    pass.set_pipeline(&self.id_depth);
                    pass.draw(0..ov.nt * 3, 0..1);
                }
                match kind {
                    PickKind::Vert => {
                        if ov.nv > 0 {
                            pass.set_pipeline(&self.id_pt);
                            pass.draw(0..6, 0..ov.nv);
                        }
                    }
                    PickKind::Edge => {
                        if ov.ne > 0 {
                            pass.set_pipeline(&self.id_ln);
                            pass.draw(0..6, 0..ov.ne);
                        }
                    }
                }
            }
            let (bw, bh) = (x1 - x0, y1 - y0);
            let bpr = (bw * 4 + 255) / 256 * 256;
            let rb = d.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (bpr * bh) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: ct,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &rb,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(bh) },
                },
                wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
            );
            self.g.queue.submit([enc.finish()]);
            let ids = self.read_u32(&rb, bpr, bw, bh);
            let mut cand: HashSet<u32> = HashSet::new();
            for v in ids {
                if v != 0 {
                    cand.insert(v - 1);
                }
            }
            let size = Vec2::new(w as f32, h as f32);
            let proj = |p: u32| Some(cam.project(world.transform_point3(scene.cage_point(i, p)?), size).0);
            let ov = &self.overlays[&obj];
            let best = cand
                .into_iter()
                .filter_map(|c| {
                    let dist = match kind {
                        PickKind::Vert => (proj(c)? - cursor).length(),
                        PickKind::Edge => {
                            let e = ov.edge_list.get(c as usize)?;
                            let (a, b) = (proj(e.0)?, proj(e.1)?);
                            let ab = b - a;
                            let t = ((cursor - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                            (a + ab * t - cursor).length()
                        }
                    };
                    if dist <= rad { Some((c, dist)) } else { None }
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|x| x.0);
            if best.is_some() {
                return best;
            }
        }
        None
    }

    pub fn edge_of(&self, obj: u32, idx: u32) -> Option<(u32, u32)> {
        self.overlays.get(&obj)?.edge_list.get(idx as usize).copied()
    }

    pub(super) fn read_u32(&self, rb: &wgpu::Buffer, bpr: u32, bw: u32, bh: u32) -> Vec<u32> {
        let bytes = crate::gfx::gpu::without_padding(&self.g.read_buffer(rb), bpr, bw * 4);
        debug_assert_eq!(bytes.len(), (bw * bh * 4) as usize);
        bytemuck::pod_collect_to_vec::<u8, u32>(&bytes)
    }

    pub fn box_select(&mut self, scene: &dyn Cages, i: usize, world: Mat4, cam: &Cam, px: (u32, u32), rect_px: [f32; 4]) -> Vec<bool> {
        self.ensure_overlay(scene, i);
        let ov = &self.overlays[&scene.cage_id(i)];
        let n = ov.nv as usize;
        if n == 0 {
            return vec![];
        }
        let d = &self.g.device;
        let aspect = px.0 as f32 / px.1 as f32;
        let mvp = cam.view_proj(aspect) * world;
        let (nx0, nx1) = (rect_px[0] / px.0 as f32 * 2.0 - 1.0, rect_px[2] / px.0 as f32 * 2.0 - 1.0);
        let (ny0, ny1) = (1.0 - rect_px[3] / px.1 as f32 * 2.0, 1.0 - rect_px[1] / px.1 as f32 * 2.0);
        let u = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&BoxU {
                mvp: mvp.to_cols_array(),
                rect: [nx0.min(nx1), ny0.min(ny1), nx0.max(nx1), ny0.max(ny1)],
                n: [n as u32, 0, 0, 0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let out = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let rb = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bgl_cs,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: ov.vpos.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: out.as_entire_binding() },
            ],
        });
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.cs_box);
            cp.set_bind_group(0, &bg, &[]);
            let groups = (n as u32).div_ceil(256);
            let x = groups.min(32768);
            let y = groups.div_ceil(x);
            cp.dispatch_workgroups(x, y, 1);
        }
        enc.copy_buffer_to_buffer(&out, 0, &rb, 0, (n * 4) as u64);
        self.g.queue.submit([enc.finish()]);
        bytemuck::pod_collect_to_vec::<u8, u32>(&self.g.read_buffer(&rb)).iter().map(|v| *v != 0).collect()
    }
}
