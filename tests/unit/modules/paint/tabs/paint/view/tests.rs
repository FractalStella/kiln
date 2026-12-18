use super::*;
use std::f32::consts::FRAC_PI_4;

#[test]
fn upright_canvas_is_left_out_of_the_background_whole() {
    let half = vec2(300.0, 200.0);
    assert_eq!(inscribed(half, 0.0), half);
}

#[test]
fn turned_canvas_leaves_out_only_what_it_covers() {
    let half = vec2(300.0, 200.0);
    for rot in [0.1f32, FRAC_PI_4, 1.2, 2.5, 4.0] {
        let a = inscribed(half, rot);
        // Every corner of the left-out rectangle lies inside the turned canvas.
        let (s, c) = rot.sin_cos();
        for (x, y) in [(a.x, a.y), (-a.x, a.y), (a.x, -a.y), (-a.x, -a.y)] {
            let (u, v) = (x * c + y * s, -x * s + y * c);
            assert!(u.abs() <= half.x + 0.01 && v.abs() <= half.y + 0.01, "rot {rot}: corner outside");
        }
        assert!(a.x <= half.x && a.y <= half.y);
    }
}

#[test]
fn square_turned_a_quarter_turn_keeps_its_inscribed_square() {
    let a = inscribed(vec2(100.0, 100.0), FRAC_PI_4);
    assert!((a.x - 70.71).abs() < 0.1 && (a.y - 70.71).abs() < 0.1);
}

#[test]
fn a_quarter_turn_of_a_wide_canvas_is_inside_it() {
    let a = inscribed(vec2(300.0, 100.0), std::f32::consts::FRAC_PI_2);
    assert!(a.x <= 100.01 && a.y <= 300.01);
}
