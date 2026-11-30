use super::emesh::*;
use glam::Vec3;
use rayon::prelude::*;
use std::collections::HashMap;

struct Island {
    item: usize,
    group: Vec<usize>,
    pts: HashMap<u32, [f32; 2]>,
    mnx: f32,
    mny: f32,
    w: f32,
    h: f32,
}

pub fn unwrap_atlas(items: &mut [(&mut EMesh, P3)], size: u32, margin: f32) -> usize {
    let size_f = size as f32;
    let islands: Vec<Island> = items
        .par_iter()
        .enumerate()
        .flat_map_iter(|(ii, (mesh, scl))| {
            let mesh: &EMesh = mesh;
            let et = EdgeTable::build(mesh);
            let nrm: Vec<Vec3> = mesh.faces.iter().map(|f| mesh.face_normal(f)).collect();
            let mut adj: Vec<Vec<u32>> = vec![vec![]; mesh.faces.len()];
            for fp in &et.faces {
                if fp[1] != u32::MAX {
                    adj[fp[0] as usize].push(fp[1]);
                    adj[fp[1] as usize].push(fp[0]);
                }
            }
            let mut seen = vec![false; mesh.faces.len()];
            let mut out = vec![];
            for s in 0..mesh.faces.len() {
                if seen[s] {
                    continue;
                }
                seen[s] = true;
                let mut group = vec![];
                let mut q = vec![s];
                while let Some(fi) = q.pop() {
                    group.push(fi);
                    for &nf in &adj[fi] {
                        let nf = nf as usize;
                        if !seen[nf] && nrm[nf].dot(nrm[s]) > 0.9995 {
                            seen[nf] = true;
                            q.push(nf);
                        }
                    }
                }
                let n = nrm[s];
                let rf = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
                let u = rf.cross(n).normalize_or_zero();
                let v = n.cross(u);
                let mut pts: HashMap<u32, [f32; 2]> = HashMap::new();
                let (mut mnx, mut mny, mut mxx, mut mxy) = (1e9f32, 1e9f32, -1e9f32, -1e9f32);
                for &fi in &group {
                    for &vi in &mesh.faces[fi].v {
                        if pts.contains_key(&vi) {
                            continue;
                        }
                        let p = mesh.verts[vi as usize];
                        let w = Vec3::new(p[0] * scl[0], p[1] * scl[1], p[2] * scl[2]);
                        let (x, y) = (w.dot(u), w.dot(v));
                        pts.insert(vi, [x, y]);
                        mnx = mnx.min(x);
                        mxx = mxx.max(x);
                        mny = mny.min(y);
                        mxy = mxy.max(y);
                    }
                }
                out.push(Island { item: ii, group, pts, mnx, mny, w: (mxx - mnx).max(1e-4), h: (mxy - mny).max(1e-4) });
            }
            out
        })
        .collect();
    if islands.is_empty() {
        return 0;
    }
    let fits = |d: f32| -> Option<Vec<[f32; 2]>> {
        let mut rects: Vec<(usize, f32, f32)> =
            islands.iter().enumerate().map(|(i, is)| (i, (is.w * d).ceil() + margin * 2.0, (is.h * d).ceil() + margin * 2.0)).collect();
        rects.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        let (mut x, mut y, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
        let mut pos = vec![[0.0f32; 2]; islands.len()];
        for (i, w, h) in rects {
            if w > size_f {
                return None;
            }
            if x + w > size_f {
                x = 0.0;
                y += row_h;
                row_h = 0.0;
            }
            if y + h > size_f {
                return None;
            }
            pos[i] = [x, y];
            x += w;
            row_h = row_h.max(h);
        }
        Some(pos)
    };
    let (mut lo, mut hi) = (0.5f32, 4096.0f32);
    let mut best = fits(lo);
    let mut bd = lo;
    if best.is_none() {
        lo = 0.05;
        best = fits(lo);
        bd = lo;
    }
    for _ in 0..18 {
        if best.is_none() {
            break;
        }
        let mid = (lo * hi).sqrt();
        if let Some(r) = fits(mid) {
            lo = mid;
            best = Some(r);
            bd = mid;
        } else {
            hi = mid;
        }
    }
    let d = bd * 0.985;
    let pos = fits(d).or(best).unwrap_or_else(|| vec![[0.0; 2]; islands.len()]);
    let mut per: Vec<Vec<(&Island, [f32; 2])>> = (0..items.len()).map(|_| vec![]).collect();
    for (i, is) in islands.iter().enumerate() {
        per[is.item].push((is, pos[i]));
    }
    items.par_iter_mut().zip(per.par_iter()).for_each(|((mesh, _), list)| {
        for (is, p) in list {
            for &fi in &is.group {
                let f = &mut mesh.faces[fi];
                f.uv =
                    f.v.iter()
                        .map(|vi| {
                            let [x, y] = is.pts[vi];
                            let (px, py) = (p[0] + margin + (x - is.mnx) * d, p[1] + margin + (y - is.mny) * d);
                            [px / size_f, 1.0 - py / size_f]
                        })
                        .collect();
                f.tx = Tx { auto: false, ..Tx::default() };
            }
        }
    });
    islands.len()
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/atlas/tests.rs"]
mod tests;
