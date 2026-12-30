use super::emesh::*;
use glam::{DVec3, Mat4, Vec3};
use std::collections::HashMap;

const EPS: f64 = 1e-5;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp {
    Subtract,
    Union,
    Intersect,
}

#[derive(Clone, Copy)]
struct Vx {
    p: DVec3,
    uv: [f32; 2],
    c: [f32; 3],
}
impl Vx {
    fn lerp(&self, o: &Vx, t: f64) -> Vx {
        let f = t as f32;
        Vx {
            p: self.p.lerp(o.p, t),
            uv: [self.uv[0] + (o.uv[0] - self.uv[0]) * f, self.uv[1] + (o.uv[1] - self.uv[1]) * f],
            c: [0, 1, 2].map(|k| self.c[k] + (o.c[k] - self.c[k]) * f),
        }
    }
}

#[derive(Clone)]
struct Poly {
    v: Vec<Vx>,
    n: DVec3,
    w: f64,
    m: Option<u32>,
    tx: Tx,
    tag: u8,
    has_c: bool,
}
impl Poly {
    fn flip(mut self) -> Poly {
        self.v.reverse();
        self.n = -self.n;
        self.w = -self.w;
        self
    }
    fn with(&self, v: Vec<Vx>) -> Poly {
        Poly { v, n: self.n, w: self.w, m: self.m, tx: self.tx, tag: self.tag, has_c: self.has_c }
    }
    fn bounds(&self) -> (DVec3, DVec3) {
        self.v.iter().fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(a, b), x| (a.min(x.p), b.max(x.p)))
    }
}
fn flip_all(p: Vec<Poly>) -> Vec<Poly> {
    p.into_iter().map(Poly::flip).collect()
}

fn split(n: DVec3, w: f64, p: Poly, front: &mut Vec<Poly>, back: &mut Vec<Poly>) {
    let d: Vec<f64> = p.v.iter().map(|x| n.dot(x.p) - w).collect();
    let (any_f, any_b) = (d.iter().any(|x| *x > EPS), d.iter().any(|x| *x < -EPS));
    match (any_f, any_b) {
        (false, false) => {
            if n.dot(p.n) > 0.0 {
                front.push(p)
            } else {
                back.push(p)
            }
        }
        (true, false) => front.push(p),
        (false, true) => back.push(p),
        (true, true) => {
            let (mut f, mut b) = (vec![], vec![]);
            let l = p.v.len();
            for i in 0..l {
                let j = (i + 1) % l;
                let (di, dj) = (d[i], d[j]);
                if di >= -EPS {
                    f.push(p.v[i]);
                }
                if di <= EPS {
                    b.push(p.v[i]);
                }
                if (di > EPS && dj < -EPS) || (di < -EPS && dj > EPS) {
                    let x = p.v[i].lerp(&p.v[j], di / (di - dj));
                    f.push(x);
                    b.push(x);
                }
            }
            if f.len() >= 3 {
                front.push(p.with(f));
            }
            if b.len() >= 3 {
                back.push(p.with(b));
            }
        }
    }
}

#[derive(Default)]
struct Node {
    plane: Option<(DVec3, f64)>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
}
impl Node {
    fn build(polys: Vec<Poly>) -> Node {
        let mut n = Node::default();
        n.add(polys);
        n
    }
    fn add(&mut self, polys: Vec<Poly>) {
        if polys.is_empty() {
            return;
        }
        let is_new = self.plane.is_none();
        let middle = polys.len() / 2;
        let (pn, pw) = *self.plane.get_or_insert((polys[middle].n, polys[middle].w));
        let (mut f, mut b) = (vec![], vec![]);
        for (i, p) in polys.into_iter().enumerate() {
            // The piece that gave the plane is done, even if it is bent a little: else this never ends.
            let flat = is_new && i == middle || p.v.iter().all(|x| (pn.dot(x.p) - pw).abs() <= EPS);
            if !flat {
                split(pn, pw, p, &mut f, &mut b);
            }
        }
        if !f.is_empty() {
            self.front.get_or_insert_with(Default::default).add(f);
        }
        if !b.is_empty() {
            self.back.get_or_insert_with(Default::default).add(b);
        }
    }
    fn invert(&mut self) {
        if let Some(p) = &mut self.plane {
            p.0 = -p.0;
            p.1 = -p.1;
        }
        if let Some(n) = &mut self.front {
            n.invert();
        }
        if let Some(n) = &mut self.back {
            n.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }
    fn clip(&self, polys: Vec<Poly>) -> Vec<Poly> {
        let Some((pn, pw)) = self.plane else { return polys };
        let (mut f, mut b) = (vec![], vec![]);
        for p in polys {
            split(pn, pw, p, &mut f, &mut b);
        }
        let mut out = match &self.front {
            Some(n) => n.clip(f),
            None => f,
        };
        if let Some(n) = &self.back {
            out.extend(n.clip(b));
        }
        out
    }
}

fn polys_of(m: &EMesh, xf: Mat4) -> Vec<Poly> {
    let flip = xf.determinant() < 0.0;
    let mut out = Vec::with_capacity(m.faces.len());
    let mut emit = |mut v: Vec<Vx>, f: &Face| {
        if flip {
            v.reverse();
        }
        let mut n = DVec3::ZERO;
        for i in 0..v.len() {
            let (a, b) = (v[i].p, v[(i + 1) % v.len()].p);
            n += a.cross(b);
        }
        if n.length() < 1e-12 {
            return;
        }
        let n = n.normalize();
        out.push(Poly { w: n.dot(v[0].p), n, v, m: f.m, tx: f.tx, tag: f.tag, has_c: f.c.is_some() });
    };
    for f in &m.faces {
        if f.v.len() < 3 {
            continue;
        }
        let v: Vec<Vx> =
            f.v.iter()
                .enumerate()
                .map(|(i, id)| Vx {
                    p: xf.transform_point3(v3(m.verts[*id as usize])).as_dvec3(),
                    uv: f.uv.get(i).copied().unwrap_or([0.0; 2]),
                    c: f.c.as_ref().and_then(|c| c.get(i).copied()).unwrap_or([1.0; 3]),
                })
                .collect();
        if convex_flat(&v) {
            emit(v, f);
        } else {
            for i in 1..v.len() - 1 {
                emit(vec![v[0], v[i], v[i + 1]], f);
            }
        }
    }
    out
}
fn convex_flat(v: &[Vx]) -> bool {
    if v.len() == 3 {
        return true;
    }
    let l = v.len();
    let mut n = DVec3::ZERO;
    for i in 0..l {
        n += v[i].p.cross(v[(i + 1) % l].p);
    }
    if n.length() < 1e-12 {
        return false;
    }
    let n = n.normalize();
    (0..l).all(|i| {
        let (a, b, c) = (v[i].p, v[(i + 1) % l].p, v[(i + 2) % l].p);
        (a - v[0].p).dot(n).abs() < 1e-4 && (b - a).cross(c - b).dot(n) >= -1e-9
    })
}
fn is_solid(m: &EMesh) -> bool {
    let mut e: HashMap<Edge, u32> = HashMap::new();
    for f in &m.faces {
        let l = f.v.len();
        for i in 0..l {
            *e.entry(edge_key(f.v[i], f.v[(i + 1) % l])).or_insert(0) += 1;
        }
    }
    if e.values().any(|c| *c != 2) {
        return false;
    }
    let vol: f64 = m
        .triangles()
        .iter()
        .map(|t| {
            let p = |i: u32| Vec3::from(m.verts[i as usize]).as_dvec3();
            p(t.1).dot(p(t.2).cross(p(t.3)))
        })
        .sum();
    vol > 0.0
}
fn to_mesh(polys: Vec<Poly>) -> EMesh {
    let mut m = EMesh::default();
    for p in polys {
        let base = m.verts.len() as u32;
        m.verts.extend(p.v.iter().map(|x| x.p.as_vec3().to_array()));
        let mut f = Face::new((0..p.v.len() as u32).map(|i| base + i).collect(), p.m);
        f.uv = p.v.iter().map(|x| x.uv).collect();
        if p.has_c {
            f.c = Some(p.v.iter().map(|x| x.c).collect());
        }
        f.tx = p.tx;
        f.tag = p.tag;
        m.faces.push(f);
    }
    merge_verts(&mut m, 1e-4, None);
    m
}

pub fn boolean(target: &EMesh, cutter: &EMesh, to_local: Mat4, op: BoolOp) -> anyhow::Result<EMesh> {
    if target.tri_count() + cutter.tri_count() > 400_000 {
        return Err(anyhow::anyhow!("Too many triangles for a boolean (limit 400,000)"));
    }
    if !is_solid(cutter) {
        return Err(anyhow::anyhow!("The cutter must be a closed mesh with outward normals: planes and rooms cannot cut"));
    }
    let solid = is_solid(target);
    if !solid && op != BoolOp::Subtract {
        return Err(anyhow::anyhow!("Union and intersect need a closed mesh: this one is open or inside-out"));
    }
    let (ap, bp) = (polys_of(target, Mat4::IDENTITY), polys_of(cutter, to_local));
    let (bmn, bmx) =
        bp.iter().map(Poly::bounds).fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(a, b), (c, d)| (a.min(c), b.max(d)));
    let (mut a_in, mut a_out) = (vec![], vec![]);
    for p in &ap {
        let (mn, mx) = p.bounds();
        if mn.cmple(bmx + EPS).all() && mx.cmpge(bmn - EPS).all() {
            a_in.push(p.clone());
        } else {
            a_out.push(p.clone());
        }
    }
    if a_in.is_empty() {
        return Err(anyhow::anyhow!("These objects do not overlap: move the cutter into the target"));
    }
    let polys = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn_scoped(s, move || {
                let bt = Node::build(bp.clone());
                if !solid {
                    let mut r = bt.clip(a_in);
                    r.extend(a_out);
                    return r;
                }
                let mut at = Node::build(ap);
                match op {
                    BoolOp::Subtract => {
                        at.invert();
                        let mut r = flip_all(bt.clip(flip_all(a_in)));
                        r.extend(a_out);
                        let b1 = at.clip(bp);
                        r.extend(at.clip(flip_all(b1)));
                        r
                    }
                    BoolOp::Union => {
                        let mut r = bt.clip(a_in);
                        r.extend(a_out);
                        let b1 = at.clip(bp);
                        r.extend(flip_all(at.clip(flip_all(b1))));
                        r
                    }
                    BoolOp::Intersect => {
                        let mut bi = bt;
                        bi.invert();
                        at.invert();
                        let b1 = at.clip(bp);
                        let mut r = flip_all(bi.clip(flip_all(a_in)));
                        r.extend(flip_all(at.clip(flip_all(b1))));
                        r
                    }
                }
            })
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|_| "Boolean failed (internal error)".to_string())
    })
    .map_err(anyhow::Error::msg)?;
    if polys.is_empty() {
        return Err(anyhow::anyhow!("The result would be empty"));
    }
    Ok(to_mesh(polys))
}
