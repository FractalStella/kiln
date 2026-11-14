//! Turns a drawn glyph (an 8-bit coverage mask) into outlines: marching squares along the 50% level, a light smoothing pass,
//! Douglas-Peucker, then quadratic curves with real corners kept sharp.
use std::collections::HashMap;

pub type P = [f32; 2];

/// Twice the signed area of a closed polygon (image coordinates, y down).
pub fn area2(p: &[P]) -> f32 { let n = p.len(); (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum() }

/// Closed outlines of everything above half coverage, in pixel coordinates (pixel centres at +0.5). Ink is always on the same side of the
/// direction of travel, so holes come out wound the other way from outer edges.
pub fn contours(mask: &[u8], w: usize, h: usize) -> Vec<Vec<P>> {
    let v = |i: i32, j: i32| -> f32 { if i < 0 || j < 0 || i >= w as i32 || j >= h as i32 { 0.0 } else { mask[j as usize * w + i as usize] as f32 } };
    let node = |i: i32, j: i32| -> u32 { ((j + 1) as u32) * (w as u32 + 2) + (i + 1) as u32 };
    const T: f32 = 127.5;
    let mut segs: HashMap<u32, (u32, P)> = HashMap::new();
    let cross = |a: P, b: P, q: P| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
    for j in -1..h as i32 {
        for i in -1..w as i32 {
            // corners clockwise on screen: top-left, top-right, bottom-right, bottom-left
            let cn = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let val = [v(cn[0].0, cn[0].1), v(cn[1].0, cn[1].1), v(cn[2].0, cn[2].1), v(cn[3].0, cn[3].1)];
            let ins = [val[0] > T, val[1] > T, val[2] > T, val[3] > T];
            let n_in = ins.iter().filter(|x| **x).count();
            if n_in == 0 || n_in == 4 { continue; }
            let pos = |k: usize| -> P { [cn[k].0 as f32 + 0.5, cn[k].1 as f32 + 0.5] };
            // edge k joins corner k and corner k+1
            let eid = [2 * node(i, j), 2 * node(i + 1, j) + 1, 2 * node(i, j + 1), 2 * node(i, j) + 1];
            let ept = |k: usize| -> P { let (a, b) = (k, (k + 1) % 4); let t = (T - val[a]) / (val[b] - val[a]); let (pa, pb) = (pos(a), pos(b)); [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t] };
            let mut put = |ea: usize, eb: usize, q: P, ink_side: bool| {
                let (pa, pb) = (ept(ea), ept(eb)); let c = cross(pa, pb, q);
                if (c > 0.0) == ink_side { segs.insert(eid[ea], (eid[eb], pa)); } else { segs.insert(eid[eb], (eid[ea], pb)); }
            };
            let crossing: Vec<usize> = (0..4).filter(|k| ins[*k] != ins[(k + 1) % 4]).collect();
            if crossing.len() == 2 {
                let q = (0..4).find(|k| ins[*k]).unwrap_or(0); put(crossing[0], crossing[1], pos(q), true);
            } else {
                // saddle: the middle decides whether the two inked corners join
                let mid_in = (val[0] + val[1] + val[2] + val[3]) * 0.25 > T;
                for k in 0..4 { if ins[k] != mid_in { put((k + 3) % 4, k, pos(k), ins[k]); } }
            }
        }
    }
    let mut keys: Vec<u32> = segs.keys().copied().collect(); keys.sort_unstable();
    let mut out = Vec::new();
    for k in keys {
        let mut cur = k; let mut loop_pts = Vec::new();
        while let Some((next, p)) = segs.remove(&cur) { loop_pts.push(p); cur = next; }
        if loop_pts.len() >= 3 { out.push(loop_pts); }
    }
    out
}

/// One pass of a 1-2-1 average around a closed loop: takes the pixel stair-steps out without moving the shape.
pub fn relax(p: &[P]) -> Vec<P> {
    let n = p.len(); if n < 5 { return p.to_vec(); }
    (0..n).map(|i| { let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]); [a[0] * 0.25 + b[0] * 0.5 + c[0] * 0.25, a[1] * 0.25 + b[1] * 0.5 + c[1] * 0.25] }).collect()
}

fn seg_dist(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    let (x, y) = (a[0] + dx * t - p[0], a[1] + dy * t - p[1]); (x * x + y * y).sqrt()
}

/// Douglas-Peucker on a closed loop: the fewest points that stay within `tol` of the original.
pub fn simplify(p: &[P], tol: f32) -> Vec<P> {
    let n = p.len(); if n < 4 { return p.to_vec(); }
    // split the loop at the first point and the point farthest from it
    let far = (1..n).max_by(|a, b| { let d = |k: usize| (p[k][0] - p[0][0]).powi(2) + (p[k][1] - p[0][1]).powi(2); d(*a).total_cmp(&d(*b)) }).unwrap_or(n / 2);
    let mut keep = vec![false; n + 1]; keep[0] = true; keep[far] = true; keep[n] = true;
    let at = |k: usize| p[k % n];
    let mut stack = vec![(0usize, far), (far, n)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 { continue; }
        let (mut worst, mut wd) = (a, 0.0f32);
        for k in a + 1..b { let d = seg_dist(at(k), at(a), at(b)); if d > wd { wd = d; worst = k; } }
        if wd > tol { keep[worst] = true; stack.push((a, worst)); stack.push((worst, b)); }
    }
    (0..n).filter(|k| keep[*k]).map(|k| p[k]).collect()
}

/// Polygon to quadratic outline points `(x, y, on_curve)`. A vertex that turns more than `corner_deg` stays a sharp on-curve point;
/// the others become control points, with the curve leaving the straight part at most `reach` before the vertex so long strokes stay straight.
pub fn fit(poly: &[P], corner_deg: f32, reach: f32) -> Vec<(f32, f32, bool)> {
    let n = poly.len(); if n < 3 { return vec![]; }
    let mut out: Vec<(f32, f32, bool)> = Vec::with_capacity(n * 2);
    let push_on = |out: &mut Vec<(f32, f32, bool)>, q: P| { if let Some(l) = out.last() { if l.2 && (l.0 - q[0]).abs() + (l.1 - q[1]).abs() < 0.2 { return; } } out.push((q[0], q[1], true)); };
    let cos_lim = corner_deg.to_radians().cos();
    for i in 0..n {
        let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        let (ux, uy) = (b[0] - a[0], b[1] - a[1]); let (vx, vy) = (c[0] - b[0], c[1] - b[1]);
        let (lu, lv) = ((ux * ux + uy * uy).sqrt(), (vx * vx + vy * vy).sqrt());
        if lu < 1e-4 || lv < 1e-4 { continue; }
        let cosang = (ux * vx + uy * vy) / (lu * lv);
        if cosang < cos_lim { push_on(&mut out, b); continue; }
        let (ru, rv) = ((lu * 0.5).min(reach), (lv * 0.5).min(reach));
        push_on(&mut out, [b[0] - ux / lu * ru, b[1] - uy / lu * ru]);
        out.push((b[0], b[1], false));
        push_on(&mut out, [b[0] + vx / lv * rv, b[1] + vy / lv * rv]);
    }
    if out.len() > 2 { let (f, l) = (out[0], out[out.len() - 1]); if f.2 && l.2 && (f.0 - l.0).abs() + (f.1 - l.1).abs() < 0.2 { out.pop(); } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn disc(w: usize, cx: f32, cy: f32, r: f32) -> Vec<u8> { (0..w * w).map(|k| { let (x, y) = ((k % w) as f32 + 0.5, (k / w) as f32 + 0.5); let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt(); ((r - d + 0.5).clamp(0.0, 1.0) * 255.0) as u8 }).collect() }
    #[test] fn disc_gives_one_loop_of_the_right_size() {
        let m = disc(64, 32.0, 32.0, 20.0); let c = contours(&m, 64, 64); assert_eq!(c.len(), 1);
        let a = area2(&c[0]).abs() * 0.5; let want = std::f32::consts::PI * 400.0; assert!((a - want).abs() / want < 0.02, "{a} vs {want}");
        let s = simplify(&relax(&c[0]), 0.5); assert!(s.len() >= 8 && s.len() < c[0].len());
        assert!(fit(&s, 50.0, 14.0).iter().any(|p| !p.2));
    }
    #[test] fn ring_has_a_hole_wound_the_other_way() {
        let (o, i) = (disc(64, 32.0, 32.0, 24.0), disc(64, 32.0, 32.0, 12.0)); let m: Vec<u8> = o.iter().zip(&i).map(|(a, b)| a.saturating_sub(*b)).collect();
        let c = contours(&m, 64, 64); assert_eq!(c.len(), 2); assert!(area2(&c[0]) * area2(&c[1]) < 0.0);
        // ink on the positive side: the outer edge has positive area in image coordinates
        let outer = c.iter().max_by(|a, b| area2(a).abs().total_cmp(&area2(b).abs())).unwrap(); assert!(area2(outer) > 0.0);
    }
    #[test] fn touching_the_border_still_closes() { let m = vec![255u8; 16 * 16]; let c = contours(&m, 16, 16); assert_eq!(c.len(), 1); assert!((area2(&c[0]).abs() * 0.5 - 256.0).abs() < 1.0); }
    #[test] fn square_keeps_its_corners() { let sq = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]; let f = fit(&sq, 50.0, 14.0); assert_eq!(f.len(), 4); assert!(f.iter().all(|p| p.2)); }
}
