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
#[test]
fn orbit_about_eye_matches_spherical_formula() {
    let (yaw, pitch, dist) = (0.7f32, 0.3f32, 4.0f32);
    let c = Cam::orbit_about(Vec3::ZERO, yaw, pitch, dist, 0.8, 0.1, 50.0);
    let want = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()) * dist;
    assert!((c.eye() - want).length() < 1e-4);
    let (s, depth, ok) = c.project(Vec3::ZERO, Vec2::new(100.0, 100.0));
    assert!(ok && depth > 0.0 && (s - Vec2::new(50.0, 50.0)).length() < 1e-3);
}
#[test]
fn pinhole_mirror_matches_legacy_basis() {
    let (eye, at) = (Vec3::new(1.0, 1.5, -2.0), Vec3::new(3.0, 1.0, 4.0));
    let p = Pinhole::look(eye, at, 1.7, true);
    let fwd = (at - eye).normalize();
    let right = Vec3::Y.cross(fwd).normalize();
    assert!((p.fwd - fwd).length() < 1e-4 && (p.right - right).length() < 1e-4 && (p.up - fwd.cross(right)).length() < 1e-4);
    let q = Pinhole::look(eye, at, 1.7, false);
    assert!((q.right + right).length() < 1e-4 && (q.up - p.up).length() < 1e-4);
}
#[test]
fn pinhole_orbit_eye_and_view() {
    let (t, yaw, pitch, d) = (Vec3::new(1.0, 1.0, 1.0), 30f32.to_radians(), 20f32.to_radians(), 5.0);
    let p = Pinhole::orbit(t, 30.0, 20.0, d, 60.0, true);
    let want = t + Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * d;
    assert!((p.eye - want).length() < 1e-4);
    let v = p.view(t);
    assert!(v.x.abs() < 1e-3 && v.y.abs() < 1e-3 && (v.z - d).abs() < 1e-3);
    assert!((p.ray(0.5, 0.5, 1.0) - p.fwd).length() < 1e-4);
}
#[test]
fn only_the_flat_named_views_are_axis_views() {
    let mut c = Cam::default();
    assert!(!c.is_axis_view());
    for v in [ViewName::Top, ViewName::Front, ViewName::Right] {
        c.view = v;
        assert!(c.is_axis_view());
    }
}
