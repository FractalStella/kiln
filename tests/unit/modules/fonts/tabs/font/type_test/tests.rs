use super::*;

#[test]
fn a_line_wraps_at_the_room_and_spaces_never_start_one() {
    let pieces = [(40.0, false), (40.0, false), (30.0, true), (40.0, false)];
    let at = wrap(&pieces, 100.0);
    assert_eq!(at, vec![(0.0, 0), (40.0, 0), (80.0, 0), (0.0, 1)]);
    // One piece wider than the room still gets a line.
    assert_eq!(wrap(&[(300.0, false)], 100.0), vec![(0.0, 0)]);
}

#[test]
fn a_word_goes_to_the_next_line_whole() {
    let pieces = [(40.0, false), (20.0, true), (30.0, false), (30.0, false), (30.0, false)];
    let at = wrap(&pieces, 100.0);
    assert_eq!(at, vec![(0.0, 0), (40.0, 0), (0.0, 1), (30.0, 1), (60.0, 1)]);
    // Moved to its own line, the word still has to end there.
    assert_eq!(wrap(&[(10.0, true), (85.0, false), (20.0, false)], 100.0), vec![(0.0, 0), (0.0, 1), (0.0, 2)]);
    // One longer than a line is cut where the line ends.
    assert_eq!(wrap(&[(60.0, false); 3], 100.0), vec![(0.0, 0), (0.0, 1), (0.0, 2)]);
}
