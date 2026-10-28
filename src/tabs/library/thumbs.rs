//! Thumbnail atlas: one 2048x2048 GPU texture of 128px cells with LRU slot reuse. Static thumbnails are produced on rayon threads (box-filtered, composited over a
//! checker) and uploaded into their cell; animated thumbnails are drawn straight into the cell by the GPU animation shader every frame.
//! Only visible items ever request a cell, so cost is O(visible), independent of library size.
use super::items::Parts;
use crate::{gpu::Gpu, texgen::LabTex};
use eframe::{egui, egui_wgpu, wgpu};
use glam::{Mat4, Vec3};
use std::{collections::HashMap, sync::{mpsc, Arc}};

pub const CELL: u32 = 128;
pub const PAGE: u32 = 2048;
const PER_ROW: u32 = PAGE / CELL;
const SLOTS: usize = (PER_ROW * PER_ROW) as usize;
const MAX_INFLIGHT: usize = 24;

/// (kind tag, id, revision)
pub type TKey = (u8, u32, u64);
pub enum Job { Tex { rgba: Arc<Vec<u8>>, w: u32, h: u32 }, Model(Parts), Flat([f32; 3]) }

#[derive(Clone, Copy)] struct Slot { key: Option<TKey>, ready: bool, used: u64 }

pub struct Atlas {
    gpu: Gpu, pub tex: LabTex, pub id: egui::TextureId, slots: Vec<Slot>, map: HashMap<TKey, usize>, pub frame: u64,
    tx: mpsc::Sender<(usize, TKey, Vec<u8>)>, rx: mpsc::Receiver<(usize, TKey, Vec<u8>)>, inflight: usize,
}

impl Atlas {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let tex = LabTex::new(gpu, PAGE, PAGE);
        let id = rs.renderer.write().register_native_texture(&gpu.device, &tex.view, wgpu::FilterMode::Linear);
        let (tx, rx) = mpsc::channel();
        Atlas { gpu: gpu.clone(), tex, id, slots: vec![Slot { key: None, ready: false, used: 0 }; SLOTS], map: HashMap::new(), frame: 0, tx, rx, inflight: 0 }
    }
    pub fn pending(&self) -> usize { self.inflight }
    pub fn cached(&self) -> usize { self.map.len() }
    /// Call once per frame: uploads finished thumbnails.
    pub fn begin_frame(&mut self) {
        self.frame += 1;
        for (slot, key, px) in self.rx.try_iter().take(48).collect::<Vec<_>>() {
            self.inflight = self.inflight.saturating_sub(1);
            if self.slots[slot].key == Some(key) { self.write(slot, &px); self.slots[slot].ready = true; }
        }
    }
    fn cell_xy(slot: usize) -> (u32, u32) { ((slot as u32 % PER_ROW) * CELL, (slot as u32 / PER_ROW) * CELL) }
    fn write(&self, slot: usize, px: &[u8]) {
        let (x, y) = Self::cell_xy(slot);
        self.gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.tex.tex, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
            px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CELL * 4), rows_per_image: Some(CELL) }, wgpu::Extent3d { width: CELL, height: CELL, depth_or_array_layers: 1 });
    }
    pub fn uv(slot: usize) -> egui::Rect {
        let (x, y) = Self::cell_xy(slot); let p = PAGE as f32; let e = 0.5;
        egui::Rect::from_min_max(egui::pos2((x as f32 + e) / p, (y as f32 + e) / p), egui::pos2(((x + CELL) as f32 - e) / p, ((y + CELL) as f32 - e) / p))
    }
    pub fn pixel_rect(slot: usize) -> [f32; 4] { let (x, y) = Self::cell_xy(slot); [x as f32, y as f32, CELL as f32, CELL as f32] }

    fn alloc(&mut self, key: TKey) -> Option<usize> {
        let slot = match self.slots.iter().position(|s| s.key.is_none()) {
            Some(i) => i,
            None => { let (i, s) = self.slots.iter().enumerate().min_by_key(|(_, s)| s.used)?; if s.used >= self.frame { return None; } i }
        };
        if let Some(old) = self.slots[slot].key.take() { self.map.remove(&old); }
        self.slots[slot] = Slot { key: Some(key), ready: false, used: self.frame }; self.map.insert(key, slot); Some(slot)
    }
    /// Slot holding a finished thumbnail for `key` (refreshes its LRU stamp). Starts generating it when absent.
    pub fn get(&mut self, key: TKey, make: impl FnOnce() -> Job) -> Option<usize> {
        if let Some(&s) = self.map.get(&key) { self.slots[s].used = self.frame; return self.slots[s].ready.then_some(s); }
        if self.inflight >= MAX_INFLIGHT { return None; }
        let slot = self.alloc(key)?; let job = make(); let tx = self.tx.clone(); self.inflight += 1;
        rayon::spawn(move || { let px = match job { Job::Tex { rgba, w, h } => thumb_tex(&rgba, w, h), Job::Model(p) => thumb_model(&p), Job::Flat(c) => thumb_flat(c) }; let _ = tx.send((slot, key, px)); });
        None
    }
    /// A cell reserved for GPU-drawn (animated) content. Returns the slot; `fresh` is true when the caller must draw it.
    pub fn live_slot(&mut self, key: TKey) -> Option<usize> {
        if let Some(&s) = self.map.get(&key) { self.slots[s].used = self.frame; return Some(s); }
        let s = self.alloc(key)?; self.slots[s].ready = true; Some(s)
    }
    pub fn forget_all(&mut self) { self.map.clear(); for s in &mut self.slots { *s = Slot { key: None, ready: false, used: 0 }; } }
}

// ------------------------------------------------------------------------------------------------ pixel work (pure, unit-tested)
/// Box-filter resize of straight RGBA8 (alpha-weighted). Upscaling degenerates to nearest.
pub fn box_scale(src: &[u8], w: u32, h: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (dw, dh) = (dw.max(1), dh.max(1)); let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let y0 = (y as u64 * h as u64 / dh as u64) as u32; let y1 = (((y + 1) as u64 * h as u64 / dh as u64) as u32).max(y0 + 1).min(h);
        let ys = ((y1 - y0) / 8).max(1);
        for x in 0..dw {
            let x0 = (x as u64 * w as u64 / dw as u64) as u32; let x1 = (((x + 1) as u64 * w as u64 / dw as u64) as u32).max(x0 + 1).min(w);
            let xs = ((x1 - x0) / 8).max(1);
            let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            let mut sy = y0; while sy < y1 { let mut sx = x0; while sx < x1 {
                let i = ((sy * w + sx) * 4) as usize; let al = src[i + 3] as u32; r += src[i] as u32 * al; g += src[i + 1] as u32 * al; b += src[i + 2] as u32 * al; a += al; n += 1; sx += xs; } sy += ys; }
            let o = ((y * dw + x) * 4) as usize;
            if a > 0 { out[o] = (r / a) as u8; out[o + 1] = (g / a) as u8; out[o + 2] = (b / a) as u8; out[o + 3] = (a / n.max(1)) as u8; }
        }
    }
    out
}
fn checker(x: u32, y: u32) -> [u8; 3] { if ((x / 16) + (y / 16)) & 1 == 1 { [58, 50, 39] } else { [43, 37, 29] } }
/// 128x128 opaque thumbnail: image fitted (aspect kept) over the checker backdrop.
pub fn thumb_tex(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![255u8; (CELL * CELL * 4) as usize];
    for y in 0..CELL { for x in 0..CELL { let c = checker(x, y); let o = ((y * CELL + x) * 4) as usize; out[o..o + 3].copy_from_slice(&c); } }
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize { return out; }
    let s = (CELL as f32 / w as f32).min(CELL as f32 / h as f32);
    let (dw, dh) = (((w as f32 * s).round() as u32).clamp(1, CELL), ((h as f32 * s).round() as u32).clamp(1, CELL));
    let px = box_scale(rgba, w, h, dw, dh); let (ox, oy) = ((CELL - dw) / 2, (CELL - dh) / 2);
    for y in 0..dh { for x in 0..dw {
        let i = ((y * dw + x) * 4) as usize; let a = px[i + 3] as u32; let o = (((y + oy) * CELL + x + ox) * 4) as usize;
        for k in 0..3 { out[o + k] = ((px[i + k] as u32 * a + out[o + k] as u32 * (255 - a)) / 255) as u8; }
    } }
    out
}
pub fn thumb_flat(c: [f32; 3]) -> Vec<u8> {
    let p = [(c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8, 255];
    (0..CELL * CELL).flat_map(|_| p).collect()
}
/// Software iso render (flat shaded, z-buffered) of a model's parts.
pub fn thumb_model(parts: &[(Arc<crate::tabs::build::emesh::EMesh>, Mat4)]) -> Vec<u8> {
    use crate::tabs::build::emesh::v3;
    let n = CELL as usize; let mut col = vec![[38u8, 32, 26]; n * n]; let mut zb = vec![f32::NEG_INFINITY; n * n];
    let (ya, xa) = (0.62f32, 0.5f32); let (cy, sy, cx, sx) = (ya.cos(), ya.sin(), xa.cos(), xa.sin());
    let rot = |p: Vec3| { let x = p.x * cy + p.z * sy; let z0 = -p.x * sy + p.z * cy; Vec3::new(x, p.y * cx - z0 * sx, p.y * sx + z0 * cx) };
    let mut tris: Vec<([Vec3; 3], f32)> = vec![]; let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let light = Vec3::new(-0.4, 0.8, 0.5).normalize();
    for (m, w) in parts {
        let pv: Vec<Vec3> = m.verts.iter().map(|v| rot(w.transform_point3(v3(*v)))).collect();
        for p in &pv { mn = mn.min(*p); mx = mx.max(*p); }
        for (fi, a, b, c) in m.triangles() {
            let (a, b, c) = (a as usize, b as usize, c as usize); if a >= pv.len() || b >= pv.len() || c >= pv.len() { continue; }
            let nrm = rot(w.transform_vector3(m.face_normal(&m.faces[fi as usize]))); let lit = (nrm.dot(rot(light)) * 0.5 + 0.5).clamp(0.0, 1.0);
            tris.push(([pv[a], pv[b], pv[c]], lit));
        }
    }
    if tris.is_empty() { return thumb_flat([0.15, 0.13, 0.1]); }
    let ext = (mx - mn).max(Vec3::splat(0.01)); let k = (n as f32 - 14.0) / ext.x.max(ext.y); let (ox, oy) = (n as f32 / 2.0 - (mn.x + mx.x) / 2.0 * k, n as f32 / 2.0 + (mn.y + mx.y) / 2.0 * k);
    for (t, lit) in &tris {
        let s: Vec<(f32, f32, f32)> = t.iter().map(|p| (p.x * k + ox, oy - p.y * k, p.z)).collect();
        let (x0, x1) = (s.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (s.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as usize).min(n - 1));
        let (y0, y1) = (s.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (s.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as usize).min(n - 1));
        let d = (s[1].1 - s[2].1) * (s[0].0 - s[2].0) + (s[2].0 - s[1].0) * (s[0].1 - s[2].1); if d.abs() < 1e-6 { continue; }
        let c = [(120.0 + 110.0 * lit) as u8, (104.0 + 96.0 * lit) as u8, (76.0 + 70.0 * lit) as u8];
        for y in y0..=y1 { for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let l0 = ((s[1].1 - s[2].1) * (px - s[2].0) + (s[2].0 - s[1].0) * (py - s[2].1)) / d; let l1 = ((s[2].1 - s[0].1) * (px - s[2].0) + (s[0].0 - s[2].0) * (py - s[2].1)) / d; let l2 = 1.0 - l0 - l1;
            if l0 < -0.01 || l1 < -0.01 || l2 < -0.01 { continue; }
            let z = l0 * s[0].2 + l1 * s[1].2 + l2 * s[2].2; let i = y * n + x; if z > zb[i] { zb[i] = z; col[i] = c; }
        } }
    }
    col.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn box_scale_averages() {
        let mut src = vec![0u8; 4 * 4 * 4]; for p in src.chunks_mut(4) { p.copy_from_slice(&[200, 100, 0, 255]); }
        let o = box_scale(&src, 4, 4, 2, 2); assert_eq!(&o[0..4], &[200, 100, 0, 255]);
        let o = box_scale(&src, 4, 4, 8, 8); assert_eq!(o.len(), 8 * 8 * 4); assert_eq!(&o[0..4], &[200, 100, 0, 255]);
    }
    #[test] fn box_scale_transparent_is_clear() { let o = box_scale(&vec![0u8; 64], 4, 4, 2, 2); assert!(o.iter().all(|v| *v == 0)); }
    #[test] fn thumb_is_cell_sized_and_opaque() {
        let t = thumb_tex(&vec![255u8; 300 * 100 * 4], 300, 100, ); assert_eq!(t.len(), (CELL * CELL * 4) as usize); assert!(t.chunks(4).all(|p| p[3] == 255));
        // wide image is letterboxed: top-left corner shows the checker, centre shows white
        assert_eq!(&t[0..3], &[43, 37, 29]); let c = ((64 * CELL + 64) * 4) as usize; assert_eq!(&t[c..c + 3], &[255, 255, 255]);
    }
    #[test] fn model_thumb_draws_something() {
        let m = Arc::new(crate::tabs::build::emesh::make_box(1.0, 1.0, 1.0)); let t = thumb_model(&[(m, Mat4::IDENTITY)]);
        let bg = [38u8, 32, 26]; assert!(t.chunks(4).filter(|p| p[..3] != bg).count() > 500);
    }
    #[test] fn slot_uv_inside_page() { let r = Atlas::uv(SLOTS - 1); assert!(r.max.x <= 1.0 && r.max.y <= 1.0 && r.min.x > 0.9); }
}
