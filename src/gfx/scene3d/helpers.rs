use super::model::*;
use glam::{Mat4, Vec3};
use std::collections::HashSet;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct HVert {
    pub pos: [f32; 3],
    pub col: [f32; 4],
}
#[derive(Default)]
pub struct HelperGeo {
    pub lines: Vec<HVert>,
    pub tris: Vec<HVert>,
    pub lines_top: Vec<HVert>,
    pub tris_top: Vec<HVert>,
}

pub const HOT: [f32; 4] = [1.0, 0.54, 0.16, 1.0];
fn lin_to_display(c: [f32; 3]) -> [f32; 4] {
    [c[0], c[1], c[2], 1.0]
}
pub fn line(v: &mut Vec<HVert>, a: Vec3, b: Vec3, c: [f32; 4]) {
    v.push(HVert { pos: a.to_array(), col: c });
    v.push(HVert { pos: b.to_array(), col: c });
}
pub fn tri(v: &mut Vec<HVert>, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]) {
    for p in [a, b, c] {
        v.push(HVert { pos: p.to_array(), col });
    }
}
fn shade(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

fn octa(v: &mut Vec<HVert>, m: &Mat4, r: f32, c: [f32; 4]) {
    let p = |x: f32, y: f32, z: f32| m.transform_point3(Vec3::new(x, y, z) * r);
    let (px, nx, py, ny, pz, nz) =
        (p(1.0, 0.0, 0.0), p(-1.0, 0.0, 0.0), p(0.0, 1.0, 0.0), p(0.0, -1.0, 0.0), p(0.0, 0.0, 1.0), p(0.0, 0.0, -1.0));
    for (a, b, d, k) in [
        (py, pz, px, 1.0),
        (py, px, nz, 0.9),
        (py, nz, nx, 0.8),
        (py, nx, pz, 0.85),
        (ny, px, pz, 0.6),
        (ny, nz, px, 0.55),
        (ny, nx, nz, 0.5),
        (ny, pz, nx, 0.65),
    ] {
        tri(v, a, b, d, shade(c, k));
    }
}
fn circle(v: &mut Vec<HVert>, m: &Mat4, axis: usize, r: f32, c: [f32; 4]) {
    let n = 40;
    let pt = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, co) = (a.sin() * r, a.cos() * r);
        m.transform_point3(match axis {
            0 => Vec3::new(0.0, co, s),
            1 => Vec3::new(co, 0.0, s),
            _ => Vec3::new(co, s, 0.0),
        })
    };
    for i in 0..n {
        line(v, pt(i), pt(i + 1), c);
    }
}
fn axes(v: &mut Vec<HVert>, m: &Mat4, l: f32) {
    let o = m.transform_point3(Vec3::ZERO);
    line(v, o, m.transform_point3(Vec3::X * l), [1.0, 0.25, 0.2, 1.0]);
    line(v, o, m.transform_point3(Vec3::Y * l), [0.3, 0.9, 0.3, 1.0]);
    line(v, o, m.transform_point3(Vec3::Z * l), [0.3, 0.5, 1.0, 1.0]);
}
/// Where a bone is widest, as a share of its length.
const BONE_PEAK: f32 = 0.2;
fn bone_peak_width(len: f32) -> f32 {
    (0.12 * len).min(0.18)
}
/// Half the width a bone is drawn with, `along` (0 to 1) of the way to its tip.
pub fn bone_width(len: f32, along: f32) -> f32 {
    bone_peak_width(len) * if along < BONE_PEAK { along / BONE_PEAK } else { (1.0 - along) / (1.0 - BONE_PEAK) }
}
pub fn bone_shape(len: f32) -> ([Vec3; 6], [[usize; 3]; 8]) {
    let l = len.max(0.02);
    let w = bone_peak_width(l);
    let r = l * BONE_PEAK;
    (
        [Vec3::ZERO, Vec3::new(w, r, 0.0), Vec3::new(0.0, r, w), Vec3::new(-w, r, 0.0), Vec3::new(0.0, r, -w), Vec3::new(0.0, l, 0.0)],
        [[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4], [5, 1, 2], [5, 2, 3], [5, 3, 4], [5, 4, 1]],
    )
}

pub fn build_helpers(s: &BuildScene, world: &[Mat4], vis: &[bool], selected: &HashSet<ObjId>, colliders: bool) -> HelperGeo {
    let mut g = HelperGeo::default();
    for (i, o) in s.objects.iter().enumerate() {
        if vis[i] && o.cutter {
            let c = [1.0, 0.28, 0.22, 1.0];
            for f in &o.mesh.faces {
                let p: Vec<Vec3> = f.v.iter().map(|v| world[i].transform_point3(Vec3::from(o.mesh.verts[*v as usize]))).collect();
                for k in 0..p.len() {
                    line(&mut g.lines_top, p[k], p[(k + 1) % p.len()], c);
                }
            }
            continue;
        }
        if vis[i] && o.is_mesh() && (o.collision.role() == 2 || (colliders && o.collision.role() == 1)) {
            let col = if o.collision.role() == 2 { [0.35, 1.0, 0.55, 0.95] } else { [0.35, 1.0, 0.55, 0.45] };
            for f in &o.mesh.faces {
                let p: Vec<Vec3> = f.v.iter().map(|v| world[i].transform_point3(Vec3::from(o.mesh.verts[*v as usize]))).collect();
                for k in 0..p.len() {
                    line(&mut g.lines, p[k], p[(k + 1) % p.len()], col);
                }
            }
        }
        if vis[i] && o.is_mesh() && !o.mesh.verts.is_empty() {
            if let Some(f) = &o.fog {
                let (mn, mx) = BuildScene::local_bounds(o);
                let c = [f.color[0], f.color[1], f.color[2], 0.95];
                let m = &world[i];
                if f.kind() == 1 {
                    let e = *m * Mat4::from_translation((mn + mx) * 0.5) * Mat4::from_scale(((mx - mn) * 0.5).max(Vec3::splat(0.001)));
                    for a in 0..3 {
                        circle(&mut g.lines, &e, a, 1.0, c);
                    }
                } else {
                    let p = |k: usize| {
                        m.transform_point3(Vec3::new(
                            if k & 1 == 0 { mn.x } else { mx.x },
                            if k & 2 == 0 { mn.y } else { mx.y },
                            if k & 4 == 0 { mn.z } else { mx.z },
                        ))
                    };
                    for k in 0..8usize {
                        for b in [1usize, 2, 4] {
                            if k & b == 0 {
                                line(&mut g.lines, p(k), p(k | b), c);
                            }
                        }
                    }
                }
            }
        }
        if !vis[i] || o.is_mesh() {
            continue;
        }
        let m = &world[i];
        let sel = selected.contains(&o.id);
        match o.kind {
            ObjKind::Light => {
                let l = o.light.clone().unwrap_or_default();
                let col = lin_to_display(l.color);
                octa(&mut g.tris, m, 0.2, col);
                if sel {
                    let rc = [col[0], col[1], col[2], 0.55];
                    if l.kind != LightKind::Dir {
                        for a in 0..3 {
                            circle(&mut g.lines, m, a, l.range, rc);
                        }
                    }
                    if l.kind == LightKind::Spot {
                        let r = (l.angle.to_radians().tan() * l.range).max(0.0);
                        let tip = m.transform_point3(Vec3::ZERO);
                        let ring: Vec<Vec3> = (0..16)
                            .map(|k| {
                                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                                m.transform_point3(Vec3::new(a.cos() * r, a.sin() * r, -l.range))
                            })
                            .collect();
                        for k in 0..16 {
                            line(&mut g.lines, ring[k], ring[(k + 1) % 16], rc);
                            if k % 4 == 0 {
                                line(&mut g.lines, tip, ring[k], rc);
                            }
                        }
                    }
                }
                if l.kind == LightKind::Area {
                    let r = l.size.max(0.01);
                    let c = |x: f32, y: f32| m.transform_point3(Vec3::new(x * r, y * r, 0.0));
                    let ring = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
                    for k in 0..4 {
                        line(&mut g.lines, ring[k], ring[(k + 1) % 4], col);
                    }
                    line(&mut g.lines, m.transform_point3(Vec3::ZERO), m.transform_point3(Vec3::new(0.0, 0.0, -0.6)), col);
                }
                if l.kind == LightKind::Dir {
                    let a = m.transform_point3(Vec3::ZERO);
                    let b = m.transform_point3(Vec3::new(0.0, 0.0, -1.5));
                    line(&mut g.lines, a, b, col);
                    tri(
                        &mut g.tris,
                        b,
                        m.transform_point3(Vec3::new(0.12, 0.0, -1.2)),
                        m.transform_point3(Vec3::new(-0.12, 0.0, -1.2)),
                        col,
                    );
                }
            }
            ObjKind::Spawn | ObjKind::Empty => {
                if o.kind == ObjKind::Spawn {
                    let col = if sel { HOT } else { [0.49, 0.88, 0.29, 1.0] };
                    let base =
                        [Vec3::new(0.25, 0.45, 0.45), Vec3::new(0.0, 0.7, 0.45), Vec3::new(-0.25, 0.45, 0.45), Vec3::new(0.0, 0.2, 0.45)];
                    let apex = Vec3::new(0.0, 0.45, -0.45);
                    let w = |p: Vec3| m.transform_point3(p);
                    for k in 0..4 {
                        tri(&mut g.tris, w(base[k]), w(base[(k + 1) % 4]), w(apex), shade(col, 0.7 + 0.1 * k as f32));
                    }
                    tri(&mut g.tris, w(base[0]), w(base[2]), w(base[1]), shade(col, 0.6));
                    tri(&mut g.tris, w(base[0]), w(base[3]), w(base[2]), shade(col, 0.6));
                } else {
                    let col = if sel { HOT } else { [0.88, 0.75, 0.29, 1.0] };
                    let w = |p: Vec3| m.transform_point3(p);
                    match o.empty_shape {
                        1 => {
                            line(&mut g.lines, w(Vec3::ZERO), w(Vec3::Y), col);
                            for k in 0..4 {
                                let a = k as f32 * std::f32::consts::FRAC_PI_2;
                                line(&mut g.lines, w(Vec3::Y), w(Vec3::new(a.cos() * 0.12, 0.72, a.sin() * 0.12)), col);
                            }
                        }
                        2 => {
                            let p = |k: usize| {
                                w(Vec3::new(
                                    if k & 1 == 0 { -0.5 } else { 0.5 },
                                    if k & 2 == 0 { -0.5 } else { 0.5 },
                                    if k & 4 == 0 { -0.5 } else { 0.5 },
                                ))
                            };
                            for k in 0..8usize {
                                for b in [1usize, 2, 4] {
                                    if k & b == 0 {
                                        line(&mut g.lines, p(k), p(k | b), col);
                                    }
                                }
                            }
                        }
                        3 => {
                            for a in 0..3 {
                                circle(&mut g.lines, m, a, 0.5, col);
                            }
                        }
                        4 => circle(&mut g.lines, m, 1, 0.5, col),
                        _ => octa(&mut g.tris, m, 0.22, col),
                    }
                }
                axes(&mut g.lines, m, if o.kind == ObjKind::Empty && o.empty_shape != 0 { 0.3 } else { 0.6 });
            }
            ObjKind::Bone => {
                if super::rig::hidden(s, o) {
                    continue;
                }
                let base = super::rig::group_of(s, o).map_or([0.25, 0.72, 0.66], |g| g.colour);
                let col = if sel { HOT } else { [base[0], base[1], base[2], 0.8] };
                let w = |p: Vec3| m.transform_point3(p);
                let length = o.length.max(0.02);
                let data = o.rig.as_deref();
                let shape = data.map_or(0, |d| d.shape);
                let custom = data.and_then(|d| d.custom).and_then(|c| s.obj(c)).filter(|c| c.is_mesh() && !c.mesh.verts.is_empty());
                match (shape, custom) {
                    (1, _) => {
                        line(&mut g.lines_top, w(Vec3::ZERO), w(Vec3::Y * length), col);
                        for k in 0..3 {
                            let mut a = Vec3::ZERO;
                            a[k] = length * 0.04;
                            line(&mut g.lines_top, w(-a), w(a), col);
                            line(&mut g.lines_top, w(Vec3::Y * length - a), w(Vec3::Y * length + a), col);
                        }
                    }
                    (2, _) => {
                        let h = length * 0.1;
                        let p = |k: usize| {
                            w(Vec3::new(
                                if k & 1 == 0 { -h } else { h },
                                if k & 2 == 0 { 0.0 } else { length },
                                if k & 4 == 0 { -h } else { h },
                            ))
                        };
                        for k in 0..8usize {
                            for b in [1usize, 2, 4] {
                                if k & b == 0 {
                                    line(&mut g.lines_top, p(k), p(k | b), col);
                                }
                            }
                        }
                    }
                    (3, _) | (4, _) => {
                        let (middle, r) = if shape == 3 { (Vec3::Y * length * 0.5, length * 0.4) } else { (Vec3::ZERO, length * 0.3) };
                        for axis in 0..if shape == 3 { 1 } else { 3 } {
                            let at = |i: usize| {
                                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                                let (x, y) = (a.cos() * r, a.sin() * r);
                                w(middle
                                    + match if shape == 3 { 1 } else { axis } {
                                        0 => Vec3::new(0.0, x, y),
                                        1 => Vec3::new(x, 0.0, y),
                                        _ => Vec3::new(x, y, 0.0),
                                    })
                            };
                            for i in 0..24 {
                                line(&mut g.lines_top, at(i), at(i + 1), col);
                            }
                        }
                        line(&mut g.lines_top, w(Vec3::ZERO), w(Vec3::Y * length), [col[0], col[1], col[2], 0.35]);
                    }
                    (5, Some(c)) => {
                        for e in c.mesh.all_edges() {
                            line(
                                &mut g.lines_top,
                                w(Vec3::from(c.mesh.verts[e.0 as usize]) * length),
                                w(Vec3::from(c.mesh.verts[e.1 as usize]) * length),
                                col,
                            );
                        }
                    }
                    _ => {
                        let (p, t) = bone_shape(o.length);
                        let w = |k: usize| m.transform_point3(p[k]);
                        for (n, f) in t.iter().enumerate() {
                            let c = shade([col[0], col[1], col[2], 0.8], 0.75 + 0.03 * n as f32);
                            tri(&mut g.tris_top, w(f[0]), w(f[1]), w(f[2]), c);
                        }
                        let dark = [0.04, 0.09, 0.08, 1.0];
                        for f in t {
                            for k in 0..3 {
                                line(&mut g.lines_top, w(f[k]), w(f[(k + 1) % 3]), dark);
                            }
                        }
                    }
                }
                if let Some(d) = data {
                    for c in d.constraints.iter().filter(|c| c.on) {
                        if let Some(t) = c.target.and_then(|t| s.objects.iter().position(|x| x.id == t)) {
                            if sel {
                                let from = w(Vec3::Y * length);
                                let to = world[t].transform_point3(Vec3::ZERO);
                                for i in 0..16 {
                                    if i % 2 == 0 {
                                        line(
                                            &mut g.lines_top,
                                            from.lerp(to, i as f32 / 16.0),
                                            from.lerp(to, (i + 1) as f32 / 16.0),
                                            [0.95, 0.75, 0.3, 1.0],
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            ObjKind::Camera => {
                let c = o.cam.clone().unwrap_or_default();
                let col = if sel { HOT } else { [0.56, 0.78, 1.0, 1.0] };
                let d = 0.9;
                let hh = (c.fov.to_radians() / 2.0).tan() * d;
                let hw = hh * 16.0 / 9.0;
                let w = |p: Vec3| m.transform_point3(p);
                let pts = [Vec3::ZERO, Vec3::new(-hw, -hh, -d), Vec3::new(hw, -hh, -d), Vec3::new(hw, hh, -d), Vec3::new(-hw, hh, -d)];
                for k in 1..5 {
                    line(&mut g.lines_top, w(pts[0]), w(pts[k]), col);
                    line(&mut g.lines_top, w(pts[k]), w(pts[k % 4 + 1]), col);
                }
                line(&mut g.lines_top, w(Vec3::new(-hw * 0.5, hh * 1.1, -d)), w(Vec3::new(0.0, hh * 1.5, -d)), col);
                line(&mut g.lines_top, w(Vec3::new(0.0, hh * 1.5, -d)), w(Vec3::new(hw * 0.5, hh * 1.1, -d)), col);
                let (bx, by, bz) = (0.17, 0.12, 0.15);
                let b = |x: f32, y: f32, z: f32| w(Vec3::new(x * bx, y * by, z * bz));
                let q = [
                    (b(-1.0, -1.0, 1.0), b(1.0, -1.0, 1.0), b(1.0, 1.0, 1.0), b(-1.0, 1.0, 1.0)),
                    (b(1.0, -1.0, -1.0), b(-1.0, -1.0, -1.0), b(-1.0, 1.0, -1.0), b(1.0, 1.0, -1.0)),
                    (b(1.0, -1.0, 1.0), b(1.0, -1.0, -1.0), b(1.0, 1.0, -1.0), b(1.0, 1.0, 1.0)),
                    (b(-1.0, -1.0, -1.0), b(-1.0, -1.0, 1.0), b(-1.0, 1.0, 1.0), b(-1.0, 1.0, -1.0)),
                    (b(-1.0, 1.0, 1.0), b(1.0, 1.0, 1.0), b(1.0, 1.0, -1.0), b(-1.0, 1.0, -1.0)),
                    (b(-1.0, -1.0, -1.0), b(1.0, -1.0, -1.0), b(1.0, -1.0, 1.0), b(-1.0, -1.0, 1.0)),
                ];
                let bc = [0.13, 0.19, 0.25, 1.0];
                for (a, bb, c2, d) in q {
                    tri(&mut g.tris_top, a, bb, c2, bc);
                    tri(&mut g.tris_top, a, c2, d, bc);
                }
            }
            ObjKind::Mesh => {}
        }
    }
    g
}

pub fn wire_box(v: &mut Vec<HVert>, mn: Vec3, mx: Vec3, c: [f32; 4]) {
    let p = |k: usize| {
        Vec3::new(if k & 1 == 0 { mn.x } else { mx.x }, if k & 2 == 0 { mn.y } else { mx.y }, if k & 4 == 0 { mn.z } else { mx.z })
    };
    for k in 0..8usize {
        for b in [1usize, 2, 4] {
            if k & b == 0 {
                line(v, p(k), p(k | b), c);
            }
        }
    }
}
pub fn fill_box(v: &mut Vec<HVert>, mn: Vec3, mx: Vec3, c: [f32; 4]) {
    let p = |k: usize| {
        Vec3::new(if k & 1 == 0 { mn.x } else { mx.x }, if k & 2 == 0 { mn.y } else { mx.y }, if k & 4 == 0 { mn.z } else { mx.z })
    };
    for q in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
        tri(v, p(q[0]), p(q[1]), p(q[2]), c);
        tri(v, p(q[0]), p(q[2]), p(q[3]), c);
    }
}
