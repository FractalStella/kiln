use super::*;

/// A w by h picture, empty, with a ring of black lines 1 px thick around a 10 by 10 room (x and y 5..=14).
fn room(gap: bool) -> Vec<u8> {
    let (w, h) = (20, 20);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut line = |x: i32, y: i32| px[((y * w + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
    for i in 4..=15 {
        line(i, 4);
        line(i, 15);
        line(4, i);
        if !(gap && (8..=9).contains(&i)) {
            line(15, i);
        }
    }
    px
}
fn area(spans: &[(i32, i32, i32)]) -> i32 {
    spans.iter().map(|&(_, a, z)| z - a + 1).sum()
}

#[test]
fn a_gap_in_the_lines_leaks_unless_it_is_closed() {
    let px = room(true);
    let open = region(&px, 20, 20, 9, 9, 0.0, None, 0, 0);
    assert!(area(&open) > 300, "the plain fill runs out of the room: {}", area(&open));
    let closed = region(&px, 20, 20, 9, 9, 0.0, None, 2, 0);
    assert_eq!(area(&closed), 10 * 10, "closing the gap keeps the fill in the room");
    assert!(closed.iter().all(|&(y, a, z)| y >= 5 && y <= 14 && a >= 5 && z <= 15));
}

#[test]
fn a_closed_room_is_filled_whole_whatever_the_gap_setting() {
    let px = room(false);
    for gap in [0, 1, 3] {
        assert_eq!(area(&region(&px, 20, 20, 9, 9, 0.0, None, gap, 0)), 100, "gap {gap}");
    }
}

#[test]
fn expand_spreads_the_fill_under_the_lines() {
    let px = room(false);
    let grown = region(&px, 20, 20, 9, 9, 0.0, None, 0, 1);
    assert_eq!(area(&grown), 12 * 12, "one pixel further on every side");
    let held = region(&px, 20, 20, 9, 9, 0.0, Some(Rect::new(0, 0, 20, 10)), 0, 1);
    assert!(held.iter().all(|&(y, _, _)| y < 10), "a selection still limits it");
}

#[test]
fn a_click_in_a_narrow_spot_still_fills_when_gaps_are_closed() {
    let px = room(false);
    let spans = region(&px, 20, 20, 5, 5, 0.0, None, 3, 0);
    assert_eq!(area(&spans), 100, "next to a line the click is inside the eroded area's reach, so the plain region is used");
}

#[test]
fn a_click_next_to_a_line_still_closes_the_gap() {
    let px = room(true);
    let closed = region(&px, 20, 20, 5, 9, 0.0, None, 2, 0);
    assert_eq!(area(&closed), 10 * 10, "the click finds the room's middle beside it");
}
