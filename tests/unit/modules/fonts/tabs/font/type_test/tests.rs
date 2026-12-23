use super::*;

#[test]
fn a_line_wraps_at_the_room_and_spaces_never_start_one() {
    let pieces = [(40.0, false), (40.0, false), (30.0, true), (40.0, false)];
    let at = wrap(&pieces, 100.0);
    assert_eq!(at, vec![(0.0, 0), (40.0, 0), (80.0, 0), (0.0, 1)]);
    // One piece wider than the room still gets a line.
    assert_eq!(wrap(&[(300.0, false)], 100.0), vec![(0.0, 0)]);
}
