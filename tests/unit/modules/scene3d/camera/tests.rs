use super::*;
#[test]
fn project_ray_roundtrip() {
    let c = Cam::default();
    let size = Vec2::new(800.0, 600.0);
    let p = Vec3::new(1.0, 2.0, -1.0);
    let (s, _, ok) = c.project(p, size);
    assert!(ok);
    let ndc = Vec2::new(s.x / size.x * 2.0 - 1.0, 1.0 - s.y / size.y * 2.0);
    let (o, d) = c.ray(ndc, size.x / size.y);
    let t = (p - o).dot(d);
    assert!((o + d * t - p).length() < 1e-3);
}
#[test]
fn ortho_ray_is_axis_aligned() {
    let mut c = Cam::default();
    c.set_view(ViewName::Top);
    let (_, d) = c.ray(Vec2::new(0.3, -0.2), 1.5);
    assert!((d - Vec3::NEG_Y).length() < 1e-4);
}
