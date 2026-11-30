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
