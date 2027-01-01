//! What is left of the 2D compositor after the mixer moved to `crates/gpu`: what only Rig 2D used, and a copy into a smaller
//! version of a picture, which the 3D painting used. It does not compile. Each part goes with its module.
pub mod liq2;
#[cfg(test)]
#[path = "../../../tests/unit/gfx/gpu/mask_fx_test.rs"]
mod mask_fx_test;
pub mod maskmix;
pub mod procs;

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

// Grids with holes, and meshes: the mixer only knows whole grids (`Bend`).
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

// The fields of a layer that the mixer does not know: emboss, multiplied by a colour, several masks (also ones that stay
// where the canvas is), effects.
pub struct DrawLayer<'a> {
    pub shade: [f32; 4],
    pub tint: [f32; 3],
    pub masks: Vec<&'a GpuMask>,
    pub rt_masks: Vec<Arc<GpuMask>>,
    pub fx: Option<crate::screenfx::FxPass>,
}

// How they were drawn.
impl Compositor {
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

    // In `compose_in`, for each layer:
            if let Some(fp) = l.fx.as_ref().filter(|f| matches!(f.kind, crate::screenfx::PassKind::Adjust { .. })) {
                fxr.adjust(&mut enc, &t.stage.tex, &t.scratch, &t.stage.view, &t.back_view, fp, l.opacity, l.blend.index());
                if let Some(m) = l.rt_masks.first() {
                    let g = self.g.clone();
                    self.mmix.get_or_insert_with(|| maskmix::MaskMix::new(&g)).apply(&g, &mut enc, &t.stage.tex, &t.scratch, m);
                }
                continue;
            }
            let Some(bb) = self.layer_bbox(l).and_then(|bb| cut(bb, area)) else { continue };
}
