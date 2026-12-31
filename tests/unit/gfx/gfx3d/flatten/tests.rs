use super::*;

/// A sheet of `n` by `n` squares, bent by `bend`.
fn sheet(n: usize, bend: impl Fn(f64, f64) -> DVec3) -> Surface {
    let points = (0..=n).flat_map(|y| (0..=n).map(move |x| (x, y))).map(|(x, y)| bend(x as f64 / n as f64, y as f64 / n as f64));
    let at = |x: usize, y: usize| y * (n + 1) + x;
    let loops = (0..n).flat_map(|y| (0..n).map(move |x| vec![at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]));
    Surface { points: points.collect(), loops: loops.collect() }
}
/// How much the longest and the shortest edge changed, as shares of their lengths.
fn change(s: &Surface, at: &[DVec2]) -> (f64, f64) {
    let edges = s.loops.iter().flat_map(|l| (0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()])));
    edges
        .map(|(a, b)| at[a].distance(at[b]) / s.points[a].distance(s.points[b]))
        .fold((f64::MAX, f64::MIN), |x, d| (x.0.min(d), x.1.max(d)))
}

#[test]
fn a_rolled_sheet_unrolls() {
    let roll = sheet(12, |x, y| DVec3::new(x.cos(), y, x.sin()));
    let mut at = roll.flatten(&HashMap::new());
    roll.stand_up(&mut at);
    let (least, most) = change(&roll, &at);
    assert!(least > 0.99 && most < 1.01, "{least} {most}");
    assert!(area(&roll.loops, &at) > 0.0 && at.iter().all(|p| p.min_element() > -1e-9));
}
#[test]
fn evening_out_keeps_sizes_better() {
    // A deep bowl: with its angles kept, its rim gets far too large or its middle too small.
    let bowl = sheet(16, |x, y| {
        let (x, y) = (x * 2.0 - 1.0, y * 2.0 - 1.0);
        DVec3::new(x, y, -(x * x + y * y) * 1.2)
    });
    let mut at = bowl.flatten(&HashMap::new());
    bowl.stand_up(&mut at);
    let spread = |at: &[DVec2]| change(&bowl, at).1 / change(&bowl, at).0;
    let even = bowl.even_out(at.clone(), &HashMap::new(), 12);
    assert!(spread(&even) < spread(&at) * 0.8, "{} to {}", spread(&at), spread(&even));
}
#[test]
fn only_an_open_surface_is_a_sheet() {
    let flat = sheet(3, |x, y| DVec3::new(x, y, 0.0));
    assert!(flat.is_sheet() && flat.is_disk());
    let mut with_hole = flat.clone();
    with_hole.loops.remove(4);
    assert!(with_hole.is_sheet() && !with_hole.is_disk());
    let cube = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    let closed = Surface { points: vec![DVec3::ZERO; 8], loops: cube.iter().map(|l| l.to_vec()).collect() };
    assert!(!closed.is_sheet());
}
