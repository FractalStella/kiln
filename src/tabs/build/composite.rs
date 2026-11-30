use glam::Vec3;
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Effects {
    pub exposure: f32, pub contrast: f32, pub saturation: f32, pub tint: [f32; 3],
    pub bloom: f32, pub bloom_from: f32, pub bloom_size: f32,
    pub vignette: f32,
    pub outline: f32, pub outline_colour: [f32; 3],
}
impl Default for Effects { fn default() -> Self { Effects { exposure: 0.0, contrast: 1.0, saturation: 1.0, tint: [1.0; 3], bloom: 0.0, bloom_from: 0.8, bloom_size: 0.03, vignette: 0.0, outline: 0.0, outline_colour: [0.0; 3] } } }
impl Effects { pub fn plain(&self) -> bool { *self == Effects::default() } }

fn blur_axis(src: &[Vec3], w: usize, h: usize, radius: usize, across: bool) -> Vec<Vec3> {
    let mut out = vec![Vec3::ZERO; src.len()];
    let (lines, length) = if across { (h, w) } else { (w, h) };
    let blurred: Vec<Vec<Vec3>> = (0..lines).into_par_iter().map(|line| {
        let at = |i: usize| if across { src[line * w + i] } else { src[i * w + line] };
        let mut sum = Vec3::ZERO; let span = (radius * 2 + 1) as f32;
        let clamp = |i: i64| i.clamp(0, length as i64 - 1) as usize;
        for k in -(radius as i64)..=radius as i64 { sum += at(clamp(k)); }
        (0..length).map(|i| { let v = sum / span; sum += at(clamp(i as i64 + radius as i64 + 1)) - at(clamp(i as i64 - radius as i64)); v }).collect()
    }).collect();
    for (line, values) in blurred.into_iter().enumerate() { for (i, v) in values.into_iter().enumerate() { if across { out[line * w + i] = v; } else { out[i * w + line] = v; } } }
    out
}

pub fn blur(src: &[Vec3], w: usize, h: usize, radius: usize) -> Vec<Vec3> {
    if radius == 0 { return src.to_vec(); }
    let each = (radius / 2).max(1);
    let mut out = src.to_vec();
    for _ in 0..3 { out = blur_axis(&blur_axis(&out, w, h, each, true), w, h, each, false); }
    out
}

pub fn apply(pixels: &mut [[f32; 4]], w: u32, h: u32, e: &Effects, normals: Option<&[Vec3]>, depth: Option<&[f32]>) {
    let (w, h) = (w as usize, h as usize);
    if pixels.len() != w * h || w == 0 { return; }
    if e.bloom > 0.0 {
        let bright: Vec<Vec3> = pixels.par_iter().map(|p| { let c = Vec3::new(p[0], p[1], p[2]); let peak = c.max_element(); if peak > e.bloom_from { c * ((peak - e.bloom_from) / peak.max(1e-4)) } else { Vec3::ZERO } }).collect();
        let radius = ((w.max(h) as f32 * e.bloom_size) as usize).max(1);
        let glow = blur(&bright, w, h, radius); let wide = blur(&glow, w, h, radius * 2);
        pixels.par_iter_mut().enumerate().for_each(|(i, p)| { let add = (glow[i] + wide[i]) * 0.5 * e.bloom; p[0] += add.x; p[1] += add.y; p[2] += add.z; p[3] = (p[3] + add.max_element()).min(1.0); });
    }
    if e.outline > 0.0 {
        if let (Some(normals), Some(depth)) = (normals, depth) {
            let reach = e.outline.round().max(1.0) as i64;
            let edge: Vec<bool> = (0..w * h).into_par_iter().map(|i| {
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                let here = depth[i];
                [(reach, 0), (-reach, 0), (0, reach), (0, -reach)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy); if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 { return false; }
                    let j = (ny * w as i64 + nx) as usize; let there = depth[j];
                    if (here == f32::MAX) != (there == f32::MAX) { return here != f32::MAX; }
                    if here == f32::MAX { return false; }
                    there - here > here * 0.04 + 0.02 || normals[i].dot(normals[j]) < 0.5 && there >= here - 1e-3
                })
            }).collect();
            pixels.par_iter_mut().zip(edge.par_iter()).for_each(|(p, on)| if *on { p[0] = e.outline_colour[0]; p[1] = e.outline_colour[1]; p[2] = e.outline_colour[2]; p[3] = 1.0; });
        }
    }
    let gain = 2f32.powf(e.exposure);
    let (cw, ch) = (w as f32 * 0.5, h as f32 * 0.5);
    pixels.par_iter_mut().enumerate().for_each(|(i, p)| {
        let mut c = Vec3::new(p[0], p[1], p[2]) * gain * Vec3::from(e.tint);
        if e.vignette > 0.0 { let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5); let d = (((x - cw) / cw).powi(2) + ((y - ch) / ch).powi(2)).sqrt() / std::f32::consts::SQRT_2; c *= 1.0 - e.vignette * ((d - 0.35) / 0.65).clamp(0.0, 1.0).powi(2); }
        if e.saturation != 1.0 { let luma = c.dot(Vec3::new(0.2126, 0.7152, 0.0722)); c = Vec3::splat(luma).lerp(c, e.saturation).max(Vec3::ZERO); }
        if e.contrast != 1.0 { let pivot = 0.18; c = ((c / pivot).max(Vec3::ZERO).powf(e.contrast)) * pivot; }
        p[0] = c.x; p[1] = c.y; p[2] = c.z;
    });
}

fn filmic(v: f32) -> f32 { let x = v.max(0.0); ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0) }
fn encode(v: f32) -> u8 { let v = v.clamp(0.0, 1.0); let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }; (s * 255.0).round() as u8 }
fn decode(v: u8) -> f32 { let v = f32::from(v) / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }

pub fn to_bytes(pixels: &[[f32; 4]], tone: bool) -> Vec<u8> {
    pixels.par_iter().flat_map_iter(|p| {
        let a = p[3].clamp(0.0, 1.0); let k = if a > 1e-4 { 1.0 / a } else { 0.0 };
        let c = [0, 1, 2].map(|i| { let v = p[i] * k; encode(if tone { filmic(v) } else { v }) });
        [c[0], c[1], c[2], (a * 255.0).round() as u8].into_iter()
    }).collect()
}

pub fn from_bytes(rgba: &[u8]) -> Vec<[f32; 4]> { rgba.par_chunks_exact(4).map(|c| { let a = f32::from(c[3]) / 255.0; [decode(c[0]) * a, decode(c[1]) * a, decode(c[2]) * a, a] }).collect() }

pub fn on_bytes(rgba: &[u8], w: u32, h: u32, e: &Effects) -> Vec<u8> {
    if e.plain() { return rgba.to_vec(); }
    let mut px = from_bytes(rgba);
    let depth: Vec<f32> = px.iter().map(|p| if p[3] < 0.5 { f32::MAX } else { 1.0 }).collect();
    let normals = vec![Vec3::Z; px.len()];
    apply(&mut px, w, h, e, Some(&normals), Some(&depth));
    to_bytes(&px, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dot(w: usize, h: usize) -> Vec<[f32; 4]> { let mut p = vec![[0.0, 0.0, 0.0, 1.0]; w * h]; p[(h / 2) * w + w / 2] = [30.0, 30.0, 30.0, 1.0]; p }
    #[test] fn bloom_spreads_light_and_keeps_roughly_its_amount() {
        let mut p = dot(64, 64); apply(&mut p, 64, 64, &Effects { bloom: 1.0, ..Default::default() }, None, None);
        assert!(p[32 * 64 + 36][0] > 0.001 && p[0][0] < 0.001);
        let soft = blur(&vec![Vec3::ONE; 100], 10, 10, 4); assert!(soft.iter().all(|v| (v.x - 1.0).abs() < 1e-4));
    }
    #[test] fn colour_controls_and_vignette_and_bytes_round_trip() {
        let grey = |e: &Effects| { let mut p = vec![[0.18, 0.18, 0.18, 1.0]; 81]; apply(&mut p, 9, 9, e, None, None); (p[40], p[0]) };
        assert!((grey(&Effects { exposure: 1.0, ..Default::default() }).0[0] - 0.36).abs() < 1e-4);
        assert!((grey(&Effects { contrast: 2.0, ..Default::default() }).0[0] - 0.18).abs() < 1e-4, "the pivot stays put");
        let v = grey(&Effects { vignette: 1.0, ..Default::default() }); assert!(v.1[0] < v.0[0]);
        let bytes: Vec<u8> = vec![200, 100, 50, 255, 10, 20, 30, 128]; let back = to_bytes(&from_bytes(&bytes), false); assert!(bytes.iter().zip(&back).all(|(a, b)| (i16::from(*a) - i16::from(*b)).abs() <= 1), "{back:?}");
        assert_eq!(on_bytes(&bytes, 2, 1, &Effects::default()), bytes);
    }
    #[test] fn the_outline_follows_the_silhouette() {
        let rgba: Vec<u8> = (0..100).flat_map(|i| { let (x, y) = (i % 10, i / 10); if (3..7).contains(&x) && (3..7).contains(&y) { [255, 255, 255, 255] } else { [0, 0, 0, 0] } }).collect();
        let out = on_bytes(&rgba, 10, 10, &Effects { outline: 1.0, ..Default::default() });
        assert_eq!(&out[(3 * 10 + 3) * 4..(3 * 10 + 3) * 4 + 3], &[0, 0, 0]); assert_eq!(&out[(5 * 10 + 5) * 4..(5 * 10 + 5) * 4 + 3], &[255, 255, 255]); assert_eq!(out[3], 0);
    }
}
