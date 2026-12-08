use glam::Vec3;
use std::f32::consts::PI;

pub const STRIDE: usize = 11;
pub struct Mesh {
    pub verts: Vec<f32>,
    pub idx: Vec<u32>,
}
impl Mesh {
    fn new() -> Self {
        Self { verts: vec![], idx: vec![] }
    }
    fn v(&mut self, p: [f32; 3], n: [f32; 3], uv: [f32; 2]) {
        self.verts.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1], 1.0, 1.0, 1.0]);
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }
    fn demo_colors(mut self) -> Self {
        let n = self.verts.len() / STRIDE;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for i in 0..n {
            for k in 0..3 {
                let x = self.verts[i * STRIDE + k];
                lo[k] = lo[k].min(x);
                hi[k] = hi[k].max(x);
            }
        }
        let rng = |k: usize| {
            let r = hi[k] - lo[k];
            if r == 0.0 { 1.0 } else { r }
        };
        for i in 0..n {
            let o = i * STRIDE;
            let t = (self.verts[o + 1] - lo[1]) / rng(1);
            let u = (self.verts[o] - lo[0]) / rng(0);
            self.verts[o + 8] = 0.35 + 0.65 * t;
            self.verts[o + 9] = 0.55 + 0.45 * u;
            self.verts[o + 10] = 0.9 - 0.6 * t;
        }
        self
    }
}

pub fn sphere() -> Mesh {
    let (w, h, r) = (20u32, 14u32, 1.0f32);
    let mut m = Mesh::new();
    for iy in 0..=h {
        let v = iy as f32 / h as f32;
        for ix in 0..=w {
            let u = ix as f32 / w as f32;
            let p = [-r * (u * 2.0 * PI).cos() * (v * PI).sin(), r * (v * PI).cos(), r * (u * 2.0 * PI).sin() * (v * PI).sin()];
            m.v(p, Vec3::from(p).normalize().to_array(), [u, 1.0 - v]);
        }
    }
    for iy in 0..h {
        for ix in 0..w {
            let g = |y: u32, x: u32| y * (w + 1) + x;
            let (a, b, c, d) = (g(iy, ix + 1), g(iy, ix), g(iy + 1, ix), g(iy + 1, ix + 1));
            if iy != 0 {
                m.tri(a, b, d);
            }
            if iy != h - 1 {
                m.tri(b, c, d);
            }
        }
    }
    m.demo_colors()
}

pub fn cube() -> Mesh {
    let (wd, ht, dp, seg) = (1.5f32, 1.5f32, 1.5f32, 4u32);
    let mut m = Mesh::new();
    let planes: [([usize; 3], f32, f32, f32, f32, f32); 6] = [
        ([2, 1, 0], -1.0, -1.0, dp, ht, wd),
        ([2, 1, 0], 1.0, -1.0, dp, ht, -wd),
        ([0, 2, 1], 1.0, 1.0, wd, dp, ht),
        ([0, 2, 1], 1.0, -1.0, wd, dp, -ht),
        ([0, 1, 2], 1.0, -1.0, wd, ht, dp),
        ([0, 1, 2], -1.0, -1.0, wd, ht, -dp),
    ];
    for (ax, udir, vdir, width, height, depth) in planes {
        let off = (m.verts.len() / STRIDE) as u32;
        let (sw, sh) = (width / seg as f32, height / seg as f32);
        for iy in 0..=seg {
            let y = iy as f32 * sh - height / 2.0;
            for ix in 0..=seg {
                let x = ix as f32 * sw - width / 2.0;
                let mut p = [0.0f32; 3];
                p[ax[0]] = x * udir;
                p[ax[1]] = y * vdir;
                p[ax[2]] = depth / 2.0;
                let mut n = [0.0f32; 3];
                n[ax[2]] = if depth > 0.0 { 1.0 } else { -1.0 };
                m.v(p, n, [ix as f32 / seg as f32, 1.0 - iy as f32 / seg as f32]);
            }
        }
        for iy in 0..seg {
            for ix in 0..seg {
                let g = seg + 1;
                let (a, b, c, d) = (off + ix + g * iy, off + ix + g * (iy + 1), off + ix + 1 + g * (iy + 1), off + ix + 1 + g * iy);
                m.tri(a, b, d);
                m.tri(b, c, d);
            }
        }
    }
    m.demo_colors()
}

pub fn plane() -> Mesh {
    grid_plane(3.0, 24)
}
pub fn grid_plane(size: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = size / seg as f32;
    for iy in 0..=seg {
        let y = iy as f32 * s - size / 2.0;
        for ix in 0..=seg {
            let x = ix as f32 * s - size / 2.0;
            m.v([x, 0.0, y], [0.0, 1.0, 0.0], [ix as f32 / seg as f32, 1.0 - iy as f32 / seg as f32]);
        }
    }
    for iy in 0..seg {
        for ix in 0..seg {
            let g = seg + 1;
            let (a, b, c, d) = (ix + g * iy, ix + g * (iy + 1), ix + 1 + g * (iy + 1), ix + 1 + g * iy);
            m.tri(a, b, d);
            m.tri(b, c, d);
        }
    }
    m.demo_colors()
}

pub fn torus_knot() -> Mesh {
    let (radius, tube, ts, rs, p, q) = (0.8f32, 0.3f32, 64u32, 10u32, 2.0f32, 3.0f32);
    let mut m = Mesh::new();
    let calc = |u: f32| {
        let qp = q / p * u;
        let cs = qp.cos();
        Vec3::new(radius * (2.0 + cs) * 0.5 * u.cos(), radius * (2.0 + cs) * u.sin() * 0.5, radius * qp.sin() * 0.5)
    };
    for i in 0..=ts {
        let u = i as f32 / ts as f32 * p * 2.0 * PI;
        let p1 = calc(u);
        let p2 = calc(u + 0.01);
        let t = p2 - p1;
        let mut n = p2 + p1;
        let mut b = t.cross(n);
        n = b.cross(t);
        b = b.normalize();
        n = n.normalize();
        for j in 0..=rs {
            let v = j as f32 / rs as f32 * 2.0 * PI;
            let (cx, cy) = (-tube * v.cos(), tube * v.sin());
            let vx = p1 + n * cx + b * cy;
            let nn = (vx - p1).normalize();
            m.v(vx.to_array(), nn.to_array(), [i as f32 / ts as f32, j as f32 / rs as f32]);
        }
    }
    for j in 1..=ts {
        for i in 1..=rs {
            let (a, b, c, d) = ((rs + 1) * (j - 1) + (i - 1), (rs + 1) * j + (i - 1), (rs + 1) * j + i, (rs + 1) * (j - 1) + i);
            m.tri(a, b, d);
            m.tri(b, c, d);
        }
    }
    m.demo_colors()
}
