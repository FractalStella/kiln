use super::*;

const AT: Spot = Spot { middle: Vec2::new(100.0, 50.0), height: 20.0, turn: 0.0 };

#[test]
fn a_drag_moves_sizes_and_turns_about_the_middle() {
    let (from, to) = (Vec2::new(110.0, 50.0), Vec2::new(120.0, 50.0));
    assert!(AT.dragged(Grip::Move, from, to, false).middle == Vec2::new(110.0, 50.0));
    assert_eq!(AT.dragged(Grip::Size, from, to, false).height, 40.0);
    assert_eq!(AT.dragged(Grip::Size, from, AT.middle, false).height, LEAST);
    let turned = AT.dragged(Grip::Turn, from, Vec2::new(100.0, 60.0), false);
    assert!((turned.turn - 90.0).abs() < 0.01);
    let even = AT.dragged(Grip::Turn, from, Vec2::new(110.0, 52.5), true);
    assert_eq!(even.turn, 15.0);
}
#[test]
fn corners_go_row_by_row_and_turn_with_it() {
    let at = AT.corners(2.0);
    assert_eq!(at, [(80.0, 40.0), (120.0, 40.0), (80.0, 60.0), (120.0, 60.0)].map(Vec2::from));
    let turned = Spot { turn: 90.0, ..AT }.corners(2.0);
    assert!(turned[0].distance(Vec2::new(110.0, 30.0)) < 0.01, "{:?}", turned[0]);
}
#[test]
fn words_become_a_picture_and_none_have_none() {
    let words = |words: &str| Words { words: words.into(), font: fonts::DEFAULT.into(), bold: false, italic: false };
    let made = words("Hi").picture([200, 10, 10]).unwrap();
    assert!(made.h > EM as i32 / 3 && made.d.chunks(4).any(|c| c == [200, 10, 10, 255]));
    assert!(words(" ").picture([0; 3]).is_none());
}
