//! Bounding-volume hierarchy for ray picking: O(log n) per ray instead of testing every triangle.
//! Built in parallel (rayon) only when a mesh actually changes (cached by the picker per object revision).
use glam::Vec3;

#[derive(Clone, Copy)]
struct Node { min: Vec3, max: Vec3, a: u32, b: u32, count: u32 } // leaf: count>0, a=first prim slot; inner: a,b = children
pub struct Bvh { nodes: Vec<Node>, prims: Vec<u32> }

fn slab(min: Vec3, max: Vec3, o: Vec3, inv: Vec3, tmax: f32) -> bool {
    let t0 = (min - o) * inv; let t1 = (max - o) * inv;
    let tn = t0.min(t1).max_element().max(0.0); let tf = t0.max(t1).min_element().min(tmax);
    tn <= tf
}
/// Ray vs AABB: entry distance, if hit within `tmax`.
pub fn ray_aabb(min: Vec3, max: Vec3, o: Vec3, d: Vec3, tmax: f32) -> Option<f32> {
    let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z); let t0 = (min - o) * inv; let t1 = (max - o) * inv;
    let tn = t0.min(t1).max_element().max(0.0); let tf = t0.max(t1).min_element().min(tmax); if tn <= tf { Some(tn) } else { None }
}

fn build_rec(prims: &mut [u32], lo: &[Vec3], hi: &[Vec3], cen: &[Vec3]) -> Vec<Node> {
    let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    let (mut cmn, mut cmx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for &p in prims.iter() { mn = mn.min(lo[p as usize]); mx = mx.max(hi[p as usize]); cmn = cmn.min(cen[p as usize]); cmx = cmx.max(cen[p as usize]); }
    if prims.len() <= 4 { return vec![Node { min: mn, max: mx, a: 0, b: 0, count: prims.len() as u32 }]; }
    let ext = cmx - cmn; let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
    let mid = prims.len() / 2;
    prims.select_nth_unstable_by(mid, |a, b| cen[*a as usize][axis].partial_cmp(&cen[*b as usize][axis]).unwrap_or(std::cmp::Ordering::Equal));
    let (l, r) = prims.split_at_mut(mid);
    let (ln, rn) = if l.len() + r.len() > 8192 { rayon::join(|| build_rec(l, lo, hi, cen), || build_rec(r, lo, hi, cen)) } else { (build_rec(l, lo, hi, cen), build_rec(r, lo, hi, cen)) };
    let mut nodes = Vec::with_capacity(1 + ln.len() + rn.len());
    nodes.push(Node { min: mn, max: mx, a: 1, b: 1 + ln.len() as u32, count: 0 });
    let (off_l, off_r) = (1u32, 1 + ln.len() as u32);
    for (src, off) in [(ln, off_l), (rn, off_r)] { for mut n in src { if n.count == 0 { n.a += off; n.b += off; } nodes.push(n); } }
    nodes
}
impl Bvh {
    /// Build over per-primitive boxes. Leaf `first` indices refer to the internal reordered list, use `prim()`.
    pub fn build(lo: &[Vec3], hi: &[Vec3]) -> Bvh {
        let cen: Vec<Vec3> = lo.iter().zip(hi).map(|(a, b)| (*a + *b) * 0.5).collect();
        let mut prims: Vec<u32> = (0..lo.len() as u32).collect();
        if prims.is_empty() { return Bvh { nodes: vec![], prims }; }
        // leaf `a` must be offset into `prims`: build_rec leaves a=0, so patch afterwards by walking in order
        let mut nodes = build_rec(&mut prims, lo, hi, &cen);
        fn fix(nodes: &mut [Node], i: usize, first: u32) -> u32 { // returns number of prims in subtree
            if nodes[i].count > 0 { nodes[i].a = first; return nodes[i].count; }
            let (l, r) = (nodes[i].a as usize, nodes[i].b as usize); let nl = fix(nodes, l, first); nl + fix(nodes, r, first + nl)
        }
        fix(&mut nodes, 0, 0);
        Bvh { nodes, prims }
    }
    /// Closest hit: `test(prim, tmax)` returns the hit distance for a primitive. Returns (prim, t).
    pub fn closest(&self, o: Vec3, d: Vec3, mut tmax: f32, mut test: impl FnMut(u32, f32) -> Option<f32>) -> Option<(u32, f32)> {
        if self.nodes.is_empty() { return None; }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z); let mut best = None; let mut stack = [0u32; 64]; let mut sp = 1;
        while sp > 0 {
            sp -= 1; let n = &self.nodes[stack[sp] as usize];
            if !slab(n.min, n.max, o, inv, tmax) { continue; }
            if n.count > 0 { for k in n.a..n.a + n.count { let p = self.prims[k as usize]; if let Some(t) = test(p, tmax) { if t < tmax { tmax = t; best = Some((p, t)); } } } }
            else if sp + 2 <= stack.len() { stack[sp] = n.b; stack[sp + 1] = n.a; sp += 2; }
        }
        best
    }
}

/// Triangle BVH of one mesh (local space). Each triangle remembers the polygon face it came from.
pub struct MeshBvh { bvh: Bvh, tris: Vec<[Vec3; 3]>, face: Vec<u32> }
pub struct Hit { pub t: f32, pub face: u32, pub normal: Vec3 }
impl MeshBvh {
    pub fn build(m: &super::emesh::EMesh) -> MeshBvh { Self::build_with(m, &m.verts) }
    /// Same topology as `m`, positions from `verts` (shape-key blended / skinned).
    pub fn build_with(m: &super::emesh::EMesh, verts: &[super::emesh::P3]) -> MeshBvh {
        use rayon::prelude::*;
        let t = m.triangles();
        let tris: Vec<[Vec3; 3]> = t.par_iter().map(|&(_, a, b, c)| [super::emesh::v3(verts[a as usize]), super::emesh::v3(verts[b as usize]), super::emesh::v3(verts[c as usize])]).collect();
        let lo: Vec<Vec3> = tris.par_iter().map(|t| t[0].min(t[1]).min(t[2])).collect(); let hi: Vec<Vec3> = tris.par_iter().map(|t| t[0].max(t[1]).max(t[2])).collect();
        MeshBvh { bvh: Bvh::build(&lo, &hi), tris, face: t.iter().map(|x| x.0).collect() }
    }
    /// Ray in mesh-local space (direction need not be normalised; `t` is in units of `d`). Double-sided.
    pub fn raycast(&self, o: Vec3, d: Vec3, tmax: f32) -> Option<Hit> {
        let tris = &self.tris;
        self.bvh.closest(o, d, tmax, |p, tm| tri_hit(&tris[p as usize], o, d).filter(|t| *t < tm)).map(|(p, t)| {
            let tr = &tris[p as usize]; Hit { t, face: self.face[p as usize], normal: (tr[1] - tr[0]).cross(tr[2] - tr[0]).normalize_or_zero() }
        })
    }
}
/// Möller-Trumbore, double-sided.
pub fn tri_hit(t: &[Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
    let e1 = t[1] - t[0]; let e2 = t[2] - t[0]; let p = d.cross(e2); let det = e1.dot(p);
    if det.abs() < 1e-12 { return None; }
    let inv = 1.0 / det; let s = o - t[0]; let u = s.dot(p) * inv; if !(0.0..=1.0).contains(&u) { return None; }
    let q = s.cross(e1); let v = d.dot(q) * inv; if v < 0.0 || u + v > 1.0 { return None; }
    let tt = e2.dot(q) * inv; if tt > 1e-6 { Some(tt) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn raycast_matches_bruteforce() {
        let mut m = super::super::emesh::make_sphere(1.0, 24, 16); let s = super::super::emesh::make_box(0.4, 0.4, 0.4); super::super::emesh::append_mesh(&mut m, &s, &|p| [p[0] + 0.3, p[1], p[2] + 2.0], false);
        let b = MeshBvh::build(&m);
        for i in 0..200 { let a = i as f32 * 0.37; let o = Vec3::new(a.sin() * 5.0, (a * 1.3).cos() * 3.0, a.cos() * 5.0); let d = (Vec3::new(0.1, 0.0, 0.5) - o).normalize();
            let brute = m.triangles().iter().filter_map(|&(_, x, y, z)| tri_hit(&[super::super::emesh::v3(m.verts[x as usize]), super::super::emesh::v3(m.verts[y as usize]), super::super::emesh::v3(m.verts[z as usize])], o, d)).fold(f32::INFINITY, f32::min);
            let h = b.raycast(o, d, f32::INFINITY).map(|h| h.t).unwrap_or(f32::INFINITY); assert!((brute - h).abs() < 1e-4 || (brute.is_infinite() && h.is_infinite()), "{i}: {brute} vs {h}"); }
    }
}
