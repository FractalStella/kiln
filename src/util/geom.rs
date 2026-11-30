pub type P = [f32; 2];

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

#[cfg(test)]
#[path = "../../tests/unit/util/geom/tests.rs"]
mod tests;
