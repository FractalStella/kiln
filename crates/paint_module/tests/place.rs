//! Tests of the box round a layer: where its handles are, and what dragging them does.

use kiln_layers::received::Lies;
use kiln_paint_module::place::{Grip, Keys, dragged, grip_at, mirrored, moved, sized, stands, turn_handle, turned};

const NONE: Keys = Keys { alt: false, shift: false };
const SHIFT: Keys = Keys { alt: false, shift: true };
const ALT: Keys = Keys { alt: true, shift: false };

/// A picture of 40 by 20 pixels at (10, 30).
fn plain() -> Lies {
    Lies { size: [40, 20], corners: [[10.0, 30.0], [50.0, 30.0], [50.0, 50.0], [10.0, 50.0]], smooth: true }
}

#[track_caller]
fn near(one: Lies, corners: [[f32; 2]; 4]) {
    let far = one.corners.iter().flatten().zip(corners.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far < 0.01, "{:?} is not {corners:?}", one.corners);
}

fn close(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.01
}

#[test]
fn a_box_says_how_it_stands() {
    let now = stands(&plain());
    assert_eq!((now.middle, now.size, now.turn), ([30.0, 40.0], [40.0, 20.0], 0.0));
    for turn in [-170.0, -90.0, -15.0, 0.0, 45.0, 90.0, 179.0] {
        let now = stands(&turned(&plain(), turn));
        assert!(close(now.turn, turn) && close(now.size[0], 40.0) && close(now.middle[1], 40.0), "{turn}: {now:?}");
    }
    for left_right in [true, false] {
        let other = mirrored(&plain(), left_right);
        assert!(other != plain() && close(stands(&other).turn, 0.0), "mirrored is not turned");
        near(mirrored(&other, left_right), plain().corners);
    }
}

#[test]
fn a_press_takes_hold_of_what_is_there() {
    let lies = plain();
    let at = |x, y| grip_at(&lies, [x, y], 4.0);
    assert_eq!(at(10.0, 30.0), Some(Grip::Scale([-1, -1])));
    assert_eq!(at(51.0, 40.0), Some(Grip::Scale([1, 0])));
    assert_eq!(at(25.0, 38.0), Some(Grip::Move));
    let [x, y] = turn_handle(&lies, [1, 1], 5.0);
    assert!(x > 50.0 && y > 50.0);
    assert_eq!(at(x, y), Some(Grip::Turn));
    assert_eq!(at(20.0, 24.0), Some(Grip::Turn), "close to the box");
    assert_eq!(at(20.0, 0.0), None);
    assert_eq!(grip_at(&lies, [30.0, 40.0], 0.5), Some(Grip::Move), "a small one can be moved too");
    assert_eq!(grip_at(&lies, [60.0, 55.0], 0.5), Some(Grip::Scale([1, 1])), "and scaled from outside");
    assert_eq!(grip_at(&Lies::waiting([100, 100]), [50.0, 50.0], 4.0), None, "there is nothing yet");
}

#[test]
fn it_moves_by_whole_pixels() {
    let go = |keys| dragged(&plain(), Grip::Move, [20.0, 40.0], [25.4, 32.7], keys);
    near(go(NONE), moved(&plain(), [5.0, -7.0]).corners);
    near(go(SHIFT), moved(&plain(), [0.0, -7.0]).corners);
}

#[test]
fn a_side_or_a_corner_is_pulled_and_the_other_stays() {
    let pull = |way, to, keys| dragged(&plain(), Grip::Scale(way), [50.0, 50.0], to, keys);
    near(pull([1, 1], [60.0, 55.0], NONE), [[10.0, 30.0], [60.0, 30.0], [60.0, 55.0], [10.0, 55.0]]);
    near(pull([1, 0], [60.0, 90.0], NONE), [[10.0, 30.0], [60.0, 30.0], [60.0, 50.0], [10.0, 50.0]]);
    near(pull([1, 1], [90.0, 51.0], SHIFT), [[10.0, 30.0], [90.0, 30.0], [90.0, 70.0], [10.0, 70.0]]);
    near(pull([1, 0], [60.0, 50.0], ALT), [[0.0, 30.0], [60.0, 30.0], [60.0, 50.0], [0.0, 50.0]]);
    // Past the other side it is mirrored, and it never gets too small to be seen.
    let over = pull([1, 0], [-30.0, 50.0], NONE);
    near(over, [[10.0, 30.0], [-30.0, 30.0], [-30.0, 50.0], [10.0, 50.0]]);
    assert!(stands(&pull([1, 1], [10.0, 30.0], NONE)).size.iter().all(|side| *side > 0.0));
}

#[test]
fn a_turned_box_is_pulled_along_its_own_sides() {
    let lies = turned(&plain(), 90.0);
    // Its right side is below now.
    let long = dragged(&lies, Grip::Scale([1, 0]), [30.0, 60.0], [30.0, 70.0], NONE);
    let now = stands(&long);
    assert!(close(now.size[0], 50.0) && close(now.size[1], 20.0) && close(now.turn, 90.0), "{now:?}");
}

#[test]
fn it_turns_round_its_middle_and_in_steps_with_shift() {
    // From the right of the middle to below it.
    let turn = |to, keys| stands(&dragged(&plain(), Grip::Turn, [60.0, 40.0], to, keys));
    let now = turn([30.0, 70.0], NONE);
    assert!(close(now.turn, 90.0) && close(now.middle[0], 30.0) && close(now.middle[1], 40.0));
    assert!(close(turn([60.0, 47.0], SHIFT).turn, 15.0));
}

#[test]
fn a_size_that_is_typed_keeps_the_middle() {
    let now = stands(&sized(&turned(&plain(), 30.0), [80.0, 10.0]));
    assert!(close(now.size[0], 80.0) && close(now.size[1], 10.0) && close(now.turn, 30.0) && close(now.middle[0], 30.0), "{now:?}");
}
