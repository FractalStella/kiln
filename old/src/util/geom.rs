/// An arrow as three lines `width` wide: its shaft, then the two sides of its head at `to`. None when it has no length.
pub fn arrow_lines(from: (f32, f32), to: (f32, f32), width: f32) -> Vec<((f32, f32), (f32, f32))> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return vec![];
    }
    let (ux, uy) = (dx / len, dy / len);
    let head = (width * 3.5).max(10.0).min(len * 0.6);
    let wing = |side: f32| (to.0 - ux * head - uy * side * head * 0.6, to.1 - uy * head + ux * side * head * 0.6);
    vec![(from, to), (to, wing(1.0)), (to, wing(-1.0))]
}

/// Cuts a polygon without holes, also a hollow one, into triangles that all turn left. The numbers are places in `p`.
pub fn triangulate(p: &[glam::Vec2]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return vec![];
    }
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        * 0.5;
    let mut idx: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        idx.reverse();
    }
    let mut out = vec![];
    let mut guard = 0;
    let cross = |a: glam::Vec2, b: glam::Vec2, c: glam::Vec2| (b - a).perp_dot(c - a);
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (p[ia], p[ib], p[ic]);
            if cross(a, b, c) <= 1e-9 {
                continue;
            }
            if idx.iter().any(|&k| {
                k != ia && k != ib && k != ic && {
                    let q = p[k];
                    cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0
                }
            }) {
                continue;
            }
            cut = Some(i);
            out.push([ia, ib, ic]);
            break;
        }
        match cut {
            Some(i) => {
                idx.remove(i);
            }
            None => {
                let (a, b, c) = (idx[0], idx[1], idx[2]);
                out.push([a, b, c]);
                idx.remove(1);
            }
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

#[cfg(test)]
#[path = "../../tests/unit/util/geom/tests.rs"]
mod tests;
