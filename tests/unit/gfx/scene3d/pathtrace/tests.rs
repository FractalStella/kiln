use super::*;
fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3, surface: u32) -> [Triangle; 2] {
    let n = (b - a).cross(c - a).normalize();
    let make = |p: [Vec3; 3]| Triangle { p, later: p, n: [n; 3], uv: [Vec2::ZERO; 3], tint: Vec3::ONE, surface };
    [make([a, b, c]), make([a, c, d])]
}
fn floor_and_roof() -> World {
    let mut t =
        quad(Vec3::new(-5.0, 0.0, 5.0), Vec3::new(5.0, 0.0, 5.0), Vec3::new(5.0, 0.0, -5.0), Vec3::new(-5.0, 0.0, -5.0), 0).to_vec();
    t.extend(quad(Vec3::new(-1.0, 2.0, 1.0), Vec3::new(1.0, 2.0, 1.0), Vec3::new(1.0, 2.0, -1.0), Vec3::new(-1.0, 2.0, -1.0), 0));
    World::new(
        t,
        vec![Surface::default()],
        vec![Lamp { shape: LightShape::Sun { angle: 0.5 }, at: Vec3::ZERO, toward: Vec3::Y, colour: Vec3::splat(2.0), range: 0.0 }],
        Sky::Plain(Vec3::ZERO),
        Vec3::ZERO,
    )
}
fn brightness(world: &World, from: Vec3, to: Vec3) -> f32 {
    let mut dice = Dice::new(7);
    let q = Quality { bounces: 2, clamp: 20.0 };
    (0..200).map(|_| trace(world, from, (to - from).normalize(), 0.0, q, false, &mut dice).colour.x).sum::<f32>() / 200.0
}
#[test]
fn the_roof_casts_a_shadow_and_the_open_floor_is_lit() {
    let w = floor_and_roof();
    let under = brightness(&w, Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.0, 0.0));
    let open = brightness(&w, Vec3::new(3.0, 1.0, 4.0), Vec3::new(3.0, 0.0, 0.0));
    assert!(open > 1.2 && under < open * 0.2, "open {open} under {under}");
}
#[test]
fn the_tree_finds_the_same_hit_as_checking_everything() {
    let mut t = vec![];
    let mut dice = Dice::new(3);
    for _ in 0..500 {
        let c = dice.ball() * 5.0;
        let a = c + dice.ball() * 0.4;
        let b = c + dice.ball() * 0.4;
        let p = [a, b, c];
        t.push(Triangle { p, later: p, n: [Vec3::Y; 3], uv: [Vec2::ZERO; 3], tint: Vec3::ONE, surface: 0 });
    }
    let w = World::new(t, vec![Surface::default()], vec![], Sky::Plain(Vec3::ZERO), Vec3::ZERO);
    for _ in 0..300 {
        let o = dice.ball() * 9.0;
        let d = (dice.ball() * 2.0 - o).normalize();
        let got = w.hit(o, d, f32::MAX, 0.0).map(|h| h.t);
        let want = w
            .tris
            .iter()
            .filter_map(|t| {
                let (e1, e2) = (t.p[1] - t.p[0], t.p[2] - t.p[0]);
                let h = d.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    return None;
                }
                let s = o - t.p[0];
                let u = s.dot(h) / det;
                let q = s.cross(e1);
                let v = d.dot(q) / det;
                let k = e2.dot(q) / det;
                (u >= -1e-6 && v >= -1e-6 && u + v <= 1.000_001 && k > 1e-5).then_some(k)
            })
            .min_by(f32::total_cmp);
        match (got, want) {
            (Some(a), Some(b)) => assert!((a - b).abs() < 1e-4),
            (None, None) => {}
            other => panic!("{other:?}"),
        }
    }
}
#[test]
fn a_film_collects_passes_and_the_sky_can_be_left_out() {
    let w = floor_and_roof();
    let lens = Lens {
        eye: Vec3::new(0.0, 1.0, 6.0),
        forward: Vec3::NEG_Z,
        right: Vec3::X,
        up: Vec3::Y,
        half_height: 0.6,
        orthographic: false,
        aperture: 0.05,
        focus: 6.0,
    };
    let mut film = Film::new(24, 16);
    for _ in 0..4 {
        film.pass(&w, &lens, Quality { bounces: 2, clamp: 10.0 }, true, false);
    }
    let px = film.linear();
    assert_eq!((film.samples, px.len()), (4, 384));
    assert!(px.iter().any(|p| p[3] < 0.5) && px.iter().any(|p| p[3] > 0.9 && p[0] > 0.1));
    assert!(px.iter().all(|p| p.iter().all(|c| c.is_finite())));
}
