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
        mode: Mode::Free,
        quad: NO_QUAD,
        mesh_n: 4,
        mesh: [(0.0, 0.0); MESH_LEN],
        liq: None,
        liq_img: None,
        liq_ver: 0,
        liq_store: Vec::new(),
        liq_last: (0.0, 0.0),
        liq_rev: false,
        liq_touched: false,
        liq_patch: None,
        drawn: None,
        held: None,
        dirty: false,
        bounds: Rect::new(0, 0, 0, 0),
        mask: Img::new(w, h),
        hist: Hist::default(),
        whole: false,
        flipped: (false, false),
    }
}

fn held(x: &Xform, grab: Grab, at: (f32, f32)) -> Held {
    Held { grab, c: x.c, scale: x.scale, deg: x.deg, quad: x.quad, mesh: x.mesh, at }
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
    Pose {
        c: (x, 0.0),
        scale: (1.0, 1.0),
        deg: 0.0,
        smooth: true,
        quad: NO_QUAD,
        mesh_n: 4,
        mesh: [(0.0, 0.0); MESH_LEN],
        liq: 0,
        flip: (false, false),
    }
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

#[test]
fn skew_slides_a_side_along_itself_and_alt_slides_the_other_way() {
    let mut x = xf(100, 50, (200.0, 200.0));
    x.mode = Mode::Skew;
    let top = x.side_middle(0);
    let h = held(&x, Grab::Edge(0), top);
    x.drag(&h, (top.0 + 20.0, top.1 + 9.0), false, false);
    assert_eq!(x.quad, [(20.0, 0.0), (20.0, 0.0), (0.0, 0.0), (0.0, 0.0)]);
    x.drag(&h, (top.0 + 20.0, top.1), true, false);
    assert_eq!(x.quad[2], (-20.0, 0.0));
    let left = x.side_middle(3);
    let h = held(&x, Grab::Edge(3), left);
    x.drag(&h, (left.0 + 7.0, left.1 + 12.0), false, false);
    assert_eq!((x.quad[3].1, x.quad[0].1), (12.0, 12.0));
    assert_eq!(x.quad[3].0, -20.0);
}

#[test]
fn distort_moves_one_corner_freely() {
    let mut x = xf(100, 50, (200.0, 200.0));
    x.mode = Mode::Distort;
    let c = x.corners()[2];
    let h = held(&x, Grab::Corner(2), c);
    x.drag(&h, (c.0 - 10.0, c.1 + 30.0), false, false);
    assert_eq!(x.quad, [(0.0, 0.0), (0.0, 0.0), (-10.0, 30.0), (0.0, 0.0)]);
    assert!(near(x.corners()[2], (240.0, 255.0)));
    assert!(near(x.corners()[0], (150.0, 175.0)));
}

#[test]
fn perspective_moves_the_neighbours_the_other_way() {
    let mut x = xf(100, 50, (200.0, 200.0));
    x.mode = Mode::Perspective;
    let c = x.corners()[0];
    let h = held(&x, Grab::Corner(0), c);
    x.drag(&h, (c.0 + 10.0, c.1 + 4.0), false, false);
    assert_eq!(x.quad, [(10.0, 4.0), (-10.0, 0.0), (0.0, 0.0), (0.0, -4.0)]);
}

#[test]
fn a_turned_box_pulls_along_its_own_axes() {
    let mut x = xf(100, 50, (200.0, 200.0));
    x.deg = 90.0;
    x.mode = Mode::Distort;
    let c = x.corners()[0];
    let h = held(&x, Grab::Corner(0), c);
    x.drag(&h, (c.0, c.1 + 10.0), false, false);
    assert!(near(x.quad[0], (10.0, 0.0)));
}

#[test]
fn a_pulled_box_keeps_its_handles_on_it_and_resets_to_plain() {
    let mut x = xf(100, 50, (200.0, 200.0));
    assert!(x.is_plain());
    x.quad[1] = (0.0, 20.0);
    assert!(!x.is_plain());
    assert!(near(x.handle((1, -1)), x.corners()[1]));
    assert!(near(x.handle((0, 0)), (200.0, 205.0)));
    assert!(near(x.side_middle(0), (200.0, 185.0)));
    assert!(matches!(x.grab_at(x.corners()[1], 1.0), Some(Grab::Scale(1, -1))));
    x.mode = Mode::Distort;
    assert!(matches!(x.grab_at(x.corners()[1], 1.0), Some(Grab::Corner(1))));
    assert!(matches!(x.grab_at((200.0, 200.0), 1.0), Some(Grab::Move)));
}

#[test]
fn the_pose_remembers_the_pull_for_undo() {
    let mut a = pose(0.0);
    let b = Pose { quad: [(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)], ..a };
    assert_ne!(a, b);
    a.quad = b.quad;
    assert_eq!(a, b);
}

#[test]
fn warp_grabs_a_grid_point_and_dragging_it_bends_only_the_mesh() {
    let mut x = xf(300, 300, (500.0, 500.0));
    x.mode = Mode::Warp;
    assert!(!x.has_mesh());
    let (pts, _) = x.mesh_grid(1);
    assert_eq!(pts.len(), 16);
    assert!(near(pts[0], (350.0, 350.0)) && near(pts[15], (650.0, 650.0)));
    let Some(Grab::Mesh(k)) = x.grab_at(pts[5], 1.0) else { panic!("a grid point") };
    assert_eq!(k, 5);
    x.drag(&held(&x, Grab::Mesh(5), pts[5]), (pts[5].0 + 6.0, pts[5].1), false, false);
    assert!(x.has_mesh() && x.is_plain());
    assert!(near(x.mesh_grid(1).0[5], (pts[5].0 + 6.0, pts[5].1)));
    assert!(near(x.mesh_grid(1).0[0], pts[0]), "the other points stay");
}

#[test]
fn a_point_on_the_piece_maps_back_through_box_quad_and_mesh() {
    let mut x = xf(20, 10, (50.0, 40.0));
    let s = x.to_src((50.0, 40.0)).unwrap();
    assert!(near(s, (10.0, 5.0)), "{s:?}");
    x.scale = (2.0, 2.0);
    assert!(near(x.to_src((60.0, 45.0)).unwrap(), (15.0, 7.5)));
    x.mesh[5] = (0.1, 0.0);
    let s = x.to_src((50.0, 40.0)).unwrap();
    assert!((s.0 - 10.0).abs() < 2.0 && (s.1 - 5.0).abs() < 1.0, "{s:?}");
    assert!(x.to_src((500.0, 400.0)).is_none(), "off a warped piece");
}

#[test]
fn a_liquify_stroke_is_one_undo_step_and_undo_brings_the_field_back() {
    let mut x = xf(40, 40, (20.0, 20.0));
    x.mode = Mode::Liquify;
    assert!(matches!(x.grab_at((0.0, 0.0), 1.0), Some(Grab::Liquify)));
    x.hist.settle(x.pose(), false);
    x.liq_dab((15.0, 20.0), (20.0, 20.0), Liq::Push, 20.0, 1.0, false);
    assert!(x.liq.as_ref().is_some_and(|f| (0..(f.w * f.h) as usize).any(|i| f.get(i) != [0.0; 2])) && x.dirty);
    x.liq_end();
    assert_eq!(x.liq_ver, 1);
    x.hist.settle(x.pose(), false);
    let back = x.hist.back(x.pose()).unwrap();
    x.set_pose(back);
    assert!(x.liq.is_none() && x.liq_ver == 0);
    let again = x.hist.forward(x.pose()).unwrap();
    x.set_pose(again);
    assert!(x.liq.as_ref().is_some_and(|f| (0..(f.w * f.h) as usize).any(|i| f.get(i) != [0.0; 2])));
}

#[test]
fn pulling_a_handle_past_the_opposite_side_mirrors_the_piece() {
    // Box 20 wide from x 40 to 60; the right handle pulled to x 30 makes it 10 wide, mirrored, right of it at 40.
    let mut x = xf(20, 10, (50.0, 40.0));
    x.drag(&held(&x, Grab::Scale(1, 0), (60.0, 40.0)), (30.0, 40.0), false, false);
    assert!(near(x.scale, (-0.5, 1.0)), "{:?}", x.scale);
    assert!(near(x.c, (35.0, 40.0)), "{:?}", x.c);
}

#[test]
fn resizing_a_pulled_box_scales_its_corner_pulls_too() {
    let mut x = xf(20, 10, (50.0, 40.0));
    x.quad[1] = (4.0, 2.0);
    x.drag(&held(&x, Grab::Scale(1, 1), (60.0, 45.0)), (80.0, 55.0), false, false);
    assert!(near(x.scale, (2.0, 2.0)), "{:?}", x.scale);
    assert!(near(x.quad[1], (8.0, 4.0)), "{:?}", x.quad[1]);
}

#[test]
fn a_handle_pressed_off_its_middle_does_not_jump() {
    let mut x = xf(20, 10, (50.0, 40.0));
    let h = held(&x, Grab::Scale(1, 1), (63.0, 47.0));
    x.drag(&h, (63.0, 47.0), false, false);
    assert!(near(x.scale, (1.0, 1.0)) && near(x.c, (50.0, 40.0)), "{:?} {:?}", x.scale, x.c);
    x.drag(&h, (73.0, 47.0), false, false);
    assert!(near(x.scale, (1.5, 1.0)), "{:?}", x.scale);
}

#[test]
fn undo_in_the_middle_of_a_drag_takes_only_that_drag_back() {
    let mut x = xf(20, 10, (50.0, 40.0));
    x.hist.settle(x.pose(), false);
    x.deg = 30.0;
    x.hist.settle(x.pose(), false);
    let h = held(&x, Grab::Move, (50.0, 40.0));
    x.drag(&h, (58.0, 33.0), false, false);
    x.held = Some(h);
    assert!(x.step(true));
    assert!(x.held.is_none() && near(x.c, (50.0, 40.0)) && x.deg == 30.0);
    assert!(x.step(false));
    assert!(near(x.c, (58.0, 33.0)), "redo brings the drag back");
}
