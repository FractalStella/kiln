use super::*;

fn square(x: f32, y: f32, size: f32) -> Vec<Vec2> {
    vec![vec2(x, y), vec2(x + size, y), vec2(x + size, y + size), vec2(x, y + size)]
}

fn area(parts: &[[Vec2; 3]]) -> f32 {
    parts.iter().map(|t| ((t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y)).abs() / 2.0).sum()
}

fn result_area(a: &[Vec<Vec2>], b: &[Vec<Vec2>], op: Op) -> f32 {
    area(&triangles(&boolean(a, b, op), 0.0))
}

#[test]
fn overlapping_squares_give_the_right_areas() {
    let (a, b) = (vec![square(0.0, 0.0, 10.0)], vec![square(5.0, 5.0, 10.0)]);
    for (op, expected, rings) in [(Op::Combine, 175.0, 1), (Op::Cut, 75.0, 1), (Op::Overlap, 25.0, 1), (Op::Exclude, 150.0, 2)] {
        let got = result_area(&a, &b, op);
        assert!((got - expected).abs() < 0.05, "{op:?}: {got}");
        assert_eq!(boolean(&a, &b, op).len(), rings, "{op:?}");
    }
}

#[test]
fn cutting_the_middle_leaves_a_hole_and_shared_edges_merge() {
    let a = vec![square(0.0, 0.0, 10.0)];
    let hole = boolean(&a, &[square(3.0, 3.0, 4.0)], Op::Cut);
    assert_eq!(hole.len(), 2);
    assert!((area(&triangles(&hole, 0.0)) - 84.0).abs() < 0.05);
    assert!(!inside(&hole, vec2(5.0, 5.0)) && inside(&hole, vec2(1.0, 1.0)));
    let joined = boolean(&a, &[square(10.0, 0.0, 10.0)], Op::Combine);
    assert_eq!((joined.len(), joined[0].len()), (1, 4), "{joined:?}");
    assert!(boolean(&a, &[square(30.0, 0.0, 5.0)], Op::Overlap).is_empty());
    assert!(result_area(&a, &a, Op::Cut) < 0.01);
}

#[test]
fn fine_filling_covers_the_same_area_and_text_follows_a_line() {
    let a = vec![vec![vec2(0.0, 0.0), vec2(20.0, 0.0), vec2(10.0, 15.0)]];
    assert!((area(&triangles(&a, 2.0)) - 150.0).abs() < 0.05);
    let line = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(10.0, 10.0)];
    let (at, turn) = along(&line, 15.0).unwrap();
    assert!((at - vec2(10.0, 5.0)).length() < 0.001 && (turn - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    assert!(along(&line, 25.0).is_none() && along(&line, -1.0).is_none());
}
