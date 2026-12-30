//! Coloured lines and triangles that a 3D view draws beside its surfaces.
use glam::Vec3;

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
pub fn line(v: &mut Vec<HVert>, a: Vec3, b: Vec3, c: [f32; 4]) {
    v.push(HVert { pos: a.to_array(), col: c });
    v.push(HVert { pos: b.to_array(), col: c });
}
pub fn tri(v: &mut Vec<HVert>, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]) {
    for p in [a, b, c] {
        v.push(HVert { pos: p.to_array(), col });
    }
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
