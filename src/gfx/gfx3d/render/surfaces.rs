//! The triangles of a scene on the graphics card, and the skins that move them.
use super::*;

pub(super) struct GpuMesh {
    pub key: u64,
    pub vb: Option<wgpu::Buffer>,
    pub groups: Vec<Group>,
    pub skin: Option<GpuSkin>,
}
pub(super) struct GpuSkin {
    pub _rest: wgpu::Buffer,
    pub _sk: wgpu::Buffer,
    pub mats: wgpu::Buffer,
    pub bg: wgpu::BindGroup,
    pub n: u32,
    pub hash: u64,
}

impl Renderer {
    pub(super) fn sync_meshes(&mut self, scene: &dyn Scene) {
        let keys: Vec<(usize, u64)> = (0..scene.count()).filter_map(|i| Some((i, scene.surface_key(i)?))).collect();
        let dirty: Vec<(usize, u64)> =
            keys.iter().copied().filter(|(i, key)| self.meshes.get(&scene.id(*i)).is_none_or(|g| g.key != *key)).collect();
        if !dirty.is_empty() {
            let built: Vec<(usize, u64, Surface)> = dirty.par_iter().map(|&(i, key)| (i, key, scene.surface(i))).collect();
            let lim = self.g.device.limits();
            let (max_bind, max_buf) = (lim.max_storage_buffer_binding_size as u64, lim.max_buffer_size);
            let mut replaced = false;
            for (i, key, Surface { vertices: v, groups, skin }) in built {
                let id = scene.id(i);
                if skin.is_none() {
                    if let Some(gm) = self.meshes.get_mut(&id) {
                        if gm.skin.is_none()
                            && gm.vb.as_ref().is_some_and(|b| b.size() == (v.len() * std::mem::size_of::<Vertex>()) as u64)
                            && gm.groups == groups
                        {
                            self.g.queue.write_buffer(gm.vb.as_ref().unwrap(), 0, bytemuck::cast_slice(&v));
                            gm.key = key;
                            continue;
                        }
                    }
                }
                replaced = true;
                let joints = skin.as_ref().map_or(0, |s| s.joints);
                let fits = |n: usize| {
                    let (vb, sv) = (n as u64 * std::mem::size_of::<Vertex>() as u64, n as u64 * std::mem::size_of::<SkinVertex>() as u64);
                    vb.max(sv) <= max_bind.min(max_buf) && joints as u64 * 64 <= max_bind.min(max_buf)
                };
                let mut skinned = skin.as_ref().is_some_and(|s| s.vertices.len() == v.len());
                if skinned && !fits(v.len()) {
                    skinned = false;
                    if self.skin_warned.insert(id) {
                        let name = scene.name(i);
                        if let Ok(mut w) = WARNINGS.lock() {
                            w.push(format!(
                                "\"{name}\" is too large for GPU skinning on this graphics card ({} vertices): shown in rest pose",
                                v.len()
                            ));
                        }
                    }
                }
                let usage = if skinned {
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE
                } else {
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
                };
                let vb = if v.is_empty() {
                    None
                } else {
                    Some(self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("mesh"),
                        contents: bytemuck::cast_slice(&v),
                        usage,
                    }))
                };
                let skin = match (skinned, &vb, skin) {
                    (true, Some(vb), Some(sk)) => Some(self.make_skin(vb, &v, &sk.vertices, joints.max(1))),
                    _ => None,
                };
                self.meshes.insert(id, GpuMesh { key, vb, groups, skin });
            }
            if replaced {
                self.mesh_epoch += 1;
            }
            self.stats.mesh_rebuilds += dirty.len() as u32;
        }
        // Everything with a surface has its mesh by now: any more are of things that went.
        if self.meshes.len() > keys.len() || !dirty.is_empty() {
            let ids: HashSet<u32> = keys.iter().map(|(i, _)| scene.id(*i)).collect();
            let before = self.meshes.len();
            self.meshes.retain(|id, _| ids.contains(id));
            if self.meshes.len() != before {
                self.mesh_epoch += 1;
            }
            let all: HashSet<u32> = (0..scene.count()).map(|i| scene.id(i)).collect();
            self.overlays.retain(|id, _| all.contains(id));
        }
    }

    pub(super) fn make_skin(&self, vb: &wgpu::Buffer, rest: &[Vertex], sk: &[SkinVertex], nj: usize) -> GpuSkin {
        let d = &self.g.device;
        let st = wgpu::BufferUsages::STORAGE;
        let r = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin rest"),
            contents: bytemuck::cast_slice(rest),
            usage: st,
        });
        let k = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin w"),
            contents: bytemuck::cast_slice(sk),
            usage: st,
        });
        let mats = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skin mats"),
            size: (nj * 64) as u64,
            usage: st | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skinbg"),
            layout: &self.bgl_skin,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: r.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: k.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: mats.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: vb.as_entire_binding() },
            ],
        });
        GpuSkin { _rest: r, _sk: k, mats, bg, n: sk.len() as u32, hash: 0 }
    }

    pub(super) fn run_skins(&mut self, scene: &dyn Scene) {
        if !self.meshes.values().any(|m| m.skin.is_some()) {
            return;
        }
        let key = (scene.revision(), self.mesh_epoch);
        if key == self.skin_key {
            return;
        }
        self.skin_key = key;
        let mut enc: Option<wgpu::CommandEncoder> = None;
        for i in 0..scene.count() {
            let Some(gs) = self.meshes.get_mut(&scene.id(i)).and_then(|g| g.skin.as_mut()) else { continue };
            let Some(m) = scene.pose(i, &self.world) else { continue };
            let flat: Vec<[f32; 16]> = m.iter().map(|x| x.to_cols_array()).collect();
            let mut h = 0u64;
            for f in flat.iter().flatten() {
                hash64(&mut h, f.to_bits() as u64);
            }
            let h = h | 1;
            if gs.hash == h {
                continue;
            }
            gs.hash = h;
            if flat.len() as u64 * 64 > gs.mats.size() {
                continue;
            }
            self.g.queue.write_buffer(&gs.mats, 0, bytemuck::cast_slice(&flat));
            let e = enc.get_or_insert_with(|| self.g.device.create_command_encoder(&Default::default()));
            let mut cp = e.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.cs_skin);
            cp.set_bind_group(0, &gs.bg, &[]);
            let groups = gs.n.div_ceil(256).max(1);
            let (gx, gy) = if groups > 65535 { (65535, groups.div_ceil(65535)) } else { (groups, 1) };
            cp.dispatch_workgroups(gx, gy, 1);
        }
        if let Some(e) = enc {
            self.g.queue.submit([e.finish()]);
        }
    }
}
