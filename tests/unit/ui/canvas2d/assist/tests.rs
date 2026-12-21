use super::*;

fn close(a: P, b: P) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

#[test]
fn a_stroke_near_a_line_ruler_runs_on_the_line_past_its_ends() {
    let r = vec![Ruler { kind: Kind::Line, pts: vec![(0.0, 10.0), (10.0, 10.0)] }];
    let (mut t, start) = Track::begin(&r, (5.0, 13.0), 5.0).unwrap();
    assert!(close(start, (5.0, 10.0)));
    assert!(close(t.follow((40.0, 2.0), 1.0), (40.0, 10.0)));
}

#[test]
fn a_stroke_far_from_every_ruler_is_free() {
    let r = vec![Ruler { kind: Kind::Line, pts: vec![(0.0, 10.0), (10.0, 10.0)] }];
    assert!(Track::begin(&r, (5.0, 40.0), 5.0).is_none());
    assert!(Track::begin(&[], (5.0, 40.0), 5.0).is_none());
}

#[test]
fn the_curve_passes_through_its_three_handles() {
    let r = Ruler { kind: Kind::Curve, pts: vec![(0.0, 0.0), (50.0, -20.0), (100.0, 0.0)] };
    let o = r.outline();
    assert!(close(o[0], (0.0, 0.0)));
    assert!(close(*o.last().unwrap(), (100.0, 0.0)));
    assert!(close(o[o.len() / 2], (50.0, -20.0)));
}

#[test]
fn the_ellipse_takes_its_axes_from_the_handles() {
    let r = Ruler { kind: Kind::Ellipse, pts: vec![(50.0, 50.0), (80.0, 50.0), (60.0, 40.0)] };
    let e = r.ellipse();
    assert!((e.a - 30.0).abs() < 0.01 && (e.b - 10.0).abs() < 0.01);
    assert!(close(e.nearest((100.0, 50.0)), (80.0, 50.0)));
    assert!(close(e.nearest((50.0, 0.0)), (50.0, 40.0)));
}

#[test]
fn a_perspective_stroke_waits_then_heads_for_the_nearest_vanishing_point() {
    let r = vec![Ruler { kind: Kind::Perspective, pts: vec![(0.0, 0.0), (100.0, 0.0)] }];
    let (mut t, start) = Track::begin(&r, (50.0, 50.0), 5.0).unwrap();
    assert!(close(start, (50.0, 50.0)));
    assert!(close(t.follow((51.0, 50.0), 4.0), (50.0, 50.0)));
    let p = t.follow((60.0, 41.0), 4.0);
    assert!(matches!(t, Track::Line { .. }));
    assert!((p.0 - (100.0 - p.1)).abs() < 0.01, "on the line toward (100, 0): {p:?}");
}

#[test]
fn two_point_perspective_keeps_upright_strokes_upright() {
    let r = vec![Ruler::preset(Kind::Perspective, 100.0, 100.0, 2)];
    let (mut t, _) = Track::begin(&r, (50.0, 50.0), 5.0).unwrap();
    assert!(close(t.follow((52.0, 90.0), 4.0), (50.0, 90.0)));
}

#[test]
fn handle_at_finds_the_nearest_handle_within_reach() {
    let r = vec![Ruler::preset(Kind::Line, 100.0, 100.0, 1), Ruler::preset(Kind::Ellipse, 100.0, 100.0, 1)];
    assert_eq!(handle_at(&r, (26.0, 50.0), 3.0), Some((0, 0)));
    assert_eq!(handle_at(&r, (50.0, 36.0), 3.0), Some((1, 2)));
    assert_eq!(handle_at(&r, (5.0, 5.0), 3.0), None);
}
