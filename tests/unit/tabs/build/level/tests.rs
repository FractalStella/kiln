use super::*;
#[test]
fn corridor_wall_stairs_pieces() {
    let pts = [Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 8.0)];
    let mut p = PathTool::default();
    assert_eq!(path_pieces(&p, &pts).len(), 8);
    p.ceiling = false;
    assert_eq!(path_pieces(&p, &pts).len(), 6);
    p.kind = PathKind::Wall;
    assert_eq!(path_pieces(&p, &pts).len(), 2);
    p.kind = PathKind::Stairs;
    p.rise = 3.0;
    p.step = 0.2;
    let s = path_pieces(&p, &pts[..2]);
    assert_eq!(s.len(), 15);
    let top = s.last().unwrap().transform_point3(Vec3::new(0.0, 0.5, 0.0)).y;
    assert!((top - 3.0).abs() < 1e-4);
    p.kind = PathKind::Corridor;
    p.ceiling = true;
    let w = path_pieces(&p, &pts[..2]);
    let z: Vec<f32> = w[..2].iter().map(|m| m.w_axis.z).collect();
    assert!(z.iter().all(|z| z.abs() > p.w * 0.5));
}
