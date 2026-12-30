use super::*;
#[test]
fn segments_measure_to_the_nearest_point_including_ends() {
    assert_eq!(nearest_on_segment([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), (0.5, 3.0));
    assert_eq!(segment_distance([-3.0, 4.0], [0.0, 0.0], [10.0, 0.0]), 5.0);
    assert_eq!(segment_distance([3.0, 4.0], [0.0, 0.0], [0.0, 0.0]), 5.0);
}
#[test]
fn polygons_know_their_inside() {
    let l = [[0.0, 0.0], [6.0, 0.0], [6.0, 3.0], [3.0, 3.0], [3.0, 6.0], [0.0, 6.0]];
    assert!(
        inside_polygon([1.0, 5.0], l.iter().copied())
            && inside_polygon([5.0, 1.0], l.iter().copied())
            && !inside_polygon([5.0, 5.0], l.iter().copied())
    );
    assert!(!inside_polygon([0.0, 0.0], l[..2].iter().copied()));
}

#[test]
fn an_arrow_is_a_shaft_and_a_head_at_its_end() {
    let lines = arrow_lines((0.0, 0.0), (40.0, 0.0), 2.0);
    assert_eq!(lines[0], ((0.0, 0.0), (40.0, 0.0)));
    assert!(lines[1..].iter().all(|(tip, wing)| *tip == (40.0, 0.0) && wing.0 < 40.0), "both sides start at the tip and go back");
    assert_eq!(lines[1].1.1, -lines[2].1.1, "one side each way");
    assert!(arrow_lines((1.0, 1.0), (1.0, 1.2), 3.0).is_empty(), "too short to point anywhere");
}

#[test]
fn a_direction_turns_the_short_way_round() {
    use std::f32::consts::PI;
    assert!((short_turn(PI * 1.9) + PI * 0.1).abs() < 1e-4);
    assert!((short_turn(-PI * 1.5) - PI * 0.5).abs() < 1e-4);
    assert!((short_turn(0.3) - 0.3).abs() < 1e-6);
}

#[test]
fn a_simplified_line_keeps_its_corners_and_ends() {
    let line = [[0.0, 0.0], [1.0, 0.1], [2.0, 0.0], [2.0, 1.0], [2.05, 2.0], [2.0, 3.0]];
    assert_eq!(simplify_line(&line, 0.2), [[0.0, 0.0], [2.0, 0.0], [2.0, 3.0]]);
    assert_eq!(simplify_line(&line, 0.0), line);
    let square = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0], [0.0, 2.0], [0.0, 1.0]];
    assert_eq!(simplify_loop(&square, 0.1), [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
}
#[test]
fn a_hollow_polygon_is_cut_into_triangles() {
    let l = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.0, 1.0], [0.0, 4.0]].map(glam::Vec2::from);
    let cut = triangulate(&l);
    assert_eq!(cut.len(), 3);
    assert!(cut.iter().all(|[a, b, c]| (l[*b] - l[*a]).perp_dot(l[*c] - l[*a]) > 0.0));
}
