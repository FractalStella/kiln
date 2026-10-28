//! Contour-fitted ("tight") mesh generation for a layer: alpha field -> marching-squares outline -> simplification -> boundary + interior points ->
//! Delaunay triangulation clipped to the outline. Everything is CPU work parallelised with rayon; no GPU readback beyond the layer's own alpha.
use rayon::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// outline simplification tolerance in pixels (also the sampling step of the alpha field)
    pub detail: f32,
    /// spacing of the interior points / boundary subdivision in pixels (<= 0 = automatic)
    pub density: f32,
    /// grow (>0) or shrink (<0) the outline in pixels
    pub margin: f32,
}
impl Default for Params { fn default() -> Self { Params { detail: 3.0, density: 0.0, margin: 2.0 } } }
pub struct Gen { pub pts: Vec<[f32; 2]>, pub tris: Vec<u32>, pub outline: usize }
const THR: i32 = 28;
const MAX_POINTS: usize = 3600;

/// `alpha` is w*h bytes, row 0 = top. Result points are in image pixels (x right, y DOWN, clamped to the image); triangles are counter-clockwise in y-UP space.
pub fn generate(alpha: &[u8], w: usize, h: usize, p: &Params) -> Gen {
    let empty = Gen { pts: vec![], tris: vec![], outline: 0 };
    if w == 0 || h == 0 || alpha.len() < w * h { return empty; }
    let s = (p.detail * 0.7).round().clamp(1.0, 12.0) as usize;
    let loops = outline_loops(alpha, w, h, s, p.margin);
    let loops: Vec<Vec<[f64; 2]>> = loops.into_iter().map(|l| simplify_closed(&l, (p.detail as f64 * 0.6).max(0.35))).filter(|l| l.len() >= 3 && area(l).abs() > (3.0 * s as f64).powi(2)).collect();
    if loops.is_empty() { return empty; }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for l in &loops { for q in l { x0 = x0.min(q[0]); x1 = x1.max(q[0]); y0 = y0.min(q[1]); y1 = y1.max(q[1]); } }
    let mut spacing = if p.density > 1.0 { p.density as f64 } else { ((x1 - x0).max(y1 - y0) / 9.0).max(6.0) };
    let total_area: f64 = loops.iter().map(|l| area(l).abs()).sum();
    while total_area / (spacing * spacing) > (MAX_POINTS as f64) * 0.8 { spacing *= 1.2; }
    // boundary points: subdivide long edges
    let mut pts: Vec<[f64; 2]> = vec![]; let max_edge = spacing * 1.15;
    for l in &loops { let n = l.len(); for i in 0..n { let (a, b) = (l[i], l[(i + 1) % n]); let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt(); let k = (d / max_edge).ceil().max(1.0) as usize; for j in 0..k { let u = j as f64 / k as f64; pts.push([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]); } } }
    let outline = pts.len();
    // interior points on a jittered grid, away from the boundary
    let segs: Vec<([f64; 2], [f64; 2])> = loops.iter().flat_map(|l| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()]))).collect();
    let (nx, ny) = (((x1 - x0) / spacing).ceil() as usize + 1, ((y1 - y0) / spacing).ceil() as usize + 1);
    let inner: Vec<[f64; 2]> = (0..nx * ny).into_par_iter().filter_map(|k| {
        let (i, j) = (k % nx, k / nx); let hs = |n: usize| ((n as f64 * 12.9898 + 78.233).sin() * 43758.5453).fract().abs() - 0.5;
        let q = [x0 + (i as f64 + 0.5 * (j % 2) as f64) * spacing + hs(k) * spacing * 0.2, y0 + j as f64 * spacing * 0.9 + hs(k + 7919) * spacing * 0.2];
        if !inside(&segs, q) { return None; }
        let dmin = segs.iter().map(|(a, b)| seg_dist(q, *a, *b)).fold(f64::MAX, f64::min); if dmin < spacing * 0.55 { None } else { Some(q) }
    }).collect();
    pts.extend(inner);
    let tris = delaunay(&pts);
    // keep triangles inside the outline (centroid and the three edge midpoints, nudged inwards)
    let keep: Vec<[u32; 3]> = tris.into_par_iter().filter(|t| {
        let (a, b, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
        if ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() < 1e-6 { return false; }
        let g = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]; if !inside(&segs, g) { return false; }
        [(a, b), (b, c), (c, a)].iter().all(|(p, q)| { let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]; inside(&segs, [m[0] + (g[0] - m[0]) * 0.12, m[1] + (g[1] - m[1]) * 0.12]) })
    }).collect();
    // compact vertices (boundary vertices first so `outline` stays meaningful), orient counter-clockwise in y-up space
    let mut remap = vec![u32::MAX; pts.len()]; let mut out_pts: Vec<[f32; 2]> = vec![]; let mut out_tris: Vec<u32> = vec![]; let mut out_outline = 0;
    let used: Vec<bool> = { let mut u = vec![false; pts.len()]; for t in &keep { for &v in t { u[v as usize] = true; } } u };
    for (i, q) in pts.iter().enumerate() { if used[i] { remap[i] = out_pts.len() as u32; out_pts.push([q[0].clamp(0.0, w as f64) as f32, q[1].clamp(0.0, h as f64) as f32]); if i < outline { out_outline += 1; } } }
    for t in &keep { let (a, b, c) = (t[0], t[1], t[2]); let (pa, pb, pc) = (pts[a as usize], pts[b as usize], pts[c as usize]);
        let cr = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);   // y-down cross: negative = counter-clockwise in y-up
        let (b, c) = if cr > 0.0 { (c, b) } else { (b, c) }; out_tris.extend_from_slice(&[remap[a as usize], remap[b as usize], remap[c as usize]]); }
    Gen { pts: out_pts, tris: out_tris, outline: out_outline }
}

fn area(l: &[[f64; 2]]) -> f64 { let n = l.len(); (0..n).map(|i| { let (a, b) = (l[i], l[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.0 }
fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 { let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l2 = (dx * dx + dy * dy).max(1e-12); let u = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0); ((a[0] + dx * u - p[0]).powi(2) + (a[1] + dy * u - p[1]).powi(2)).sqrt() }
/// even-odd point in polygon test over every loop (holes fall out naturally)
fn inside(segs: &[([f64; 2], [f64; 2])], q: [f64; 2]) -> bool {
    let mut c = false; for (a, b) in segs { if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0] { c = !c; } } c
}

/// Douglas-Peucker on a closed loop (anchored at the point farthest from point 0).
fn simplify_closed(l: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> {
    if l.len() < 4 { return l.to_vec(); }
    let far = (1..l.len()).max_by(|&a, &b| { let d = |i: usize| (l[i][0] - l[0][0]).powi(2) + (l[i][1] - l[0][1]).powi(2); d(a).partial_cmp(&d(b)).unwrap() }).unwrap();
    let mut a: Vec<[f64; 2]> = l[..=far].to_vec(); let mut b: Vec<[f64; 2]> = l[far..].to_vec(); b.push(l[0]);
    let (sa, sb) = (dp(&a, eps), dp(&b, eps)); a = sa; b = sb;
    let mut out = a; out.pop(); out.extend_from_slice(&b); out.pop(); out
}
fn dp(p: &[[f64; 2]], eps: f64) -> Vec<[f64; 2]> {
    if p.len() < 3 { return p.to_vec(); }
    let mut keep = vec![false; p.len()]; keep[0] = true; keep[p.len() - 1] = true; let mut stack = vec![(0usize, p.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        let (mut best, mut bi) = (0.0, i); for k in i + 1..j { let d = seg_dist(p[k], p[i], p[j]); if d > best { best = d; bi = k; } }
        if best > eps { keep[bi] = true; stack.push((i, bi)); stack.push((bi, j)); }
    }
    p.iter().zip(keep).filter(|(_, k)| *k).map(|(q, _)| *q).collect()
}

/// Marching squares on the max-pooled alpha field (step `s` px, dilated / eroded by `margin`). Loops are in image px.
fn outline_loops(alpha: &[u8], w: usize, h: usize, s: usize, margin: f32) -> Vec<Vec<[f64; 2]>> {
    let (gw, gh) = (w.div_ceil(s) + 2, h.div_ceil(s) + 2);
    let mut f: Vec<i16> = vec![0; gw * gh];
    f.par_chunks_mut(gw).enumerate().for_each(|(gy, row)| { if gy == 0 || gy + 1 >= gh { return; }
        let (py0, py1) = ((gy - 1) * s, ((gy - 1) * s + s).min(h));
        for gx in 1..gw - 1 { let (px0, px1) = ((gx - 1) * s, ((gx - 1) * s + s).min(w)); let mut m = 0u8;
            for y in py0..py1 { let r = &alpha[y * w + px0..y * w + px1]; for &a in r { if a > m { m = a; } } } row[gx] = m as i16; } });
    let r = (margin.abs() / s as f32).round() as usize;
    if r > 0 { let grow = margin > 0.0; f = box_filter(&f, gw, gh, r, grow); }
    // segments between edge ids: horizontal edge (x, y) -> id 2*(y*gw+x), vertical -> 2*(..)+1
    let val = |x: usize, y: usize| f[y * gw + x] as i32 - THR;
    let rows: Vec<Vec<(u64, u64)>> = (0..gh - 1).into_par_iter().map(|y| { let mut v = vec![];
        for x in 0..gw - 1 { let (a, b, c, d) = (val(x, y), val(x + 1, y), val(x + 1, y + 1), val(x, y + 1));
            let case = (a > 0) as u8 | ((b > 0) as u8) << 1 | ((c > 0) as u8) << 2 | ((d > 0) as u8) << 3; if case == 0 || case == 15 { continue; }
            let id = |dx: usize, dy: usize, vert: bool| -> u64 { (((y + dy) * gw + x + dx) as u64) * 2 + vert as u64 };
            let (t, r_, bt, l) = (id(0, 0, false), id(1, 0, true), id(0, 1, false), id(0, 0, true));
            let ctr = (a + b + c + d) > 0;
            match case { 1 | 14 => v.push((l, t)), 2 | 13 => v.push((t, r_)), 3 | 12 => v.push((l, r_)), 4 | 11 => v.push((r_, bt)), 6 | 9 => v.push((t, bt)), 7 | 8 => v.push((l, bt)),
                5 => { if ctr { v.push((t, r_)); v.push((l, bt)); } else { v.push((l, t)); v.push((r_, bt)); } }
                10 => { if ctr { v.push((l, t)); v.push((r_, bt)); } else { v.push((t, r_)); v.push((l, bt)); } } _ => {} } }
        v }).collect();
    let mut adj: HashMap<u64, [u64; 2]> = HashMap::new(); let mut deg: HashMap<u64, u8> = HashMap::new();
    for (a, b) in rows.into_iter().flatten() { for (p, q) in [(a, b), (b, a)] { let d = deg.entry(p).or_insert(0); if *d < 2 { adj.entry(p).or_insert([u64::MAX; 2])[*d as usize] = q; *d += 1; } } }
    let pos = |id: u64| -> [f64; 2] {
        let vert = id & 1 == 1; let k = (id >> 1) as usize; let (x, y) = (k % gw, k / gw);
        let (x2, y2) = if vert { (x, y + 1) } else { (x + 1, y) }; let (f0, f1) = (val(x, y) as f64, val(x2, y2) as f64);
        let u = if (f0 - f1).abs() < 1e-9 { 0.5 } else { (f0 / (f0 - f1)).clamp(0.0, 1.0) };
        let c = |gx: usize, gy: usize| [((gx as f64 - 1.0) * s as f64 + s as f64 / 2.0), ((gy as f64 - 1.0) * s as f64 + s as f64 / 2.0)];
        let (p0, p1) = (c(x, y), c(x2, y2)); [p0[0] + (p1[0] - p0[0]) * u, p0[1] + (p1[1] - p0[1]) * u]
    };
    let mut visited: std::collections::HashSet<u64> = std::collections::HashSet::new(); let mut keys: Vec<u64> = adj.keys().copied().collect(); keys.sort_unstable();
    let mut loops = vec![];
    for start in keys { if visited.contains(&start) { continue; }
        let mut l = vec![]; let (mut prev, mut cur) = (u64::MAX, start);
        loop { visited.insert(cur); l.push(pos(cur)); let n = adj[&cur]; let next = if n[0] != prev { n[0] } else { n[1] };
            if next == u64::MAX || next == start || visited.contains(&next) { break; } prev = cur; cur = next; }
        if l.len() >= 3 { loops.push(l); } }
    loops
}
fn box_filter(f: &[i16], gw: usize, gh: usize, r: usize, grow: bool) -> Vec<i16> {
    let pick = |a: i16, b: i16| if grow { a.max(b) } else { a.min(b) };
    let init = if grow { i16::MIN } else { i16::MAX };
    let mut tmp = vec![0i16; gw * gh];
    tmp.par_chunks_mut(gw).enumerate().for_each(|(y, row)| for x in 0..gw { let mut m = init; for xx in x.saturating_sub(r)..=(x + r).min(gw - 1) { m = pick(m, f[y * gw + xx]); } row[x] = m; });
    let mut out = vec![0i16; gw * gh];
    out.par_chunks_mut(gw).enumerate().for_each(|(y, row)| for x in 0..gw { let mut m = init; for yy in y.saturating_sub(r)..=(y + r).min(gh - 1) { m = pick(m, tmp[yy * gw + x]); } row[x] = m; });
    out
}

/// Bowyer-Watson Delaunay triangulation (f64). Duplicate points are skipped. Returns index triples into `pts`.
pub fn delaunay(pts: &[[f64; 2]]) -> Vec<[u32; 3]> {
    let n = pts.len(); if n < 3 { return vec![]; }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in pts { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); }
    let d = (x1 - x0).max(y1 - y0).max(1.0) * 20.0; let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut v: Vec<[f64; 2]> = pts.to_vec(); v.push([cx - d, cy - d]); v.push([cx + d, cy - d]); v.push([cx, cy + d]);
    #[derive(Clone, Copy)] struct T { a: u32, b: u32, c: u32, cx: f64, cy: f64, r2: f64 }
    let mk = |v: &[[f64; 2]], a: u32, b: u32, c: u32| -> T {
        let (p, q, r) = (v[a as usize], v[b as usize], v[c as usize]); let dd = 2.0 * (p[0] * (q[1] - r[1]) + q[0] * (r[1] - p[1]) + r[0] * (p[1] - q[1]));
        if dd.abs() < 1e-12 { return T { a, b, c, cx: 0.0, cy: 0.0, r2: -1.0 }; }
        let (p2, q2, r2) = (p[0] * p[0] + p[1] * p[1], q[0] * q[0] + q[1] * q[1], r[0] * r[0] + r[1] * r[1]);
        let ux = (p2 * (q[1] - r[1]) + q2 * (r[1] - p[1]) + r2 * (p[1] - q[1])) / dd; let uy = (p2 * (r[0] - q[0]) + q2 * (p[0] - r[0]) + r2 * (q[0] - p[0])) / dd;
        T { a, b, c, cx: ux, cy: uy, r2: (p[0] - ux).powi(2) + (p[1] - uy).powi(2) }
    };
    let mut tris = vec![mk(&v, n as u32, n as u32 + 1, n as u32 + 2)];
    for i in 0..n { let p = v[i];
        if (0..i).any(|j| (v[j][0] - p[0]).abs() < 1e-7 && (v[j][1] - p[1]).abs() < 1e-7) { continue; }
        let mut edges: Vec<(u32, u32)> = vec![]; let mut keep: Vec<T> = Vec::with_capacity(tris.len());
        for t in tris.drain(..) { if t.r2 >= 0.0 && (p[0] - t.cx).powi(2) + (p[1] - t.cy).powi(2) < t.r2 * (1.0 - 1e-12) { edges.extend_from_slice(&[(t.a, t.b), (t.b, t.c), (t.c, t.a)]); } else { keep.push(t); } }
        tris = keep;
        for (k, &(a, b)) in edges.iter().enumerate() { if edges.iter().enumerate().any(|(m, &(c, d))| m != k && ((c == a && d == b) || (c == b && d == a))) { continue; } tris.push(mk(&v, a, b, i as u32)); }
    }
    tris.into_iter().filter(|t| (t.a as usize) < n && (t.b as usize) < n && (t.c as usize) < n).map(|t| [t.a, t.b, t.c]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn disc(w: usize, h: usize, hole: bool) -> Vec<u8> { let mut a = vec![0u8; w * h]; for y in 0..h { for x in 0..w { let (dx, dy) = (x as f32 - w as f32 / 2.0, y as f32 - h as f32 / 2.0); let r = (dx * dx + dy * dy).sqrt(); if r < w as f32 * 0.35 && !(hole && r < w as f32 * 0.12) { a[y * w + x] = 255; } } } a }
    fn tri_area(g: &Gen) -> f32 { g.tris.chunks(3).map(|t| { let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]); ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0 }).map(|x| -x).sum() }
    #[test] fn disc_mesh_fits_the_shape() {
        let g = generate(&disc(200, 200, false), 200, 200, &Params::default());
        assert!(g.tris.len() > 30 && g.pts.len() > 20, "{} tris", g.tris.len());
        let a = tri_area(&g); let circle = std::f32::consts::PI * 70.0 * 70.0; assert!((a - circle).abs() / circle < 0.12, "area {a} vs {circle}");
        for t in g.tris.chunks(3) { let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]); let cr = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]); assert!(cr < 0.0, "triangles must be CCW in y-up"); }
        assert!(g.tris.iter().all(|&i| (i as usize) < g.pts.len()));
    }
    #[test] fn density_and_detail_change_vertex_count_and_margin_grows() {
        let a = disc(240, 240, false); let lo = generate(&a, 240, 240, &Params { density: 40.0, ..Default::default() }); let hi = generate(&a, 240, 240, &Params { density: 12.0, ..Default::default() });
        assert!(hi.pts.len() > lo.pts.len() * 2, "{} vs {}", hi.pts.len(), lo.pts.len());
        let m0 = generate(&a, 240, 240, &Params { margin: 0.0, ..Default::default() }); let m1 = generate(&a, 240, 240, &Params { margin: 12.0, ..Default::default() }); assert!(tri_area(&m1) > tri_area(&m0) * 1.1);
        let m2 = generate(&a, 240, 240, &Params { margin: -12.0, ..Default::default() }); assert!(tri_area(&m2) < tri_area(&m0) * 0.9);
    }
    #[test] fn holes_stay_empty() {
        let g = generate(&disc(240, 240, true), 240, 240, &Params { density: 14.0, ..Default::default() });
        let full = std::f32::consts::PI * (84.0f32.powi(2) - 29.0f32.powi(2)); let a = tri_area(&g); assert!((a - full).abs() / full < 0.15, "area {a} vs ring {full}");
        assert!(!g.tris.chunks(3).any(|t| { let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]); let (x, y) = ((a[0] + b[0] + c[0]) / 3.0 - 120.0, (a[1] + b[1] + c[1]) / 3.0 - 120.0); (x * x + y * y).sqrt() < 20.0 }));
    }
    #[test] fn transparent_layer_gives_nothing_and_delaunay_covers_a_square() {
        assert!(generate(&vec![0u8; 64 * 64], 64, 64, &Params::default()).tris.is_empty());
        let pts: Vec<[f64; 2]> = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [5.0, 5.0]]; let t = delaunay(&pts); assert_eq!(t.len(), 4);
    }
}
