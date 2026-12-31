use super::*;

const MIDDLE: Vec2 = Vec2::splat(0.5);

#[test]
fn the_mouse_moves_turns_and_scales() {
    let mut slip = Slip::new(GizmoMode::Translate, MIDDLE, Vec2::new(0.6, 0.5));
    slip.mouse_to(Vec2::new(0.7, 0.6), false);
    assert!(slip.shift(None).by.abs_diff_eq(Vec2::splat(0.1), 1e-6));
    slip.press(Key::Y);
    assert!(slip.shift(None).by.abs_diff_eq(Vec2::new(0.0, 0.1), 1e-6));
    let mut slip = Slip::new(GizmoMode::Rotate, MIDDLE, Vec2::new(0.6, 0.5));
    slip.mouse_to(Vec2::new(0.5, 0.7), false);
    assert!((slip.shift(None).turn - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    slip.press(Key::S);
    slip.mouse_to(Vec2::new(0.5, 0.9), false);
    assert!(slip.shift(None).scale.abs_diff_eq(Vec2::splat(2.0), 1e-5));
}
#[test]
fn a_typed_number_wins_and_shift_slows_the_mouse() {
    let mut slip = Slip::new(GizmoMode::Translate, MIDDLE, MIDDLE);
    slip.mouse_to(Vec2::new(1.5, 0.5), true);
    assert!(slip.shift(None).by.abs_diff_eq(Vec2::new(0.1, 0.0), 1e-6));
    [Key::Num2, Key::Num5].into_iter().for_each(|k| slip.press(k));
    assert_eq!(slip.shift(None).by, Vec2::new(0.25, 0.0));
    assert_eq!(slip.words(&slip.shift(None)), "Move 25 %");
}
#[test]
fn it_snaps_to_steps() {
    let mut slip = Slip::new(GizmoMode::Translate, MIDDLE, MIDDLE);
    slip.mouse_to(Vec2::new(0.74, 0.5), false);
    let steps = Steps { place: 0.25, turn: 0.1, size: 0.1 };
    assert_eq!(slip.shift(Some(steps)).by, Vec2::new(0.25, 0.0));
}
