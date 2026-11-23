use super::emesh::{v3, EMesh};
use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Draw, Inflate, Smooth, Flatten, Pinch, Grab }
pub const KINDS: [(Kind, &str, &str); 6] = [(Kind::Draw, "Draw", "Push the surface along its normal (Shift digs in)"), (Kind::Inflate, "Inflate", "Move every point along its own normal"), (Kind::Smooth, "Smooth", "Relax bumps"), (Kind::Flatten, "Flatten", "Pull points onto the average plane under the brush"), (Kind::Pinch, "Pinch", "Draw points together, for creases"), (Kind::Grab, "Grab", "Pick up the surface and drag it")];

#[derive(Clone, Debug)]
pub struct BrushSet { pub kind: Kind, pub radius: f32, pub strength: f32, pub symmetry: bool }
impl Default for BrushSet { fn default() -> Self { BrushSet { kind: Kind::Draw, radius: 0.25, strength: 0.5, symmetry: false } } }

pub fn vertex_normals(m: &EMesh) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; m.verts.len()];
    for f in &m.faces { let fnorm = m.face_normal(f); for v in &f.v { n[*v as usize] += fnorm; } }
    n.iter().map(|x| x.normalize_or_zero()).collect()
}

fn neighbours(m: &EMesh) -> HashMap<u32, Vec<u32>> {
    let mut nb: HashMap<u32, Vec<u32>> = HashMap::new();
    for f in &m.faces { let l = f.v.len(); for i in 0..l { let (a, b) = (f.v[i], f.v[(i + 1) % l]); let e = nb.entry(a).or_default(); if !e.contains(&b) { e.push(b); } let e = nb.entry(b).or_default(); if !e.contains(&a) { e.push(a); } } }
    nb
}

fn falloff(d: f32, r: f32) -> f32 { let t = (1.0 - d / r).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// One brush application in the mesh's local space. `amount` already includes strength and frame time; `invert` is Shift.
pub fn stroke(m: &mut EMesh, center: Vec3, radius: f32, amount: f32, kind: Kind, invert: bool, symmetry: bool) -> usize {
    let mut centers = vec![center]; if symmetry && center.x.abs() > 1e-5 { centers.push(Vec3::new(-center.x, center.y, center.z)); }
    let vn = vertex_normals(m); let nb = if kind == Kind::Smooth { neighbours(m) } else { HashMap::new() }; let old: Vec<Vec3> = if kind == Kind::Smooth { m.verts.iter().map(|p| v3(*p)).collect() } else { vec![] };
    let mut touched = 0; let sign = if invert { -1.0 } else { 1.0 };
    for c in centers {
        let near: Vec<(usize, f32)> = m.verts.iter().enumerate().filter_map(|(i, p)| { let d = (v3(*p) - c).length(); (d < radius).then(|| (i, falloff(d, radius))) }).collect(); if near.is_empty() { continue; }
        let wsum: f32 = near.iter().map(|x| x.1).sum::<f32>().max(1e-6); let avg_n = near.iter().fold(Vec3::ZERO, |a, (i, w)| a + vn[*i] * *w).normalize_or_zero(); let avg_p = near.iter().fold(Vec3::ZERO, |a, (i, w)| a + v3(m.verts[*i]) * *w) / wsum;
        for (i, w) in &near {
            let p = v3(m.verts[*i]); let q = match kind {
                Kind::Draw => p + avg_n * amount * *w * sign,
                Kind::Inflate => p + vn[*i] * amount * *w * sign,
                Kind::Smooth => { let ns = nb.get(&(*i as u32)); match ns { Some(ns) if !ns.is_empty() => { let mean = ns.iter().fold(Vec3::ZERO, |a, j| a + old[*j as usize]) / ns.len() as f32; p + (mean - p) * (amount * 8.0 * *w).min(1.0) } _ => p } }
                Kind::Flatten => { let d = (p - avg_p).dot(avg_n); p - avg_n * d * (amount * 8.0 * *w).min(1.0) }
                Kind::Pinch => { let to = c - p; let tang = to - avg_n * to.dot(avg_n); p + tang * (amount * 3.0 * *w).min(1.0) * sign }
                Kind::Grab => p,
            };
            m.verts[*i] = q.to_array(); touched += 1;
        }
    }
    touched
}

/// Grab: the points near `start` (weights from `falloff`) are moved by `delta` (local space).
pub fn grab_set(m: &EMesh, start: Vec3, radius: f32, symmetry: bool) -> Vec<(usize, f32, bool)> {
    let mut v = vec![]; for (i, p) in m.verts.iter().enumerate() { let d = (v3(*p) - start).length(); if d < radius { v.push((i, falloff(d, radius), false)); } }
    if symmetry { let mir = Vec3::new(-start.x, start.y, start.z); for (i, p) in m.verts.iter().enumerate() { let d = (v3(*p) - mir).length(); if d < radius && !v.iter().any(|x| x.0 == i) { v.push((i, falloff(d, radius), true)); } } }
    v
}
pub fn grab_apply(m: &mut EMesh, base: &[(usize, [f32; 3])], set: &[(usize, f32, bool)], delta: Vec3) { for (i, w, mir) in set { if let Some((_, p0)) = base.iter().find(|b| b.0 == *i) { let d = if *mir { Vec3::new(-delta.x, delta.y, delta.z) } else { delta }; m.verts[*i] = (v3(*p0) + d * *w).to_array(); } } }

#[cfg(test)]
mod tests {
    use super::*;
    fn grid(n: usize) -> EMesh { let mut m = EMesh::default(); for j in 0..=n { for i in 0..=n { m.verts.push([i as f32 / n as f32 - 0.5, 0.0, j as f32 / n as f32 - 0.5]); } } for j in 0..n { for i in 0..n { let a = (j * (n + 1) + i) as u32; m.faces.push(super::super::emesh::Face { v: vec![a, a + 1, a + n as u32 + 2, a + n as u32 + 1], m: None, uv: vec![], c: None, tx: Default::default(), tag: 0 }); } } m }
    #[test] fn brushes_move_the_surface() {
        let mut m = grid(20); let up = vertex_normals(&m)[0].y.abs(); assert!(up > 0.99);
        let n = stroke(&mut m, Vec3::ZERO, 0.2, 0.05, Kind::Draw, false, false); assert!(n > 10); let mid = m.verts.iter().map(|p| p[1].abs()).fold(0.0f32, f32::max); assert!(mid > 0.04, "{mid}");
        let before: f32 = m.verts.iter().map(|p| p[1]).sum(); stroke(&mut m, Vec3::ZERO, 0.2, 0.05, Kind::Draw, true, false); let after: f32 = m.verts.iter().map(|p| p[1]).sum(); assert!((before - after).abs() > 0.1, "shift digs the other way");
        let mut b = grid(20); stroke(&mut b, Vec3::ZERO, 0.2, 0.05, Kind::Draw, false, false); let peak = b.verts.iter().map(|p| p[1].abs()).fold(0.0f32, f32::max); for _ in 0..30 { stroke(&mut b, Vec3::ZERO, 0.25, 0.05, Kind::Smooth, false, false); } let flat = b.verts.iter().map(|p| p[1].abs()).fold(0.0f32, f32::max); assert!(flat < peak * 0.6, "smooth lowers the bump {peak} -> {flat}");
        let mut c = grid(20); stroke(&mut c, Vec3::new(0.2, 0.0, 0.0), 0.15, 0.05, Kind::Draw, false, true); let l = c.verts.iter().filter(|p| p[0] < -0.1 && p[1].abs() > 0.01).count(); assert!(l > 3, "symmetry mirrors the stroke");
        let mut g = grid(20); let set = grab_set(&g, Vec3::ZERO, 0.2, false); let base: Vec<(usize, [f32; 3])> = set.iter().map(|(i, _, _)| (*i, g.verts[*i])).collect(); grab_apply(&mut g, &base, &set, Vec3::new(0.0, 0.3, 0.0)); assert!(g.verts.iter().map(|p| p[1]).fold(0.0f32, f32::max) > 0.25);
    }
}
