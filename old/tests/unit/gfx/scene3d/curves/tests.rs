use super::*;
#[test]
fn a_circle_is_round_and_becomes_a_closed_tube() {
    let mut c = preset("circle");
    c.resolution = 16;
    let s = sample(&c.splines[0], 16);
    assert_eq!(s.len(), 64);
    assert!(s.iter().all(|p| (p.at.length() - 1.0).abs() < 0.002));
    let line = build(&c, None);
    assert!(line.faces.is_empty() && line.wire_edges().count() == 64);
    c.depth = 0.2;
    let tube = build(&c, None);
    assert_eq!(tube.faces.len(), 64 * 8);
    assert!(crate::gfx::scene3d::meshtools::open_edges(&tube).is_empty());
}
#[test]
fn extruding_subdividing_and_deleting_points() {
    let mut c = preset("path");
    let (s, k) = extrude_end(&mut c, 0, 4, Vec3::new(3.0, 1.0, 0.0));
    assert_eq!((s, k, c.splines[0].knots.len()), (0, 5, 6));
    let at = subdivide(&mut c, 0, 0).unwrap();
    assert_eq!(at, 1);
    assert!(v3(c.splines[0].knots[1].co).distance(Vec3::new(-1.5, 0.0, 0.0)) < 1e-4);
    let (s, _) = extrude_end(&mut c, 0, 2, Vec3::Z);
    assert_eq!((s, c.splines.len()), (1, 2));
    delete_knots(&mut c, &[(1, 0), (1, 1)]);
    assert_eq!(c.splines.len(), 1);
    c.depth = 0.1;
    c.end_scale = 0.0;
    let horn = build(&c, None);
    assert!(!horn.faces.is_empty());
}
#[test]
fn handles_follow_their_kind() {
    let mut c = preset("bezier");
    move_part(&mut c, 0, 0, Part::Right, Vec3::new(-1.0, 0.0, -1.0));
    let k = c.splines[0].knots[0];
    assert!((v3(k.left) - Vec3::new(-1.0, 0.0, 0.707)).length() < 0.01, "{:?}", k.left);
    c.splines[0].knots[0].kind = Handle::Vector;
    settle(&mut c);
    assert!(v3(c.splines[0].knots[0].right).distance(Vec3::new(-1.0 / 3.0, 0.0, 0.0)) < 1e-4);
    let wires = build(&preset("path"), None);
    assert_eq!(from_wires(&wires).unwrap().splines[0].knots.len(), 5);
}
