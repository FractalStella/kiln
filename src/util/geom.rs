pub type P = [f32; 2];

/// An angle difference the short way round, in -π..π: a direction that crosses ±π between two moments must not sweep
/// through a whole turn.
pub fn short_turn(d: f32) -> f32 {
    (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub fn nearest_on_segment(p: P, a: P, b: P) -> (f32, f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let squared = dx * dx + dy * dy;
    let t = if squared < 1e-9 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / squared).clamp(0.0, 1.0) };
    let (x, y) = (a[0] + dx * t - p[0], a[1] + dy * t - p[1]);
    (t, (x * x + y * y).sqrt())
}
pub fn segment_distance(p: P, a: P, b: P) -> f32 {
    nearest_on_segment(p, a, b).1
}

/// The points of a line that matter: what is left out lies within `tolerance` of the line through the rest. The ends stay.
pub fn simplify_line(line: &[P], tolerance: f32) -> Vec<P> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    keep[line.len() - 1] = true;
    let mut parts = vec![(0, line.len() - 1)];
    while let Some((a, b)) = parts.pop() {
        let far = (a + 1..b).map(|k| (k, segment_distance(line[k], line[a], line[b]))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, _)) = far.filter(|(_, d)| *d > tolerance) {
            keep[k] = true;
            parts.extend([(a, k), (k, b)]);
        }
    }
    line.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// `simplify_line` for an outline that closes on itself (its first point is not repeated at the end).
pub fn simplify_loop(points: &[P], tolerance: f32) -> Vec<P> {
    if points.len() < 4 {
        return points.to_vec();
    }
    let from_start = |k: &usize| (points[*k][0] - points[0][0]).powi(2) + (points[*k][1] - points[0][1]).powi(2);
    // Two halves, cut where the outline is farthest from its start: one piece would have no length to measure from.
    let far = (1..points.len()).max_by(|a, b| from_start(a).total_cmp(&from_start(b))).unwrap_or(1);
    let mut back = points[far..].to_vec();
    back.push(points[0]);
    let mut out = simplify_line(&points[..=far], tolerance);
    out.pop();
    out.extend(simplify_line(&back, tolerance));
    out.pop();
    out
}

pub fn inside_polygon(p: P, corners: impl ExactSizeIterator<Item = P> + Clone) -> bool {
    let n = corners.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut last = corners.clone().last().unwrap_or(p);
    for here in corners {
        if (here[1] > p[1]) != (last[1] > p[1]) && p[0] < (last[0] - here[0]) * (p[1] - here[1]) / (last[1] - here[1]) + here[0] {
            inside = !inside;
        }
        last = here;
    }
    inside
}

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
