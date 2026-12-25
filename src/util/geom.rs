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

#[cfg(test)]
#[path = "../../tests/unit/util/geom/tests.rs"]
mod tests;
