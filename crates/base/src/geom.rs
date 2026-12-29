//! Plane geometry: lines, outlines and angles.

/// A point: x, y.
pub type Point = [f32; 2];

/// Turns an angle difference (in radians) into the shortest way round: three quarters of a turn right is one quarter left.
pub fn short_turn(d: f32) -> f32 {
    (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Finds the place on the line from `a` to `b` that is closest to `p`: 0 is `a`, 1 is `b`, 0.5 is halfway. Also gives the
/// distance to it.
pub fn nearest_on_segment(p: Point, a: Point, b: Point) -> (f32, f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let squared = dx * dx + dy * dy;
    let t = if squared < 1e-9 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / squared).clamp(0.0, 1.0) };
    let (x, y) = (a[0] + dx * t - p[0], a[1] + dy * t - p[1]);
    (t, (x * x + y * y).sqrt())
}

/// Measures how far `p` is from the line between `a` and `b`.
pub fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    nearest_on_segment(p, a, b).1
}

/// Removes the points a drawn line can do without. The line moves by `tolerance` at most, and both ends stay.
/// This is the Ramer-Douglas-Peucker method: keep the point farthest from a straight line, then do the same on each side.
pub fn simplify_line(line: &[Point], tolerance: f32) -> Vec<Point> {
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

/// Does the same as `simplify_line` for a closed shape (its first point is not repeated at the end).
pub fn simplify_loop(points: &[Point], tolerance: f32) -> Vec<Point> {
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

/// Tells whether `p` is inside the shape with these corners. It counts the edges on one side of `p`: an odd number means
/// inside.
pub fn inside_polygon(p: Point, corners: impl ExactSizeIterator<Item = Point> + Clone) -> bool {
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
