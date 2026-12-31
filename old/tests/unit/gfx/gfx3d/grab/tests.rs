use super::*;
use std::f32::consts::FRAC_PI_2;

const SIZE: Vec2 = Vec2::new(800.0, 600.0);
const OTHER: Axes = [Vec3::Z, Vec3::Y, Vec3::NEG_X];

/// Looks along -Z at the origin, 10 metres away.
fn cam() -> Cam {
    Cam::orbit_about(Vec3::ZERO, 0.0, 0.0, 10.0, 1.0, 0.05, 1000.0)
}
fn grab(mode: GizmoMode, mouse: Vec2) -> Grab {
    Grab::new(mode, Vec3::ZERO, [WORLD, OTHER], mouse)
}
fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-3
}
fn moved(g: &Grab, catch: Catch) -> Vec3 {
    let cam = cam();
    match g.change(Eye { cam: &cam, size: SIZE }, catch) {
        Change::Move(by) => by,
        other => panic!("{other:?}"),
    }
}
fn type_in(g: &mut Grab, keys: &[Key]) {
    keys.iter().for_each(|k| assert!(g.press(*k), "{k:?} is part of a number"));
}

#[test]
fn what_is_moved_stays_under_the_mouse() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    let to = Vec2::new(600.0, 200.0);
    g.mouse_to(to, eye, false);
    assert!(eye.place_of(moved(&g, Catch::Nothing)).unwrap().distance(to) < 0.1);
    g.press_axis(Lock::Along(0));
    let along = moved(&g, Catch::Nothing);
    assert!(along.x > 0.5 && along.y == 0.0 && along.z == 0.0, "{along}");
    g.press_axis(Lock::Across(0));
    assert!(moved(&g, Catch::Nothing).x.abs() < 1e-3);
}
#[test]
fn a_second_press_takes_the_other_axes_and_a_third_lets_go() {
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    g.press_axis(Lock::Along(0));
    assert_eq!((g.lock(), g.axes()), (Lock::Along(0), WORLD));
    g.press_axis(Lock::Along(0));
    assert_eq!((g.lock(), g.axes()), (Lock::Along(0), OTHER));
    g.press_axis(Lock::Along(0));
    assert_eq!((g.lock(), g.axes()), (Lock::Free, WORLD));
    // Without other axes the second press lets go.
    let mut g = Grab::new(GizmoMode::Translate, Vec3::ZERO, [WORLD, WORLD], Vec2::ZERO);
    g.press_axis(Lock::Along(1));
    g.press_axis(Lock::Along(1));
    assert_eq!(g.lock(), Lock::Free);
}
#[test]
fn numbers_go_along_the_axes_it_keeps_to() {
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    type_in(&mut g, &[Key::Num1, Key::Period, Key::Num5]);
    assert!(near(moved(&g, Catch::Nothing), Vec3::X * 1.5));
    type_in(&mut g, &[Key::Tab, Key::Num2, Key::Minus]);
    assert!(near(moved(&g, Catch::Nothing), Vec3::new(1.5, -2.0, 0.0)));
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    g.press_axis(Lock::Along(2));
    type_in(&mut g, &[Key::Num3]);
    assert!(near(moved(&g, Catch::Nothing), Vec3::Z * 3.0));
    assert_eq!(g.words(&Change::Move(Vec3::Z * 3.0)), "Move along Z 3 m");
    // Taken back, the mouse counts again.
    type_in(&mut g, &[Key::Backspace]);
    assert!(near(moved(&g, Catch::Nothing), Vec3::ZERO));
    assert!(!g.press(Key::Backspace) && !g.press(Key::Tab), "with nothing typed these keys are free");
}
#[test]
fn it_catches_on_steps_and_places() {
    let cam = cam();
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    g.mouse_to(Vec2::new(531.0, 300.0), Eye { cam: &cam, size: SIZE }, false);
    let by = moved(&g, Catch::Steps(0.5));
    assert!(by.x > 0.4 && (by.x * 2.0).fract().abs() < 1e-3, "{by}");
    assert!(near(moved(&g, Catch::Place(Vec3::new(1.0, 2.0, 3.0))), Vec3::new(1.0, 2.0, 3.0)));
    g.press_axis(Lock::Across(1));
    assert!(near(moved(&g, Catch::Place(Vec3::new(1.0, 2.0, 3.0))), Vec3::new(1.0, 0.0, 3.0)));
}
#[test]
fn turning_follows_the_mouse_round_more_than_once() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Rotate, SIZE / 2.0 + Vec2::X * 100.0);
    // Five quarters of a circle, against the clock as seen.
    for step in 1..=50 {
        let angle = step as f32 / 50.0 * 5.0 * FRAC_PI_2;
        g.mouse_to(SIZE / 2.0 + Vec2::new(angle.cos(), -angle.sin()) * 100.0, eye, false);
    }
    let Change::Turn { axis, angle } = g.change(eye, Catch::Nothing) else { panic!() };
    assert!(near(axis, Vec3::Z) && (angle - 5.0 * FRAC_PI_2).abs() < 1e-3, "{axis} {angle}");
    // A quarter turn against the clock takes X to Y.
    assert!(near(Change::Turn { axis, angle: FRAC_PI_2 }.matrix(Vec3::ZERO).transform_point3(Vec3::X), Vec3::Y));
    let Change::Turn { angle, .. } = g.change(eye, Catch::Steps(1.0)) else { panic!() };
    assert_eq!(angle, 8.0);
}
#[test]
fn an_axis_seen_from_behind_still_turns_with_the_mouse() {
    let mut cam = cam();
    cam.orbit(0.0, 0.0);
    cam.yaw = std::f32::consts::PI;
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Rotate, SIZE / 2.0 + Vec2::X * 100.0);
    g.press_axis(Lock::Along(2));
    g.mouse_to(SIZE / 2.0 - Vec2::Y * 100.0, eye, false);
    let before = eye.place_of(Vec3::NEG_X).unwrap();
    let after = eye.place_of(g.change(eye, Catch::Nothing).matrix(Vec3::ZERO).transform_point3(Vec3::NEG_X)).unwrap();
    assert!(before.x > 401.0 && after.y < 299.0, "from the right to the top: {before} {after}");
}
#[test]
fn scaling_goes_by_the_distance_to_the_middle() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Scale, SIZE / 2.0 + Vec2::X * 100.0);
    g.mouse_to(SIZE / 2.0 + Vec2::X * 250.0, eye, false);
    let by = |g: &Grab, catch| match g.change(eye, catch) {
        Change::Scale { by, .. } => by,
        other => panic!("{other:?}"),
    };
    assert!(near(by(&g, Catch::Nothing), Vec3::splat(2.5)));
    g.press_axis(Lock::Across(1));
    assert!(near(by(&g, Catch::Steps(1.0)), Vec3::new(3.0, 1.0, 3.0)));
    g.mouse_to(SIZE / 2.0 - Vec2::X * 100.0, eye, false);
    assert!(near(by(&g, Catch::Nothing), Vec3::new(-1.0, 1.0, -1.0)));
    type_in(&mut g, &[Key::Num2]);
    assert!(near(by(&g, Catch::Nothing), Vec3::new(2.0, 1.0, 1.0)), "the first of the two ways");
    let mut g = grab(GizmoMode::Scale, SIZE / 2.0);
    type_in(&mut g, &[Key::Num2]);
    assert!(near(by(&g, Catch::Nothing), Vec3::splat(2.0)));
}
#[test]
fn shift_slows_it_down_without_a_jump() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    g.mouse_to(SIZE / 2.0 + Vec2::X * 100.0, eye, false);
    let quick = moved(&g, Catch::Nothing).x;
    g.mouse_to(SIZE / 2.0 + Vec2::X * 200.0, eye, true);
    assert!((moved(&g, Catch::Nothing).x - quick * 1.1).abs() < 1e-3);
    g.mouse_to(SIZE / 2.0 + Vec2::X * 200.0, eye, false);
    assert!((moved(&g, Catch::Nothing).x - quick * 1.1).abs() < 1e-3);
}
#[test]
fn a_change_goes_about_its_middle_and_in_its_own_axes() {
    let turned = Quat::from_rotation_y(0.6);
    let axes = WORLD.map(|a| turned * a);
    let scale = Change::Scale { by: Vec3::new(2.0, 1.0, 1.0), axes };
    let about = Vec3::new(1.0, 2.0, 3.0);
    assert!(near(scale.matrix(about).transform_point3(about), about));
    assert!(near(scale.matrix(about).transform_point3(about + axes[0]), about + axes[0] * 2.0));
    assert!(near(scale.matrix(about).transform_point3(about + axes[2]), about + axes[2]));
    assert!(near(scale.part(0.5).matrix(about).transform_point3(about + axes[0]), about + axes[0] * 1.5));
    assert!(Change::Move(Vec3::X).part(0.0).is_nothing());
}
#[test]
fn an_axis_that_a_tool_chose_gives_way_to_the_first_key() {
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0).start_along(1);
    assert_eq!((g.lock(), g.axes()), (Lock::Along(1), OTHER));
    g.press_axis(Lock::Along(1));
    assert_eq!((g.lock(), g.axes()), (Lock::Along(1), WORLD));
}
#[test]
fn an_axis_key_after_tab_starts_at_its_only_number() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let mut g = grab(GizmoMode::Translate, SIZE / 2.0);
    type_in(&mut g, &[Key::Num1, Key::Tab]);
    g.press_axis(Lock::Along(1));
    type_in(&mut g, &[Key::Num2]);
    let Change::Move(by) = g.change(eye, Catch::Nothing) else { panic!() };
    assert!(near(by, Vec3::Y * 12.0), "{by}");
}
