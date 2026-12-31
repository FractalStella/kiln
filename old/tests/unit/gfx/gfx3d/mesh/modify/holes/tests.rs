use super::*;

fn area(outline: &[u32], at: &[DVec2]) -> f64 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| at[*a as usize].perp_dot(at[*b as usize])).sum::<f64>() / 2.0
}
/// A square with this many round holes of as many corners.
fn plate(holes: usize, corners: usize) -> (Vec<Vec<u32>>, Vec<DVec2>) {
    let size = holes as f64 * 2.0;
    let mut at = vec![DVec2::ZERO, DVec2::X * size, DVec2::new(size, 2.0), DVec2::Y * 2.0];
    let mut loops = vec![vec![0, 1, 2, 3]];
    for h in 0..holes {
        let first = at.len() as u32;
        let middle = DVec2::new(h as f64 * 2.0 + 1.0, 1.0);
        at.extend((0..corners).map(|k| middle + DVec2::from_angle(-(k as f64) / corners as f64 * std::f64::consts::TAU + 0.1) * 0.6));
        loops.push((first..first + corners as u32).collect());
    }
    (loops, at)
}
#[test]
fn holes_become_plain_outlines_of_the_same_size() {
    for (holes, corners) in [(0, 0), (1, 4), (1, 32), (3, 12), (6, 5)] {
        let (loops, at) = if holes == 0 { (vec![vec![0, 1, 2]], vec![DVec2::ZERO, DVec2::X, DVec2::Y]) } else { plate(holes, corners) };
        let parts = without_holes(&loops, |p| at[p as usize]).unwrap();
        let whole: f64 = loops.iter().map(|l| area(l, &at)).sum();
        assert!((parts.iter().map(|p| area(p, &at)).sum::<f64>() - whole).abs() < 1e-9);
        assert!(parts.len() <= holes + 1, "{} parts for {holes} holes", parts.len());
        for part in &parts {
            let mut points = part.clone();
            points.sort_unstable();
            points.dedup();
            assert!(points.len() == part.len() && area(part, &at) > 0.0);
        }
    }
}
#[test]
fn a_shape_that_cannot_be_cut_is_refused() {
    let at = [DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::new(5.0, 5.0), DVec2::new(5.0, 6.0), DVec2::new(6.0, 5.0)];
    assert!(without_holes(&[vec![0, 1, 2], vec![3, 4, 5]], |p| at[p as usize]).is_none(), "the hole lies outside");
}
