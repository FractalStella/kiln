use super::*;
#[test]
fn translate_axis_drag_follows_ray() {
    let cam = Cam::default();
    let size = Vec2::new(800.0, 600.0);
    let v = GView { cam: &cam, size, origin: Vec3::new(0.0, 1.0, 0.0), basis: [Vec3::X, Vec3::Y, Vec3::Z] };
    let ndc = |p: Vec2| Vec2::new(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0);
    let m0 = v.p(v.origin + Vec3::X * 0.5);
    let ray0 = cam.ray(ndc(m0), size.x / size.y);
    let d = begin(GizmoMode::Translate, Handle::Axis(0), &v, ray0, m0);
    let m1 = v.p(v.origin + Vec3::X * 2.0);
    let ray1 = cam.ray(ndc(m1), size.x / size.y);
    match update(&d, ray1, m1, 0.0) {
        Some(Delta::Translate(t)) => assert!((t.x - 1.5).abs() < 0.05 && t.y.abs() < 1e-4, "{t:?}"),
        o => panic!("{o:?}"),
    }
}
#[test]
fn hits_axis_handle() {
    let cam = Cam::default();
    let size = Vec2::new(800.0, 600.0);
    let v = GView { cam: &cam, size, origin: Vec3::new(0.0, 1.0, 0.0), basis: [Vec3::X, Vec3::Y, Vec3::Z] };
    let m = v.p(v.origin + Vec3::Y * v.len() * 0.7);
    assert_eq!(hit_test(GizmoMode::Translate, &v, m), Some(Handle::Axis(1)));
}
