//! Materials and textures on the graphics card.
use super::*;

pub(super) struct TexGpu {
    pub rev: u32,
    pub w: u32,
    pub h: u32,
    pub view: wgpu::TextureView,
}
pub(super) struct MatGpu {
    pub ubuf: wgpu::Buffer,
    pub bg: wgpu::BindGroup,
    pub alpha: AlphaMode,
    pub double: bool,
    pub custom: Option<custom::Custom>,
    pub dynu: Option<custom::DynU>,
}

impl Renderer {
    pub(super) fn make_mat(&self, m: &Material, tex: Option<&TexGpu>, tint: [f32; 3]) -> MatGpu {
        let bump = m.normal.and_then(|n| self.textures.get(&n.0));
        let c = lin3(if m.id == 0 { tint } else { m.color });
        let e = lin3(m.emissive);
        let u = MatU {
            color: [c[0], c[1], c[2], m.cutoff],
            emis: [
                e[0] * m.emissive_strength,
                e[1] * m.emissive_strength,
                e[2] * m.emissive_strength,
                match m.alpha {
                    AlphaMode::Opaque => 0.0,
                    AlphaMode::Cutout => 1.0,
                    AlphaMode::Blend => 2.0,
                },
            ],
            flags: [
                m.unlit as u32 as f32,
                if bump.is_some() { m.normal.map_or(0.0, |n| n.1.max(0.0)) } else { 0.0 },
                m.roughness,
                m.metallic,
            ],
            coat: [m.coat.clearcoat, m.coat.clearcoat_rough, m.coat.transmission, m.coat.ior],
            tint: {
                let t = lin3(m.coat.specular_tint);
                [t[0], t[1], t[2], m.coat.specular]
            },
            maps: {
                let orm = self.packed.contains_key(&m.id);
                [
                    if orm { 1.0 } else { 0.0 },
                    if orm && m.maps[material::HEIGHT].is_some() { m.coat.height_scale } else { 0.0 },
                    if orm && m.maps[material::OCCLUSION].is_some() { 1.0 } else { 0.0 },
                    0.0,
                ]
            },
        };
        let ubuf = self.g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mat"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = tex.map(|t| &t.view).unwrap_or(&self.dummy_tex);
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("matbg"),
            layout: &self.bgl_mat,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(bump.map(|t| &t.view).unwrap_or(&self.dummy_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(self.packed.get(&m.id).map(|p| &p.1.view).unwrap_or(&self.dummy_tex)),
                },
            ],
        });
        MatGpu {
            ubuf,
            bg,
            alpha: if m.coat.transmission > 0.0 { AlphaMode::Blend } else { m.alpha },
            double: m.double_sided,
            custom: None,
            dynu: None,
        }
    }

    pub(super) fn upload_texture(&self, t: &crate::modules::SharedTex) -> TexGpu {
        let (mut w, mut h) = (t.w.max(1), t.h.max(1));
        let mut data: Vec<u8> = Vec::new();
        let mut level = t.rgba.as_ref().clone();
        let mut levels = 0u32;
        loop {
            data.extend_from_slice(&level);
            levels += 1;
            if w == 1 && h == 1 {
                break;
            }
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let src = level;
            level = (0..nh)
                .into_par_iter()
                .flat_map_iter(|y| {
                    let src = &src;
                    (0..nw).flat_map(move |x| {
                        let mut acc = [0u32; 4];
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                                let i = ((sy * w + sx) * 4) as usize;
                                for c in 0..4 {
                                    acc[c] += src[i + c] as u32;
                                }
                            }
                        }
                        (0..4).map(move |c| (acc[c] / 4) as u8)
                    })
                })
                .collect();
            w = nw;
            h = nh;
        }
        let tex = self.g.device.create_texture_with_data(
            &self.g.queue,
            &wgpu::TextureDescriptor {
                label: Some("btex"),
                size: wgpu::Extent3d { width: t.w.max(1), height: t.h.max(1), depth_or_array_layers: 1 },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &data,
        );
        TexGpu { rev: t.rev, w: t.w, h: t.h, view: tex.create_view(&Default::default()) }
    }

    pub(super) fn sync_materials(&mut self, scene: &dyn Scene) {
        let mut sig = self.refresh_sources(scene.materials());
        for m in scene.materials() {
            if let Some(sid) = &m.shader {
                for b in sid.bytes() {
                    hash64(&mut sig, b as u64);
                }
            }
            hash64(&mut sig, m.id as u64);
            hash64(&mut sig, m.texture.unwrap_or(0) as u64);
            for c in m.color.iter().chain(&m.emissive) {
                hash64(&mut sig, c.to_bits() as u64);
            }
            hash64(
                &mut sig,
                m.unlit as u64 | (m.alpha as u64) << 1 | (m.double_sided as u64) << 3 | (m.emissive_strength.to_bits() as u64) << 8,
            );
            hash64(&mut sig, m.cutoff.to_bits() as u64);
            hash64(&mut sig, (m.roughness.to_bits() as u64) << 32 | m.metallic.to_bits() as u64);
            if let Some((t, strength)) = m.normal.and_then(|n| Some((scene.texture(n.0)?, n.1))) {
                hash64(&mut sig, t.id as u64 + 7);
                hash64(&mut sig, t.rev as u64);
                hash64(&mut sig, strength.to_bits() as u64);
            }
            if !m.coat.plain() {
                for v in [m.coat.clearcoat, m.coat.clearcoat_rough, m.coat.transmission, m.coat.ior, m.coat.specular, m.coat.height_scale]
                    .iter()
                    .chain(&m.coat.specular_tint)
                {
                    hash64(&mut sig, v.to_bits() as u64 + 3);
                }
            }
            for (kind, map) in (0u64..).zip(m.maps) {
                if let Some(t) = map.and_then(|t| scene.texture(t)) {
                    hash64(&mut sig, ((t.id as u64) << 32) | t.rev as u64 | kind << 60);
                }
            }
            if let Some(t) = m.texture.and_then(|t| scene.texture(t)) {
                hash64(&mut sig, t.rev as u64);
                hash64(&mut sig, (t.w as u64) << 32 | t.h as u64);
            }
        }
        let pano = scene.environment().panorama().filter(|t| scene.texture(*t).is_some());
        if let Some(t) = pano.and_then(|t| scene.texture(t)) {
            hash64(&mut sig, t.id as u64 + 1);
            hash64(&mut sig, t.rev as u64);
        }
        if sig == self.mat_sig && self.mats_valid {
            return;
        }
        self.mat_sig = sig;
        self.mats_valid = true;
        for m in scene.materials() {
            for t in m.plain_textures().filter_map(|t| scene.texture(t)) {
                if self.textures.get(&t.id).map(|g| g.rev != t.rev).unwrap_or(true) {
                    let g = self.upload_texture(t);
                    self.textures.insert(t.id, g);
                }
            }
        }
        if let Some(t) = pano.and_then(|t| scene.texture(t)) {
            if self.textures.get(&t.id).map(|g| g.rev != t.rev).unwrap_or(true) {
                let g = self.upload_texture(t);
                self.textures.insert(t.id, g);
            }
        }
        let used: HashSet<u32> = scene.materials().iter().flat_map(Material::plain_textures).chain(pano).collect();
        self.textures.retain(|id, _| used.contains(id));
        let mut packed = std::mem::take(&mut self.packed);
        packed.retain(|id, _| scene.materials().iter().any(|m| m.id == *id && m.maps.iter().any(Option::is_some)));
        for m in scene.materials() {
            let maps = m.maps.map(|t| scene.texture(t?));
            if maps.iter().all(Option::is_none) {
                packed.remove(&m.id);
                continue;
            }
            let mut want = 0xcbf29ce484222325u64;
            for t in &maps {
                hash64(&mut want, t.map_or(0, |t| ((t.id as u64) << 32) | t.rev as u64));
            }
            if packed.get(&m.id).is_some_and(|p| p.0 == want) {
                continue;
            }
            if let Some((w, h, px)) = material::pack_maps(maps) {
                let picture = crate::modules::SharedTex {
                    id: 0,
                    name: String::new(),
                    w,
                    h,
                    rgba: std::sync::Arc::new(px),
                    rev: 1,
                    tags: Default::default(),
                };
                let made = self.upload_texture(&picture);
                packed.insert(m.id, (want, made));
            }
        }
        self.packed = packed;
        let sky_key = pano.and_then(|t| scene.texture(t)).map_or(0, |t| ((t.id as u64) << 32) | t.rev as u64);
        if sky_key != self.sh_key {
            self.sh_key = sky_key;
            self.sh = pano.and_then(|t| scene.texture(t)).map_or([[0.0; 4]; 9], |t| material::harmonics(t.w, t.h, &t.rgba, 1.0));
        }
        let mut mats: HashMap<u32, MatGpu> = HashMap::new();
        for m in scene.materials() {
            let tg = m.texture.and_then(|t| self.textures.get(&t));
            let tgp = tg.map(|t| TexGpu { rev: t.rev, w: t.w, h: t.h, view: t.view.clone() });
            let mg = match self.make_custom_mat(m, tgp.as_ref()) {
                Some(c) => c,
                None => self.make_mat(m, tgp.as_ref(), [1.0; 3]),
            };
            mats.insert(m.id, mg);
        }
        self.pano_mat = pano.map(|t| {
            let tg = self.textures.get(&t);
            let tgp = tg.map(|g| TexGpu { rev: g.rev, w: g.w, h: g.h, view: g.view.clone() });
            self.make_mat(&Material::new(0, Some(t)), tgp.as_ref(), [1.0; 3])
        });
        self.x.animating = mats.values().any(|m| m.dynu.is_some());
        self.x.mat_gen += 1;
        self.mats = mats;
    }
}
