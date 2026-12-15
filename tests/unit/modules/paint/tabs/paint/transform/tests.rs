use super::*;

fn xf(w: i32, h: i32, c: (f32, f32)) -> Xform {
    Xform {
        doc: 1,
        layer: 0,
        tool: Tool::Select,
        area: None,
        shape: None,
        src: Img::new(w, h),
        c,
        scale: (1.0, 1.0),
        deg: 0.0,
        smooth: true,
        held: None,
        dirty: false,
        bounds: Rect::new(0, 0, 0, 0),
        hist: Hist::default(),
    }
}

fn held(x: &Xform, grab: Grab, at: (f32, f32)) -> Held {
    Held { grab, c: x.c, scale: x.scale, deg: x.deg, at }
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

#[test]
fn the_box_starts_on_the_piece_and_its_handles_sit_on_its_sides() {
    let x = xf(20, 10, (50.0, 40.0));
    assert!(near(x.handle((-1, -1)), (40.0, 35.0)));
    assert!(near(x.handle((1, 1)), (60.0, 45.0)));
    assert!(near(x.handle((0, -1)), (50.0, 35.0)));
}

#[test]
fn dragging_the_inside_moves_the_box() {
    let mut x = xf(20, 10, (50.0, 40.0));
    let h = held(&x, Grab::Move, (50.0, 40.0));
    x.drag(&h, (58.0, 33.0), false, false);
    assert!(near(x.c, (58.0, 33.0)) && x.dirty);
}

#[test]
fn a_corner_resizes_from_the_opposite_corner_and_alt_from_the_middle() {
    let mut x = xf(20, 10, (50.0, 40.0));
    let h = held(&x, Grab::Scale(1, 1), (60.0, 45.0));
    x.drag(&h, (80.0, 55.0), false, false);
    assert!(near(x.scale, (2.0, 2.0)), "{:?}", x.scale);
    assert!(near(x.handle((-1, -1)), (40.0, 35.0)), "the opposite corner stays");
    let mut y = xf(20, 10, (50.0, 40.0));
    y.drag(&held(&y, Grab::Scale(1, 1), (60.0, 45.0)), (70.0, 50.0), true, false);
    assert!(near(y.c, (50.0, 40.0)) && near(y.scale, (2.0, 2.0)), "Alt grows about the middle");
}

#[test]
fn an_edge_changes_one_side_only_and_shift_keeps_the_shape_on_a_corner() {
    let mut x = xf(20, 10, (50.0, 40.0));
    x.drag(&held(&x, Grab::Scale(1, 0), (60.0, 40.0)), (70.0, 90.0), false, false);
    assert!(near(x.scale, (1.5, 1.0)), "{:?}", x.scale);
    let mut y = xf(20, 10, (50.0, 40.0));
    y.drag(&held(&y, Grab::Scale(1, 1), (60.0, 45.0)), (80.0, 47.0), false, true);
    assert!((y.scale.0 - y.scale.1).abs() < 0.001, "{:?}", y.scale);
}

#[test]
fn turning_follows_the_pointer_around_the_middle_and_shift_snaps() {
    let mut x = xf(20, 10, (50.0, 40.0));
    x.drag(&held(&x, Grab::Turn, (70.0, 40.0)), (50.0, 60.0), false, false);
    assert!((x.deg - 90.0).abs() < 0.01, "{}", x.deg);
    x.drag(&held(&x, Grab::Turn, (70.0, 40.0)), (69.0, 46.0), false, true);
    assert_eq!(x.deg % 15.0, 0.0);
}

#[test]
fn a_turned_box_keeps_its_handles_on_its_corners() {
    let mut x = xf(20, 10, (0.0, 0.0));
    x.deg = 90.0;
    assert!(near(x.handle((1, 0)), (0.0, 10.0)), "{:?}", x.handle((1, 0)));
    assert!(near(x.local((0.0, 10.0)), (10.0, 0.0)));
}

#[test]
fn a_round_turn_handle_sits_outside_each_corner_and_turns_the_box() {
    let x = xf(20, 10, (50.0, 40.0));
    let t = x.turn_handle((1, 1), TURN_OUT);
    assert!(t.0 > 60.0 && t.1 > 45.0);
    let far = ((t.0 - 60.0).powi(2) + (t.1 - 45.0).powi(2)).sqrt();
    assert!((far - TURN_OUT).abs() < 0.01);
    assert!(matches!(x.grab_at(t, 1.0), Some(Grab::Turn)));
}

#[test]
fn a_press_grabs_a_handle_then_the_inside_then_the_ring_around() {
    let x = xf(200, 100, (500.0, 400.0));
    assert!(matches!(x.grab_at((600.0, 450.0), 1.0), Some(Grab::Scale(1, 1))));
    assert!(matches!(x.grab_at((500.0, 400.0), 1.0), Some(Grab::Move)));
    assert!(matches!(x.grab_at((500.0, 330.0), 1.0), Some(Grab::Turn)));
    assert!(x.grab_at((500.0, 100.0), 1.0).is_none());
}

fn pose(x: f32) -> Pose {
    Pose { c: (x, 0.0), scale: (1.0, 1.0), deg: 0.0, smooth: true }
}

#[test]
fn undo_steps_back_one_change_at_a_time() {
    let mut h = Hist::default();
    h.settle(pose(0.0), false);
    h.settle(pose(1.0), false);
    h.settle(pose(2.0), false);
    assert_eq!(h.back(pose(2.0)), Some(pose(1.0)));
    assert_eq!(h.back(pose(1.0)), Some(pose(0.0)));
    assert_eq!(h.back(pose(0.0)), None);
}

#[test]
fn redo_returns_and_a_new_change_clears_it() {
    let mut h = Hist::default();
    h.settle(pose(0.0), false);
    h.settle(pose(1.0), false);
    assert_eq!(h.back(pose(1.0)), Some(pose(0.0)));
    assert_eq!(h.forward(pose(0.0)), Some(pose(1.0)));
    h.back(pose(1.0));
    h.settle(pose(5.0), false);
    assert_eq!(h.forward(pose(5.0)), None);
}

#[test]
fn a_drag_in_progress_is_one_step() {
    let mut h = Hist::default();
    h.settle(pose(0.0), false);
    h.settle(pose(1.0), true);
    h.settle(pose(2.0), true);
    h.settle(pose(3.0), false);
    assert_eq!(h.back(pose(3.0)), Some(pose(0.0)));
    assert_eq!(h.back(pose(0.0)), None);
}
