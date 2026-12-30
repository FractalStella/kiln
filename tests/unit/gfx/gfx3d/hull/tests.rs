use super::*;

fn volume(sides: &[[Vec3; 3]]) -> f32 {
    sides.iter().map(|[a, b, c]| a.dot(b.cross(*c))).sum::<f32>() / 6.0
}
fn cube() -> Vec<Vec3> {
    (0..8).map(|k| Vec3::select(glam::BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), Vec3::ONE, Vec3::ZERO)).collect()
}

#[test]
fn what_lies_inside_or_on_a_side_changes_nothing() {
    let mut points = cube();
    points.extend([Vec3::splat(0.5), Vec3::new(0.5, 0.5, 1.0), Vec3::new(0.0, 0.0, 0.5)]);
    let sides = hull(&points);
    assert!((volume(&sides) - 1.0).abs() < 1e-5, "all sides look out");
    assert_eq!((sides.len(), hull_edges(&sides).len()), (12, 12));
}
#[test]
fn a_dense_ball_gets_few_sides() {
    let points: Vec<Vec3> = (0..20_000)
        .map(|i| {
            let (y, a) = (1.0 - i as f32 / 10_000.0, i as f32 * 2.4);
            Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt()) + Vec3::splat(50.0)
        })
        .collect();
    let sides = hull(&points);
    let own: Vec<[Vec3; 3]> = sides.iter().map(|s| s.map(|p| p - Vec3::splat(50.0))).collect();
    assert!(sides.len() <= 2 * DIRECTIONS as usize && (3.8..4.2).contains(&volume(&own)), "{} {}", sides.len(), volume(&own));
}
#[test]
fn a_flat_thing_has_no_hull() {
    let flat: Vec<Vec3> = cube().into_iter().map(|p| p.with_y(0.0)).collect();
    assert!(hull(&flat).is_empty() && hull(&[]).is_empty() && hull(&[Vec3::ONE; 5]).is_empty());
}
