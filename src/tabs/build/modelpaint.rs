//! Paint on the 3D model (port of js/modelpaint.js).
//!
//! * [`make_paintable`] = "Make paintable": atlas-unwrap the chosen parts and give them ONE new shared texture + material.
//! * [`uv_at`] turns a BVH ray hit into (texture, texel position) using the face's UVs (auto-projected faces included).
//! * [`PaintCanvas`] is the GPU side: the texture being painted lives in a storage buffer; each frame's brush dabs are stamped by a
//!   compute shader (`shaders/paint.wgsl`) and copied into a sampled texture the viewport shows immediately. The shared (CPU) texture is
//!   read back and updated only at stroke end, so Paint / Library / export see it without per-dab CPU pixel work.
use super::{atlas, emesh::*, model::*, picker::PickHit};
use crate::{gpu::Gpu, tabs::{Shared, SharedTex}};
use eframe::wgpu;
use glam::Vec3;
use std::collections::HashSet;
use wgpu::util::DeviceExt;

/// "Make paintable": unwrap `ids` into one atlas and create the texture + material. Returns (material, texture) ids.
pub fn make_paintable(scene: &mut BuildScene, shared: &mut Shared, ids: &[ObjId], size: u32, name: &str) -> Result<(MatId, u32), String> {
    let ids: HashSet<ObjId> = ids.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())).collect();
    if ids.is_empty() { return Err("Select one or more meshes first".into()); }
    let size = size.clamp(16, 2048);
    let (w, h) = (size, size); let mut px = vec![0u8; (w * h * 4) as usize]; for p in px.chunks_exact_mut(4) { p.copy_from_slice(&[0xc9, 0xc1, 0xae, 255]); }
    let tex = shared.add_texture(name, w, h, px); let tname = shared.texture(tex).map(|t| t.name.clone()).unwrap_or(name.into());
    let mat = scene.new_material(&tname, Some(tex));
    let n = { let mut refs: Vec<&mut Object> = scene.objects.iter_mut().filter(|o| ids.contains(&o.id)).collect();
        let mut items: Vec<(&mut EMesh, P3)> = refs.iter_mut().map(|o| { let s = o.scl; (o.mesh_mut(), s) }).collect();
        let n = atlas::unwrap_atlas(&mut items, size, 1.0); for (m, _) in items.iter_mut() { for f in m.faces.iter_mut() { f.m = Some(mat); } } n };
    scene.touch(); let _ = n; Ok((mat, tex))
}

/// Where a pick hit lands in its texture: `(texture id, texel x, texel y, width, height)` (texel y counted from the top, like the JS canvas).
#[derive(Clone, Copy, Debug)]
pub struct TexHit { pub tex: u32, pub x: f32, pub y: f32, pub w: u32, pub h: u32, pub face: usize, pub obj: ObjId }

pub fn face_uvs(o: &Object, fi: usize, tex_dims: Option<(u32, u32)>, texel: f32) -> Vec<[f32; 2]> {
    let f = &o.mesh.faces[fi]; if f.tx.auto { let (w, h) = tex_dims.unwrap_or((64, 64)); project_face(&o.mesh, f, o.scl, w, h, texel) } else { f.uv.clone() }
}
pub fn uv_at(scene: &BuildScene, shared: &Shared, hit: &PickHit) -> Option<TexHit> {
    let o = scene.obj(hit.id)?; let fi = hit.face? as usize; let f = o.mesh.faces.get(fi)?; let m = scene.mat(f.m?)?; let t = shared.texture(m.tex?)?;
    let lp = scene.world_of(hit.id).inverse().transform_point3(hit.point); let uv = face_uvs(o, fi, Some((t.w, t.h)), scene.texel);
    // fan triangle containing (or nearest to) the point
    let (mut best, mut bb) = (f32::NEG_INFINITY, [1.0, 0.0, 0.0]); let mut tri = (0usize, 1usize, 2usize);
    for i in 1..f.v.len().saturating_sub(1) {
        let (a, b, c) = (v3(o.mesh.verts[f.v[0] as usize]), v3(o.mesh.verts[f.v[i] as usize]), v3(o.mesh.verts[f.v[i + 1] as usize]));
        let (e1, e2, d) = (b - a, c - a, lp - a); let (d11, d12, d22, d1, d2) = (e1.dot(e1), e1.dot(e2), e2.dot(e2), d.dot(e1), d.dot(e2)); let det = d11 * d22 - d12 * d12; if det.abs() < 1e-14 { continue; }
        let (s, t) = ((d1 * d22 - d2 * d12) / det, (d2 * d11 - d1 * d12) / det); let bary = [1.0 - s - t, s, t]; let mn = bary[0].min(bary[1]).min(bary[2]);
        if mn > best { best = mn; bb = bary; tri = (0, i, i + 1); }
    }
    let u = bb[0] * uv[tri.0][0] + bb[1] * uv[tri.1][0] + bb[2] * uv[tri.2][0]; let v = bb[0] * uv[tri.0][1] + bb[1] * uv[tri.1][1] + bb[2] * uv[tri.2][1];
    Some(TexHit { tex: t.id, x: u * t.w as f32, y: (1.0 - v) * t.h as f32, w: t.w, h: t.h, face: fi, obj: hit.id })
}

/// One brush stamp. `kind`: 0 square (pixel brush, like the JS), 2 round, 1 = filled triangle `(p0, p1, p2)` in texel space (fill-face tool).
#[repr(C)] #[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Dab { a: [f32; 4], b: [f32; 4], c: [f32; 4] }
impl Dab {
    /// Brush of `size` px (diameter) centred on texel position (x, y); odd sizes snap to the pixel centre, even sizes to the pixel corner.
    pub fn brush(x: f32, y: f32, size: f32, strength: f32, round: bool) -> Dab {
        let n = size.max(1.0).round(); let (cx, cy) = if n as i32 % 2 == 1 { (x.floor() + 0.5, y.floor() + 0.5) } else { (x.round(), y.round()) };
        Dab { a: [cx, cy, n * 0.5 + 1e-3, if round { 2.0 } else { 0.0 }], b: [0.0; 4], c: [0.0, 0.0, strength, 0.0] }
    }
    pub fn tri(p: [[f32; 2]; 3], strength: f32) -> Dab { Dab { a: [0.0, 0.0, 0.0, 1.0], b: [p[0][0], p[0][1], p[1][0], p[1][1]], c: [p[2][0], p[2][1], strength, 0.0] } }
    fn bbox(&self) -> [f32; 4] {
        if self.a[3] == 1.0 { let xs = [self.b[0], self.b[2], self.c[0]]; let ys = [self.b[1], self.b[3], self.c[1]]; [xs.iter().cloned().fold(1e9, f32::min) - 1.0, ys.iter().cloned().fold(1e9, f32::min) - 1.0, xs.iter().cloned().fold(-1e9, f32::max) + 1.0, ys.iter().cloned().fold(-1e9, f32::max) + 1.0] }
        else { [self.a[0] - self.a[2] - 1.0, self.a[1] - self.a[2] - 1.0, self.a[0] + self.a[2] + 1.0, self.a[1] + self.a[2] + 1.0] }
    }
}

#[repr(C)] #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PU { dims: [u32; 4], color: [f32; 4], region: [u32; 4], mode: [u32; 4] }

pub struct PaintPipe { pipe: wgpu::ComputePipeline, bgl: wgpu::BindGroupLayout }
impl PaintPipe {
    pub fn new(g: &Gpu) -> Self {
        let d = &g.device; let cs = wgpu::ShaderStages::COMPUTE;
        let e = |b: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry { binding: b, visibility: cs, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("paint"), entries: &[e(0, wgpu::BufferBindingType::Uniform), e(1, wgpu::BufferBindingType::Storage { read_only: true }), e(2, wgpu::BufferBindingType::Storage { read_only: false })] });
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("paint"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/paint.wgsl").into()) });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let pipe = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("paint"), layout: Some(&pl), module: &m, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        PaintPipe { pipe, bgl }
    }
}

/// A texture being painted on the GPU.
pub struct PaintCanvas { pub tex_id: u32, pub rev: u32, pub w: u32, pub h: u32, pitch: u32, buf: wgpu::Buffer, tex: wgpu::Texture, pub view: wgpu::TextureView, pub dabs_applied: u64 }
impl PaintCanvas {
    pub fn new(g: &Gpu, t: &SharedTex) -> Self {
        let (w, h) = (t.w.max(1), t.h.max(1)); let pitch = w.div_ceil(64) * 64; let d = &g.device;
        let mut data = vec![0u8; (pitch * h * 4) as usize]; for y in 0..h as usize { let s = y * w as usize * 4; data[y * pitch as usize * 4..y * pitch as usize * 4 + w as usize * 4].copy_from_slice(&t.rgba[s..s + w as usize * 4]); }
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("paintbuf"), contents: &data, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST });
        let tex = d.create_texture(&wgpu::TextureDescriptor { label: Some("painttex"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        g.queue.write_texture(tex.as_image_copy(), &t.rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let view = tex.create_view(&Default::default()); PaintCanvas { tex_id: t.id, rev: t.rev, w, h, pitch, buf, tex, view, dabs_applied: 0 }
    }
    /// Stamp `dabs` (in order) with colour `rgb` (sRGB 0..1). One compute dispatch over the batch's bounding box + one region copy into the sampled texture.
    pub fn apply(&mut self, g: &Gpu, pp: &PaintPipe, dabs: &[Dab], rgb: [f32; 3], erase: bool) {
        if dabs.is_empty() { return; }
        let (mut x0, mut y0, mut x1, mut y1) = (1e9f32, 1e9f32, -1e9f32, -1e9f32); for d in dabs { let b = d.bbox(); x0 = x0.min(b[0]); y0 = y0.min(b[1]); x1 = x1.max(b[2]); y1 = y1.max(b[3]); }
        let (rx0, ry0) = (x0.floor().max(0.0) as u32, y0.floor().max(0.0) as u32); let (rx1, ry1) = ((x1.ceil().max(0.0) as u32).min(self.w), (y1.ceil().max(0.0) as u32).min(self.h)); if rx1 <= rx0 || ry1 <= ry0 { return; }
        let d = &g.device;
        let u = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&PU { dims: [self.w, self.h, self.pitch, dabs.len() as u32], color: [rgb[0], rgb[1], rgb[2], 1.0], region: [rx0, ry0, rx1, ry1], mode: [erase as u32, 0, 0, 0] }), usage: wgpu::BufferUsages::UNIFORM });
        let db = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(dabs), usage: wgpu::BufferUsages::STORAGE });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pp.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: db.as_entire_binding() }, wgpu::BindGroupEntry { binding: 2, resource: self.buf.as_entire_binding() }] });
        let mut enc = d.create_command_encoder(&Default::default());
        { let mut cp = enc.begin_compute_pass(&Default::default()); cp.set_pipeline(&pp.pipe); cp.set_bind_group(0, &bg, &[]); cp.dispatch_workgroups((rx1 - rx0).div_ceil(8), (ry1 - ry0).div_ceil(8), 1); }
        enc.copy_buffer_to_texture(wgpu::TexelCopyBufferInfo { buffer: &self.buf, layout: wgpu::TexelCopyBufferLayout { offset: (ry0 * self.pitch + rx0) as u64 * 4, bytes_per_row: Some(self.pitch * 4), rows_per_image: Some(ry1 - ry0) } },
            wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: 0, origin: wgpu::Origin3d { x: rx0, y: ry0, z: 0 }, aspect: wgpu::TextureAspect::All }, wgpu::Extent3d { width: rx1 - rx0, height: ry1 - ry0, depth_or_array_layers: 1 });
        g.queue.submit([enc.finish()]); self.dabs_applied += dabs.len() as u64;
    }
    /// Read the painted pixels back (tightly packed RGBA8).
    pub fn read_back(&self, g: &Gpu) -> Vec<u8> {
        let d = &g.device; let size = (self.pitch * self.h * 4) as u64;
        let rb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = d.create_command_encoder(&Default::default()); enc.copy_buffer_to_buffer(&self.buf, 0, &rb, 0, size); g.queue.submit([enc.finish()]);
        let slice = rb.slice(..); let (tx, rx) = std::sync::mpsc::channel(); slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
        let _ = d.poll(wgpu::PollType::wait_indefinitely()); let _ = rx.recv();
        let data = slice.get_mapped_range().unwrap(); let mut out = Vec::with_capacity((self.w * self.h * 4) as usize);
        for y in 0..self.h as usize { let s = y * self.pitch as usize * 4; out.extend_from_slice(&data[s..s + self.w as usize * 4]); } drop(data); rb.unmap(); out
    }
}

/// World-space mirror (about the plane x = `cx`) of a hit: returns a ray that re-hits the mirrored surface point, as in the JS `mirrorHit`.
pub fn mirror_ray(hit: &PickHit, cx: f32) -> (Vec3, Vec3) {
    let mut p = hit.point; let mut n = hit.normal; p.x = 2.0 * cx - p.x; n.x = -n.x; (p + n * 0.15, -n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn make_paintable_assigns_unique_uvs_and_a_material() {
        let mut s = BuildScene::default(); let mut sh = Shared::default(); let a = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0)); let b = s.add_mesh_object("b", make_cylinder(0.5, 1.0, 8, true, true, None));
        let (m, t) = make_paintable(&mut s, &mut sh, &[a, b], 128, "skin").unwrap(); assert_eq!(sh.texture(t).unwrap().w, 128); assert_eq!(s.mat(m).unwrap().tex, Some(t));
        for id in [a, b] { assert!(s.obj(id).unwrap().mesh.faces.iter().all(|f| f.m == Some(m) && !f.tx.auto)); }
    }
    #[test] fn uv_lookup_on_a_box_face() {
        let mut s = BuildScene::default(); let mut sh = Shared::default(); let a = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0)); let (_, _) = make_paintable(&mut s, &mut sh, &[a], 64, "skin").unwrap();
        let hit = PickHit { id: a, face: Some(0), point: s.obj(a).unwrap().mesh.face_center(&s.obj(a).unwrap().mesh.faces[0]).to_array().into(), normal: Vec3::Y, t: 1.0 };
        let th = uv_at(&s, &sh, &hit).unwrap(); assert!(th.x > 0.0 && th.x < 64.0 && th.y > 0.0 && th.y < 64.0, "{th:?}");
    }
}
