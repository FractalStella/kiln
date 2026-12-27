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
