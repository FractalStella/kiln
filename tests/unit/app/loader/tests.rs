use super::*;
#[test]
fn the_loading_bar_stays_inside_its_track_and_moves() {
    let mut seen = vec![];
    for k in 0..300 {
        let (a, b) = stripe(k as f64 * 0.037, 240.0);
        assert!(a >= 0.0 && b <= 240.0, "{a} {b}");
        seen.push(a as i32);
    }
    seen.sort();
    seen.dedup();
    assert!(seen.len() > 40);
}
