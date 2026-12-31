use super::*;

const AT: Spot = Spot { middle: Vec2::new(100.0, 50.0), height: 20.0, wide: 1.0, turn: 0.0 };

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
fn a_side_makes_it_wider_or_higher_alone() {
    let (from, to) = (Vec2::new(110.0, 50.0), Vec2::new(120.0, 50.0));
    let size = |s: Spot| {
        let [a, b, c, _] = s.corners(2.0);
        (a.distance(b).round(), a.distance(c).round())
    };
    assert_eq!(size(AT.dragged(Grip::Wide, from, to, false)), (80.0, 20.0));
    assert_eq!(size(AT.dragged(Grip::High, Vec2::new(100.0, 60.0), Vec2::new(100.0, 80.0), false)), (40.0, 60.0));
    // Along its own sides when it is turned.
    let turned = Spot { turn: 90.0, ..AT };
    assert_eq!(size(turned.dragged(Grip::Wide, Vec2::new(100.0, 60.0), Vec2::new(100.0, 70.0), false)), (80.0, 20.0));
}
#[test]
fn what_waits_goes_back_one_change_at_a_time() {
    let image = Arc::new(Img { w: 1, h: 1, d: vec![0; 4] });
    let mut p = Placed {
        image,
        made_of: None,
        at: AT,
        grip: None,
        past: vec![],
        ahead: vec![],
        settled: AT,
        coat: Coat::new((1, 1)),
        drawn: None,
        seen: Mat4::IDENTITY,
    };
    for turn in [10.0, 20.0] {
        p.at.turn = turn;
        p.settle();
    }
    assert!(p.step(false) && p.at.turn == 10.0 && p.can_redo());
    assert!(p.step(true) && p.at.turn == 20.0 && !p.can_redo());
    assert!(p.step(false) && p.step(false) && p.at == AT);
    assert!(!p.step(false));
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
#[test]
fn a_flat_box_has_no_handles_over_its_middle() {
    let count = |w: f32, h: f32| sides([(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(Pos2::from)).count();
    assert_eq!([count(200.0, 200.0), count(200.0, 40.0), count(200.0, 20.0)], [4, 2, 0]);
}
