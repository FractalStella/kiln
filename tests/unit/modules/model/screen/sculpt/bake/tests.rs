use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

#[test]
fn a_bump_on_a_finer_level_shows_on_the_sheet_and_nowhere_else() {
    let mut mesh = Shape::Plane { size: 2.0 }.mesh();
    let places: Vec<Vec2> =
        (0..mesh.corner_count() as u32).map(|c| mesh.point(mesh.corner_point(c))).map(|p| Vec2::new(p.x, -p.z) * 0.5 + 0.5).collect();
    mesh.set_uv_places("UVMap", &places);
    let mut body = Body::new(mesh, vec![7]);
    for _ in 0..3 {
        body.change_levels(|levels, mesh| levels.add_level(mesh)).unwrap();
    }
    let mut fine = body.sculpted();
    let middle = (0..fine.points().len()).min_by(|a, b| fine.points()[*a].length().total_cmp(&fine.points()[*b].length())).unwrap();
    fine.points_mut()[middle].y += 0.2;
    body.set_sculpted(fine);
    let (share, stop) = (AtomicU32::new(0), AtomicBool::new(false));
    let own = OnSheets { body, sheets: vec![Some(3)] };
    let made = bake(&own, &[], vec![(3, [64, 64])], &share, &stop).unwrap();
    assert_eq!((made.len(), made[0].0, share.load(Ordering::Relaxed)), (1, 3, 1000));
    let px = made[0].2.onto(None);
    let lean = |x: usize, y: usize| (i32::from(px[(y * 64 + x) * 4]) - 128).abs();
    assert!(lean(29, 32) > 20 && lean(8, 32) < 4, "{} {}", lean(29, 32), lean(8, 32));
    stop.store(true, Ordering::Relaxed);
    assert!(own.on(4).is_empty() && own.on(3).len() == 2);
    assert!(bake(&own, &[], vec![(3, [64, 64])], &share, &stop).is_none());
}
