use super::*;

const CANVAS: (i32, i32) = (100, 60);

#[test]
fn a_new_frame_goes_any_way_and_stays_on_the_canvas() {
    let from = Grip::New((40.0, 30.0));
    assert_eq!(dragged(from, (60.2, 50.0), false, CANVAS), Rect::new(40, 30, 20, 20));
    assert_eq!(dragged(from, (10.0, 5.0), false, CANVAS), Rect::new(10, 5, 30, 25), "up and left");
    assert_eq!(dragged(from, (500.0, -9.0), false, CANVAS), Rect::new(40, 0, 60, 30), "cut to the canvas");
}

#[test]
fn a_square_frame_stays_square_at_the_edge() {
    let r = dragged(Grip::New((40.0, 30.0)), (95.0, 40.0), true, CANVAS);
    assert_eq!(r, Rect::new(40, 30, 30, 30), "only 30 px are left below");
    let r = dragged(Grip::Handle((1, 1), Rect::new(10, 10, 20, 20)), (25.0, 40.0), true, CANVAS);
    assert_eq!(r, Rect::new(10, 10, 30, 30), "a corner keeps it square too");
}

#[test]
fn handles_move_their_own_sides() {
    let r = Rect::new(20, 10, 40, 30);
    assert_eq!(dragged(Grip::Handle((-1, 0), r), (30.0, 55.0), false, CANVAS), Rect::new(30, 10, 30, 30), "left side only");
    assert_eq!(dragged(Grip::Handle((0, 1), r), (0.0, 50.0), true, CANVAS), Rect::new(20, 10, 40, 40), "Shift leaves a side alone");
    assert_eq!(dragged(Grip::Handle((1, -1), r), (70.0, 4.0), false, CANVAS), Rect::new(20, 4, 50, 36));
    assert_eq!(dragged(Grip::Handle((-1, 0), r), (75.0, 0.0), false, CANVAS), Rect::new(60, 10, 15, 30), "past the far side it turns over");
}

#[test]
fn a_moved_frame_keeps_its_size() {
    let r = Rect::new(20, 10, 40, 30);
    assert_eq!(dragged(Grip::Move((30.0, 20.0), r), (35.0, 22.0), false, CANVAS), Rect::new(25, 12, 40, 30));
    assert_eq!(dragged(Grip::Move((30.0, 20.0), r), (900.0, -900.0), false, CANVAS), Rect::new(60, 0, 40, 30));
}

#[test]
fn handles_sit_on_the_frame() {
    let r = Rect::new(20, 10, 40, 30);
    assert_eq!((spot(r, (-1, -1)), spot(r, (0, 1)), spot(r, (1, 0))), ((20.0, 10.0), (40.0, 40.0), (60.0, 25.0)));
}
