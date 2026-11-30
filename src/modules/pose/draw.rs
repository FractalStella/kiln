use super::*;

pub(super) fn tip_of(p: &Prop, w: &[Mat4; 17], j: usize) -> Vec3 {
    if p.figure > 0 {
        if let Some(h) = body_of(p) {
            return human_mats(p, h).1[j].transform_point3(h.ends[j]);
        }
    }
    w[j].transform_point3(Vec3::from(J[j].2) * 2.0)
}

pub(super) struct T {
    pub(super) v: [Vec3; 3],
    pub(super) n: [Vec3; 3],
    pub(super) c: [f32; 3],
    pub(super) id: u32,
    pub(super) env: u8,
}

pub(super) fn unit_sphere() -> &'static [[Vec3; 3]] {
    static S: OnceLock<Vec<[Vec3; 3]>> = OnceLock::new();
    S.get_or_init(|| {
        let (seg, rings) = (16, 10);
        let p = |i: usize, r: usize| {
            let (a, b) = (i as f32 / seg as f32 * std::f32::consts::TAU, r as f32 / rings as f32 * std::f32::consts::PI);
            Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin())
        };
        let mut v = vec![];
        for r in 0..rings {
            for i in 0..seg {
                let (a, b, c, d) = (p(i, r), p(i + 1, r), p(i + 1, r + 1), p(i, r + 1));
                if r > 0 {
                    v.push([a, b, c]);
                }
                if r + 1 < rings {
                    v.push([a, c, d]);
                }
            }
        }
        v
    })
}

pub(super) fn rgbf(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| v as f32 / 255.0)
}

pub(super) fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] * (1.0 - k) + b[i] * k)
}

pub(super) const EMBER: [f32; 3] = [1.0, 0.55, 0.25];

pub(super) struct Emit<'a> {
    pub(super) out: &'a mut Vec<T>,
    pub(super) m: Mat4,
    pub(super) nm: Mat3,
    pub(super) c: [f32; 3],
    pub(super) id: u32,
}

impl Emit<'_> {
    pub(super) fn new(out: &mut Vec<T>, m: Mat4, c: [f32; 3], id: u32) -> Emit<'_> {
        Emit { out, m, nm: Mat3::from_mat4(m).inverse().transpose(), c, id }
    }

    pub(super) fn tri(&mut self, v: [Vec3; 3], n: [Vec3; 3]) {
        let v = v.map(|p| self.m.transform_point3(p));
        let n = n.map(|q| (self.nm * q).normalize_or_zero());
        self.out.push(T { v, n, c: self.c, id: self.id, env: 0 });
    }

    pub(super) fn flat(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.tri([a, b, c], [n; 3]);
    }

    pub(super) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.flat(a, b, c);
        self.flat(a, c, d);
    }

    pub(super) fn cuboid(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        let p = |i: usize| {
            Vec3::new(if i & 1 > 0 { hi[0] } else { lo[0] }, if i & 2 > 0 { hi[1] } else { lo[1] }, if i & 4 > 0 { hi[2] } else { lo[2] })
        };
        for f in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
            self.quad(p(f[0]), p(f[1]), p(f[2]), p(f[3]));
        }
    }

    pub(super) fn ellipsoid(&mut self, c: Vec3, r: Vec3) {
        for t in unit_sphere() {
            self.tri(t.map(|u| c + u * r), t.map(|u| u / r));
        }
    }

    pub(super) fn cylinder(&mut self, c: Vec3, r: f32, h: f32) {
        let n = 24;
        let at = |i: usize| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos(), 0.0, a.sin())
        };
        for i in 0..n {
            let (a, b) = (at(i), at(i + 1));
            let (a0, b0, a1, b1) = (c + a * r, c + b * r, c + a * r + Vec3::Y * h, c + b * r + Vec3::Y * h);
            self.tri([a0, b0, b1], [a, b, b]);
            self.tri([a0, b1, a1], [a, b, a]);
            self.tri([c + Vec3::Y * h, a1, b1], [Vec3::Y; 3]);
            self.tri([c, b0, a0], [-Vec3::Y; 3]);
        }
    }
}

pub(super) fn prop_tris(out: &mut Vec<T>, p: &Prop, pi: usize, meshes: &[Arc<Mesh>], sel_id: u32) {
    let base = rgbf(p.color);
    let idp = (pi as u32 + 1) << 5;
    if is_mann(p) && p.figure > 0 {
        if let Some(h) = body_of(p) {
            let (v, n) = skin(p, h);
            let plain = p.color == [255, 255, 255];
            for (k, t) in h.t.iter().enumerate() {
                let id = idp | (h.dom[k] as u32 + 1);
                let own = h.cols.as_ref().map(|c| rgbf(c[k]));
                let b0 = match own {
                    Some(o) if plain => o,
                    Some(o) => [0, 1, 2].map(|i| o[i] * base[i]),
                    None => base,
                };
                let c = if id == sel_id { mix(b0, EMBER, 0.5) } else { b0 };
                out.push(T { v: t.map(|i| v[i as usize]), n: t.map(|i| n[i as usize]), c, id, env: 0 });
            }
            let rest = bulged(p, h);
            let (_, m) = human_mats(p, h);
            for pc in look::pieces(p, h, &rest) {
                let sv: Vec<Vec3> =
                    pc.v.iter()
                        .zip(&pc.w)
                        .map(|(x, w)| {
                            w.iter().filter(|q| q.1 > 0.0).fold(Vec3::ZERO, |a, (b, wt)| a + m[*b as usize].transform_point3(*x) * *wt)
                        })
                        .collect();
                let sn: Vec<Vec3> =
                    pc.n.iter()
                        .zip(&pc.w)
                        .map(|(x, w)| {
                            w.iter()
                                .filter(|q| q.1 > 0.0)
                                .fold(Vec3::ZERO, |a, (b, wt)| a + Mat3::from_mat4(m[*b as usize]) * *x * *wt)
                                .normalize_or_zero()
                        })
                        .collect();
                for (k, t) in pc.t.iter().enumerate() {
                    let id = idp | (pc.src[k] as u32 + 1);
                    let c = if id == sel_id { mix(pc.color, EMBER, 0.5) } else { pc.color };
                    out.push(T { v: t.map(|i| sv[i as usize]), n: t.map(|i| sn[i as usize]), c, id, env: 0 });
                    if pc.double {
                        out.push(T {
                            v: [sv[t[0] as usize], sv[t[2] as usize], sv[t[1] as usize]],
                            n: [-sn[t[0] as usize], -sn[t[2] as usize], -sn[t[1] as usize]],
                            c,
                            id,
                            env: 0,
                        });
                    }
                }
            }
            return;
        }
    }
    if is_mann(p) {
        let w = fk(p);
        for j in 0..17 {
            let id = idp | (j as u32 + 1);
            let col = if id == sel_id { mix(base, EMBER, 0.5) } else { base };
            let (c, r) = shape(p, j);
            let mut e = Emit::new(out, w[j], col, id);
            e.ellipsoid(c, r);
            for (xc, xr) in extras(p, j) {
                e.ellipsoid(xc, xr);
            }
            if J[j].4 > 0.0 {
                e.c = mix(col, [0.2, 0.15, 0.1], 0.18);
                e.ellipsoid(Vec3::ZERO, Vec3::splat(J[j].4 * p.build.clamp(0.6, 1.6).sqrt()));
            }
        }
        return;
    }
    let mut e = Emit::new(out, base_mat(p), base, idp);
    if let Some(m) = p.mesh {
        if let Some(ms) = meshes.get(m) {
            let plain = p.color == [255, 255, 255];
            for (t, c) in ms.tris.iter().zip(&ms.cols) {
                let cc = rgbf(*c);
                e.c = if plain { cc } else { [0, 1, 2].map(|i| cc[i] * base[i]) };
                e.flat(Vec3::new(t[0], t[1], t[2]), Vec3::new(t[3], t[4], t[5]), Vec3::new(t[6], t[7], t[8]));
            }
        }
        return;
    }
    match p.kind {
        2 => e.cylinder(Vec3::ZERO, 0.25, 0.5),
        3 => e.ellipsoid(Vec3::new(0.0, 0.25, 0.0), Vec3::splat(0.25)),
        4 => {
            let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            let (a, b, c, d, f, g) =
                (v(-0.3, 0.0, 0.5), v(0.3, 0.0, 0.5), v(0.3, 0.0, -0.5), v(-0.3, 0.0, -0.5), v(-0.3, 0.5, -0.5), v(0.3, 0.5, -0.5));
            e.quad(a, b, c, d);
            e.quad(d, c, g, f);
            e.quad(a, f, g, b);
            e.flat(a, d, f);
            e.flat(b, g, c);
        }
        5 => {
            for i in 0..4 {
                let z1 = 0.56 - i as f32 * 0.28;
                e.cuboid([-0.45, 0.0, z1 - 0.28], [0.45, (i + 1) as f32 * 0.18, z1]);
            }
        }
        6 => e.cuboid([-1.0, 0.0, -0.05], [1.0, 2.5, 0.05]),
        7 => {
            e.cuboid([-0.22, 0.38, -0.22], [0.22, 0.42, 0.22]);
            for (x, z) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                e.cuboid([x - 0.018, 0.0, z - 0.018], [x + 0.018, 0.38, z + 0.018]);
            }
            e.cuboid([-0.22, 0.42, -0.22], [0.22, 0.9, -0.185]);
        }
        8 => {
            e.cylinder(Vec3::new(0.0, 0.6, 0.0), 0.17, 0.04);
            for (x, z) in [(-0.1, -0.1), (0.1, -0.1), (-0.1, 0.1), (0.1, 0.1)] {
                e.cuboid([x - 0.015, 0.0, z - 0.015], [x + 0.015, 0.6, z + 0.015]);
            }
        }
        9 => {
            e.cuboid([-0.6, 0.71, -0.4], [0.6, 0.75, 0.4]);
            for (x, z) in [(-0.55, -0.35), (0.55, -0.35), (-0.55, 0.35), (0.55, 0.35)] {
                e.cuboid([x - 0.025, 0.0, z - 0.025], [x + 0.025, 0.71, z + 0.025]);
            }
        }
        10 => {
            e.cuboid([-0.7, 0.0, -1.0], [0.7, 0.3, 1.0]);
            e.cuboid([-0.68, 0.3, -0.98], [0.68, 0.5, 0.98]);
            e.cuboid([-0.7, 0.0, -1.06], [0.7, 1.0, -1.0]);
            e.cuboid([-0.5, 0.5, -0.95], [0.5, 0.6, -0.6]);
        }
        11 => {
            e.cuboid([-1.0, 0.0, -0.45], [1.0, 0.42, 0.45]);
            e.cuboid([-1.0, 0.42, -0.45], [1.0, 0.85, -0.25]);
            e.cuboid([-1.0, 0.42, -0.45], [-0.85, 0.62, 0.45]);
            e.cuboid([0.85, 0.42, -0.45], [1.0, 0.62, 0.45]);
        }
        _ => e.cuboid([-0.25, 0.0, -0.25], [0.25, 0.5, 0.25]),
    }
}

pub(super) fn env_tris(sc: &Scene, out: &mut Vec<T>) {
    let (fc, wc) = (rgbf(sc.floor), rgbf(sc.walls));
    let mut q = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3, env: u8, col: [f32; 3]| {
        out.push(T { v: [a, b, c], n: [n; 3], c: col, id: 0, env });
        out.push(T { v: [a, c, d], n: [n; 3], c: col, id: 0, env });
    };
    let v = Vec3::new;
    match sc.set {
        0 => {
            let (lo, hi, h) = (-2.5, 8.0, 3.2);
            q(v(lo, 0.0, lo), v(hi, 0.0, lo), v(hi, 0.0, hi), v(lo, 0.0, hi), Vec3::Y, 1, fc);
            q(v(lo, 0.0, lo), v(hi, 0.0, lo), v(hi, h, lo), v(lo, h, lo), Vec3::Z, 2, wc);
            q(v(lo, 0.0, lo), v(lo, 0.0, hi), v(lo, h, hi), v(lo, h, lo), Vec3::X, 3, wc);
        }
        3 => {
            let (x, z, h) = (3.0, 2.5, 2.7);
            q(v(-x, 0.0, -z), v(x, 0.0, -z), v(x, 0.0, z), v(-x, 0.0, z), Vec3::Y, 1, fc);
            q(v(-x, 0.0, -z), v(x, 0.0, -z), v(x, h, -z), v(-x, h, -z), Vec3::Z, 2, wc);
            q(v(-x, 0.0, z), v(x, 0.0, z), v(x, h, z), v(-x, h, z), -Vec3::Z, 4, wc);
            q(v(-x, 0.0, -z), v(-x, 0.0, z), v(-x, h, z), v(-x, h, -z), Vec3::X, 3, wc);
            q(v(x, 0.0, -z), v(x, 0.0, z), v(x, h, z), v(x, h, -z), -Vec3::X, 5, wc);
        }
        _ => {
            let s = 20.0;
            q(v(-s, 0.0, -s), v(s, 0.0, -s), v(s, 0.0, s), v(-s, 0.0, s), Vec3::Y, 1, fc);
        }
    }
}

pub(super) fn cam_of(v: &View) -> Cam {
    let (y, p) = (v.yaw.to_radians(), v.pitch.clamp(-89.0, 89.0).to_radians());
    let fwd = Vec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos());
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    Cam { eye: Vec3::from(v.pos), fwd, right, up, f: 1.0 / (v.fov.clamp(15.0, 110.0).to_radians() * 0.5).tan() }
}

pub(super) fn sun_dir(sc: &Scene) -> Vec3 {
    let (y, h) = (sc.sun[0].to_radians(), sc.sun[1].clamp(5.0, 89.0).to_radians());
    Vec3::new(y.sin() * h.cos(), h.sin(), y.cos() * h.cos())
}

pub(super) struct Smap {
    pub(super) sx: Vec3,
    pub(super) sy: Vec3,
    pub(super) l: Vec3,
    pub(super) lo: Vec2,
    pub(super) k: f32,
    pub(super) n: usize,
    pub(super) d: Vec<f32>,
}

impl Smap {
    pub(super) fn new(tris: &[T], l: Vec3) -> Option<Smap> {
        let sx = if l.y.abs() > 0.99 { Vec3::X } else { l.cross(Vec3::Y).normalize() };
        let sy = sx.cross(l);
        let n = 1024;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for t in tris.iter().filter(|t| t.env == 0) {
            for p in t.v {
                let q = Vec2::new(p.dot(sx), p.dot(sy));
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        if lo.x > hi.x {
            return None;
        }
        lo -= Vec2::splat(0.1);
        hi += Vec2::splat(0.1);
        let k = n as f32 / (hi - lo).max_element();
        let mut d = vec![f32::MIN; n * n];
        for t in tris.iter().filter(|t| t.env == 0) {
            let s = t.v.map(|p| (Vec2::new(p.dot(sx), p.dot(sy)) - lo) * k);
            let z = t.v.map(|p| p.dot(l));
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let (x0, x1) = (
                s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil() as usize).min(n),
            );
            let (y0, y1) = (
                s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil() as usize).min(n),
            );
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                    let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let zz = w0 * z[0] + w1 * z[1] + w2 * z[2];
                    let i = y * n + x;
                    if zz > d[i] {
                        d[i] = zz;
                    }
                }
            }
        }
        Some(Smap { sx, sy, l, lo, k, n, d })
    }

    pub(super) fn lit(&self, p: Vec3) -> f32 {
        let q = (Vec2::new(p.dot(self.sx), p.dot(self.sy)) - self.lo) * self.k;
        let z = p.dot(self.l) + 0.03;
        let mut sum = 0.0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (q.x as i32 + dx * 2, q.y as i32 + dy * 2);
                let lit = x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 || self.d[y as usize * self.n + x as usize] <= z;
                sum += lit as i32 as f32;
            }
        }
        sum / 9.0
    }
}

pub(super) fn render(sc: &Scene, meshes: &[Arc<Mesh>], w: usize, h: usize, sel: Option<usize>, sel_id: u32) -> (Vec<u8>, Vec<u32>) {
    let cam = cam_of(&sc.view);
    let aspect = w as f32 / h as f32;
    let line = sc.style == 1;
    let mut tris = vec![];
    env_tris(sc, &mut tris);
    for (i, p) in sc.props.iter().enumerate() {
        prop_tris(&mut tris, p, i, meshes, sel_id);
    }
    let l = sun_dir(sc);
    let smap = if sc.shadows && !line { Smap::new(&tris, l) } else { None };
    let bg = if line || sc.set == 2 { [1.0; 3] } else { [0.83, 0.84, 0.86] };
    let mut zbuf = vec![f32::MAX; w * h];
    let mut out = vec![bg; w * h];
    let mut ids = vec![0u32; w * h];
    let mut surf = vec![0u32; w * h];
    let mut nbuf = vec![Vec3::ZERO; w * h];
    let px_k = 1.0 / (cam.f * h as f32 * 0.5);
    let shade = |p: Vec3, n: Vec3, t: &T, z: f32| -> [f32; 3] {
        let mut g = 1.0f32;
        if sc.grid && t.env > 0 {
            let pw = z * px_k * 0.8;
            let on = |v: f32, s: f32| {
                let r = v / s;
                (r - r.round()).abs() * s < pw
            };
            let (a, b) = match t.env {
                1 => (p.x, p.z),
                2 | 4 => (p.x, p.y),
                _ => (p.z, p.y),
            };
            let fade = |s: f32| (1.0 - (pw / s - 0.03) / 0.06).clamp(0.0, 1.0) * (1.0 - (z - 9.0) / 9.0).clamp(0.0, 1.0);
            if on(a, 1.0) || on(b, 1.0) {
                g = 1.0 - (1.0 - if line { 0.62 } else { 0.68 }) * fade(1.0);
            } else if on(a, 0.5) || on(b, 0.5) {
                g = 1.0 - (1.0 - if line { 0.82 } else { 0.84 }) * fade(0.5);
            }
        }
        if line {
            return [g; 3];
        }
        let sh = smap.as_ref().map_or(1.0, |s| s.lit(p));
        let lam = n.dot(l).max(0.0);
        let sky = n.y * 0.5 + 0.5;
        let k = 0.5 + 0.55 * lam * sh + 0.12 * sky;
        t.c.map(|c| (c * g * k).min(1.0))
    };
    let near = 0.03;
    struct Flat<'a> {
        t: &'a T,
        s: [Vec2; 3],
        iz: [f32; 3],
        b: [Vec3; 3],
        sid: u32,
        area: f32,
        x: (usize, usize),
        y: (usize, usize),
    }
    let mut flat: Vec<Flat> = Vec::with_capacity(tris.len());
    for t in &tris {
        if t.env > 0 && (cam.eye - t.v[0]).dot(t.n[0]) < 0.0 {
            continue;
        }
        let vs: Vec<(Vec3, usize)> = (0..3).map(|i| (cam.view(t.v[i]), i)).collect();
        let mut poly: Vec<(Vec3, Vec3)> = vec![];
        let bw = [Vec3::X, Vec3::Y, Vec3::Z];
        for i in 0..3 {
            let (a, b) = (vs[i], vs[(i + 1) % 3]);
            if a.0.z >= near {
                poly.push((a.0, bw[a.1]));
            }
            if (a.0.z >= near) != (b.0.z >= near) {
                let k = (near - a.0.z) / (b.0.z - a.0.z);
                poly.push((a.0 + (b.0 - a.0) * k, bw[a.1] + (bw[b.1] - bw[a.1]) * k));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let sid = if t.env > 0 { t.env as u32 } else { t.id };
        let proj = |v: Vec3| Vec2::new((v.x / v.z * cam.f / aspect * 0.5 + 0.5) * w as f32, (0.5 - v.y / v.z * cam.f * 0.5) * h as f32);
        for k in 1..poly.len() - 1 {
            let tri = [poly[0], poly[k], poly[k + 1]];
            let s = tri.map(|v| proj(v.0));
            let iz = tri.map(|v| 1.0 / v.0.z);
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-7 {
                continue;
            }
            let (x0, x1) = (
                s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(w),
            );
            let (y0, y1) = (
                s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(h),
            );
            if x0 < x1 && y0 < y1 {
                flat.push(Flat { t, s, iz, b: [tri[0].1, tri[1].1, tri[2].1], sid, area, x: (x0, x1), y: (y0, y1) });
            }
        }
    }
    const BAND: usize = 24;
    zbuf.par_chunks_mut(w * BAND)
        .zip(out.par_chunks_mut(w * BAND))
        .zip(ids.par_chunks_mut(w * BAND))
        .zip(surf.par_chunks_mut(w * BAND))
        .zip(nbuf.par_chunks_mut(w * BAND))
        .enumerate()
        .for_each(|(band, ((((zbuf, out), ids), surf), nbuf))| {
            let top = band * BAND;
            let end = top + zbuf.len() / w;
            for f in &flat {
                let (y0, y1) = (f.y.0.max(top), f.y.1.min(end));
                if y0 >= y1 {
                    continue;
                }
                let (s, t, iz, area) = (f.s, f.t, f.iz, f.area);
                for y in y0..y1 {
                    for x in f.x.0..f.x.1 {
                        let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                        let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let z = 1.0 / (w0 * iz[0] + w1 * iz[1] + w2 * iz[2]);
                        let i = (y - top) * w + x;
                        if z >= zbuf[i] {
                            continue;
                        }
                        zbuf[i] = z;
                        let b = (f.b[0] * (w0 * iz[0]) + f.b[1] * (w1 * iz[1]) + f.b[2] * (w2 * iz[2])) * z;
                        let wp = t.v[0] * b.x + t.v[1] * b.y + t.v[2] * b.z;
                        let mut n = (t.n[0] * b.x + t.n[1] * b.y + t.n[2] * b.z).normalize_or_zero();
                        if n.dot(cam.eye - wp) < 0.0 && t.env == 0 {
                            n = -n;
                        }
                        out[i] = shade(wp, n, t, z);
                        ids[i] = t.id;
                        surf[i] = f.sid;
                        nbuf[i] = n;
                    }
                }
            }
        });
    let mut px = vec![0u8; w * h * 4];
    let r = if line { ((w as f32 / 1100.0).round() as i32).max(1) } else { 1 };
    let sel_k = sel.map(|s| s as u32 + 1);
    px.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let i = y * w + x;
            let z = zbuf[i];
            let mut edge = 0.0f32;
            let nb = |dx: i32, dy: i32| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                (nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32).then(|| ny as usize * w + nx as usize)
            };
            if line {
                'n: for dy in -r..=r {
                    for dx in -r..=r {
                        if let Some(j) = nb(dx, dy) {
                            if surf[i] == 0 && surf[j] == 0 {
                                continue;
                            }
                            if surf[i] != surf[j] || (zbuf[j] - z).abs() > 0.03 * z.min(zbuf[j]) || nbuf[i].dot(nbuf[j]) < 0.8 {
                                edge = 1.0;
                                break 'n;
                            }
                        }
                    }
                }
            } else {
                for (dx, dy) in [(1, 0), (0, 1)] {
                    if let Some(j) = nb(dx, dy) {
                        if (ids[i] >> 5) != (ids[j] >> 5) && (ids[i] != 0 || ids[j] != 0) {
                            edge = 0.45;
                        } else if ids[i] != ids[j] && (zbuf[j] - z).abs() > 0.01 * z.min(zbuf[j]) {
                            edge = edge.max(0.25);
                        }
                    }
                }
            }
            if let Some(sk) = sel_k {
                if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dy)| nb(dx, dy).is_some_and(|j| ((ids[i] >> 5) == sk) != ((ids[j] >> 5) == sk)))
                {
                    row[x * 4..x * 4 + 4].copy_from_slice(&[255, 166, 92, 255]);
                    continue;
                }
            }
            let c = out[i];
            row[x * 4..x * 4 + 4]
                .copy_from_slice(&[0, 1, 2, 3].map(|k| if k == 3 { 255 } else { ((c[k] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8 }));
        }
    });
    (px, ids)
}
