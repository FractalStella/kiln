use super::*;
#[test]
fn gizmo_maths_snaps_hits_and_scales() {
    assert_eq!(snap(0.26, 0.1), 0.3);
    assert!(plane_hit(Vec3::new(0.0, 2.0, 0.0), Vec3::NEG_Y, Vec3::ZERO, Vec3::Y).is_some_and(|p| p.length() < 1e-4));
    assert!(plane_hit(Vec3::Y, Vec3::X, Vec3::ZERO, Vec3::Y).is_none(), "edge-on planes are ignored");
    let c = pos2(0.0, 0.0);
    assert!(scale_by(c, pos2(10.0, 0.0), pos2(100.0, 0.0)) > 1.9);
    assert_eq!(scale_by(c, pos2(500.0, 0.0), c), 0.05);
    let quad = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
    assert!(inside_quad(pos2(5.0, 5.0), &quad) && !inside_quad(pos2(15.0, 5.0), &quad));
}
#[test]
#[ignore = "dev tool: prints timings"]
fn how_long_a_view_takes() {
    let sc = Scene::new(0);
    let t = std::time::Instant::now();
    for _ in 0..20 {
        let _ = render(&sc, &[], 1200, 900, Some(0), 0);
    }
    println!("pose view: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / 20.0);
}
