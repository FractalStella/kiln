use kiln_base::geom::*;
use std::f32::consts::PI;

#[test]
fn a_segment_is_measured_to_its_nearest_point_ends_included() {
    assert_eq!(nearest_on_segment([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), (0.5, 3.0));
    assert_eq!(nearest_on_segment([20.0, 0.0], [0.0, 0.0], [10.0, 0.0]), (1.0, 10.0));
    assert_eq!(segment_distance([-3.0, 4.0], [0.0, 0.0], [10.0, 0.0]), 5.0);
    assert_eq!(segment_distance([3.0, 4.0], [0.0, 0.0], [0.0, 0.0]), 5.0, "a segment without length is a point");
}

#[test]
fn an_outline_knows_its_inside() {
    let corner = [[0.0, 0.0], [6.0, 0.0], [6.0, 3.0], [3.0, 3.0], [3.0, 6.0], [0.0, 6.0]];
    let inside = |p| inside_polygon(p, corner.iter().copied());
    assert!(inside([1.0, 5.0]) && inside([5.0, 1.0]));
    assert!(!inside([5.0, 5.0]), "the missing quarter of an L is outside");
    assert!(!inside([-1.0, 1.0]));
    assert!(!inside_polygon([0.0, 0.0], corner[..2].iter().copied()), "two corners hold nothing");
}

#[test]
fn a_direction_turns_the_short_way_round() {
    for (turn, short) in [(PI * 1.9, -PI * 0.1), (-PI * 1.5, PI * 0.5), (0.3, 0.3), (PI * 4.2, PI * 0.2)] {
        assert!((short_turn(turn) - short).abs() < 1e-4, "{turn}");
    }
}

#[test]
fn a_simplified_line_keeps_its_corners_and_ends() {
    let line = [[0.0, 0.0], [1.0, 0.1], [2.0, 0.0], [2.0, 1.0], [2.05, 2.0], [2.0, 3.0]];
    assert_eq!(simplify_line(&line, 0.2), [[0.0, 0.0], [2.0, 0.0], [2.0, 3.0]]);
    assert_eq!(simplify_line(&line, 0.0), line);
    assert_eq!(simplify_line(&line[..2], 9.0), line[..2], "two points are already as simple as can be");
    assert!(simplify_line(&[], 1.0).is_empty());
}

#[test]
fn a_simplified_outline_stays_closed() {
    let square = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0], [0.0, 2.0], [0.0, 1.0]];
    assert_eq!(simplify_loop(&square, 0.1), [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
    assert_eq!(simplify_loop(&square[..3], 9.0), square[..3], "a triangle stays whole");
}
