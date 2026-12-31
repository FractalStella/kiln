use super::*;
fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}
fn sym(kind: Kind) -> Sym {
    Sym { kind, x: false, y: false, n: 4, angle: 0.0, c: (16.0, 16.0) }
}
#[test]
fn mirror_defaults_match_the_old_flips() {
    let mut s = sym(Kind::Mirror);
    assert!(!s.active());
    assert_eq!(s.count(), 1);
    s.x = true;
    s.y = true;
    assert_eq!(s.count(), 4);
    assert!(close(s.nth(1).apply((2.0, 3.0)), (30.0, 3.0)));
    assert!(close(s.nth(2).apply((2.0, 3.0)), (2.0, 29.0)));
    assert!(close(s.nth(3).apply((2.0, 3.0)), (30.0, 29.0)));
    assert_eq!(s.nth(1).pixel(2, 3), (29, 3));
}
#[test]
fn mirror_y_alone_is_the_second_copy() {
    let mut s = sym(Kind::Mirror);
    s.y = true;
    assert_eq!(s.count(), 2);
    assert!(close(s.nth(1).apply((2.0, 3.0)), (2.0, 29.0)));
}
#[test]
fn a_moved_centre_moves_the_axis() {
    let mut s = sym(Kind::Mirror);
    s.x = true;
    s.c = (10.0, 0.0);
    assert!(close(s.nth(1).apply((4.0, 5.0)), (16.0, 5.0)));
}
#[test]
fn a_turned_axis_reflects_across_the_turned_line() {
    let mut s = sym(Kind::Mirror);
    s.x = true;
    s.angle = FRAC_PI_2;
    assert!(close(s.nth(1).apply((16.0, 4.0)), (16.0, 28.0)));
    assert!(close(s.nth(1).apply((4.0, 16.0)), (4.0, 16.0)));
}
#[test]
fn radial_turns_about_the_centre() {
    let s = sym(Kind::Radial);
    assert_eq!(s.count(), 4);
    assert!(close(s.nth(0).apply((20.0, 16.0)), (20.0, 16.0)));
    assert!(close(s.nth(1).apply((20.0, 16.0)), (16.0, 20.0)));
    assert!(close(s.nth(2).apply((20.0, 16.0)), (12.0, 16.0)));
    assert!(close(s.nth(3).apply((20.0, 16.0)), (16.0, 12.0)));
}
#[test]
fn kaleidoscope_turns_and_mirrors() {
    let s = sym(Kind::Kaleido);
    assert_eq!(s.count(), 8);
    assert!(close(s.nth(1).apply((20.0, 18.0)), (12.0, 18.0)));
    assert!(close(s.nth(3).apply((20.0, 18.0)), (14.0, 12.0)));
    let all: Vec<(i32, i32)> = s.copies().map(|a| a.pixel(20, 18)).collect();
    assert_eq!(all.len(), 8);
}
#[test]
fn directions_follow_the_copy() {
    let flip = Aff { m: [-1.0, 0.0, 0.0, 1.0], c: (0.0, 0.0) };
    assert!((flip.dir(0.0).abs() - PI).abs() < 1e-4);
    let quarter = sym(Kind::Radial).nth(1);
    assert!((quarter.dir(0.0) - FRAC_PI_2).abs() < 1e-4);
    assert_eq!(Aff { m: [1.0, 0.0, 0.0, 1.0], c: (0.0, 0.0) }.dir(0.7), 0.7);
}
#[test]
fn the_turn_handle_gives_the_angle_back() {
    let mut s = sym(Kind::Mirror);
    s.x = true;
    s.angle = 30f32.to_radians();
    let d = s.handle_dir();
    let p = (s.c.0 + d.cos() * 20.0, s.c.1 + d.sin() * 20.0);
    assert!((s.angle_toward(p) - 30.0).abs() < 1e-2);
}
#[test]
fn a_setup_makes_the_symmetry() {
    let mut o = Symmetry::default();
    assert!(!Sym::of(&o, 64.0, 32.0).active() && !o.active());
    o.kind = Kind::Radial;
    o.n = 99;
    o.at = (0.25, 0.5);
    let s = Sym::of(&o, 64.0, 32.0);
    assert_eq!(s.n, MAX_N);
    assert_eq!(s.c, (16.0, 16.0));
    assert!(s.active() && o.active());
    o.off();
    assert!(!o.active());
    assert_eq!(o.at, (0.25, 0.5), "turning it off keeps the axis");
}
