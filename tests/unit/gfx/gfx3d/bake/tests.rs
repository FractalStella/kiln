use super::*;

const SIZE: (i32, i32) = (32, 32);
const NEAR: Reach = Reach { out: 0.5, within: 0.5 };

fn face(at: [Vec3; 3]) -> Face {
    Face { at, normal: [(at[1] - at[0]).cross(at[2] - at[0]).normalize(); 3] }
}
/// A square of one metre that faces +Z and fills the picture; `mirrored` has the picture the other way round.
fn square(mirrored: bool) -> Vec<(Face, [Vec2; 3])> {
    let tri = |c: [(f32, f32); 3]| {
        let u = |x: f32| if mirrored { 1.0 - x } else { x };
        (face(c.map(|(x, y)| Vec3::new(x, y, 0.0))), c.map(|(x, y)| Vec2::new(u(x), 1.0 - y)))
    };
    vec![tri([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), tri([(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])]
}
/// A large slope before it that leans by these.
fn slope(x: f32, y: f32) -> Vec<Face> {
    let at = |px: f32, py: f32| Vec3::new(px, py, 0.1 - (px - 0.5) * x - (py - 0.5) * y);
    let c = [at(-1.0, -1.0), at(2.0, -1.0), at(2.0, 2.0), at(-1.0, 2.0)];
    vec![face([c[0], c[1], c[2]]), face([c[0], c[2], c[3]])]
}
fn only(low: &[(Face, [Vec2; 3])]) -> Picture<'_> {
    Picture { size: SIZE, low, others: &[] }
}
fn bake(low: &[(Face, [Vec2; 3])], high: &[Face], reach: Reach) -> Vec<u8> {
    normals(only(low), high, reach, &AtomicU32::new(0), &AtomicBool::new(false)).unwrap().onto(None)
}
fn middle(px: &[u8]) -> [f32; 3] {
    let i = (16 * 32 + 16) * 4;
    [0, 1, 2].map(|k| f32::from(px[i + k]) / 255.0 * 2.0 - 1.0)
}

#[test]
fn a_flat_surface_gives_a_flat_map() {
    let px = bake(&square(false), &slope(0.0, 0.0), NEAR);
    assert!(px.chunks(4).all(|c| c == FLAT));
}
#[test]
fn a_slope_leans_to_the_right_and_up_of_the_picture() {
    let is = middle(&bake(&square(false), &slope(0.3, 0.0), NEAR));
    assert!(is[0] > 0.2 && is[1].abs() < 0.02 && is[2] > 0.9, "{is:?}");
    let is = middle(&bake(&square(false), &slope(0.0, 0.3), NEAR));
    assert!(is[1] > 0.2 && is[0].abs() < 0.02, "{is:?}");
    // On a mirrored picture right is left, and up stays up.
    let is = middle(&bake(&square(true), &slope(0.3, 0.3), NEAR));
    assert!(is[0] < -0.2 && is[1] > 0.2, "{is:?}");
}
#[test]
fn what_is_too_far_or_looks_away_is_not_seen() {
    let far: Vec<Face> = slope(0.3, 0.0).into_iter().map(|f| Face { at: f.at.map(|p| p + Vec3::Z * 3.0), ..f }).collect();
    let back: Vec<Face> = slope(0.3, 0.0).into_iter().map(|f| face([f.at[0], f.at[2], f.at[1]])).collect();
    for high in [far, back, vec![]] {
        assert_eq!(bake(&square(false), &high, NEAR)[..4], FLAT);
    }
}
#[test]
fn the_edge_of_a_part_goes_on_and_a_stop_gives_nothing() {
    let small: Vec<(Face, [Vec2; 3])> = square(false).into_iter().map(|(f, uv)| (f, uv.map(|p| p * 0.5))).collect();
    let px = bake(&small, &slope(0.3, 0.0), NEAR);
    let at = |x: usize| &px[(4 * 32 + x) * 4..][..4];
    assert!(at(15) != FLAT && at(17) == at(15) && at(20) == FLAT);
    assert!(normals(only(&small), &slope(0.3, 0.0), NEAR, &AtomicU32::new(0), &AtomicBool::new(true)).is_none());
}
#[test]
fn another_model_on_the_picture_keeps_its_part_and_an_older_margin_goes() {
    let moved = |by: Vec2| square(false).into_iter().map(move |(f, uv)| (f, uv.map(|p| p * 0.5 + by)));
    let small: Vec<(Face, [Vec2; 3])> = moved(Vec2::ZERO).collect();
    let beside: Vec<[Vec2; 3]> = moved(Vec2::X * 0.5).map(|(_, uv)| uv).collect();
    let was = [200, 128, 200, 255].repeat(32 * 32);
    let baked = |others: &[[Vec2; 3]]| {
        let picture = Picture { others, ..only(&small) };
        normals(picture, &slope(0.3, 0.0), NEAR, &AtomicU32::new(0), &AtomicBool::new(false)).unwrap().onto(Some(&was))
    };
    let at = |px: &[u8], x: usize| px[(4 * 32 + x) * 4..][..4].to_vec();
    let px = baked(&beside);
    assert!(at(&px, 15) != was[..4] && at(&px, 16) == was[..4] && at(&px, 30) == was[..4]);
    // Between two each margin has the half that is nearer.
    let apart: Vec<[Vec2; 3]> = moved(Vec2::X * 0.5625).map(|(_, uv)| uv).collect();
    let px = baked(&apart);
    assert!(at(&px, 16) == at(&px, 15) && at(&px, 17) == was[..4]);
    // Alone, its margin covers what an earlier baking left past its edge.
    let px = baked(&[]);
    assert!(at(&px, 16) == at(&px, 15) && at(&px, 30) == was[..4]);
}
#[test]
fn a_picture_that_repeats_is_baked_where_it_begins_again() {
    let aside: Vec<(Face, [Vec2; 3])> = square(false).into_iter().map(|(f, uv)| (f, uv.map(|p| p + Vec2::new(-3.0, 2.0)))).collect();
    assert_eq!(bake(&aside, &slope(0.3, 0.1), NEAR), bake(&square(false), &slope(0.3, 0.1), NEAR));
    let many: Vec<(Face, [Vec2; 3])> = square(false).into_iter().map(|(f, uv)| (f, uv.map(|p| p * 100.0))).collect();
    assert!(bake(&many, &slope(0.3, 0.1), NEAR).chunks(4).all(|c| c == FLAT), "too often");
}
