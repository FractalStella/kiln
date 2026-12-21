use super::*;
#[test]
fn a_falling_box_lands_on_the_floor_and_comes_to_rest() {
    let (b, _) = Body::from_mesh(
        &make_box(1.0, 1.0, 1.0),
        Mat4::from_rotation_translation(Quat::from_rotation_z(0.4), Vec3::new(0.0, 3.0, 0.0)),
        true,
        false,
    );
    let mut bodies = vec![b];
    let frames = run_bodies(&mut bodies, &Air::default(), 150, 30.0, 8);
    let (at, turn) = frames.last().unwrap()[0];
    assert!((at.y - 0.5).abs() < 0.05, "{at}");
    let up = turn * Vec3::X;
    assert!(up.y.abs() < 0.12 || up.y.abs() > 0.99, "it lies flat: {up}");
    assert!(bodies[0].velocity.length() < 0.1);
}
#[test]
fn a_ball_rests_on_a_still_box() {
    let (floor, _) = Body::from_mesh(&make_box(4.0, 0.5, 4.0), Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)), false, false);
    let (ball, _) = Body::from_mesh(&make_sphere(0.4, 12, 8), Mat4::from_translation(Vec3::new(0.0, 3.0, 0.0)), true, true);
    let mut bodies = vec![floor, ball];
    run_bodies(&mut bodies, &Air::default(), 90, 30.0, 8);
    assert!((bodies[1].at.y - 1.65).abs() < 0.07, "{}", bodies[1].at);
    assert_eq!(bodies[0].at.y, 1.0);
}
#[test]
fn cloth_hangs_from_its_pins_and_drapes_over_a_shape() {
    let sheet = {
        let mut m = make_plane(2.0, 2.0, 12, 12);
        for p in m.verts.iter_mut() {
            p[1] = 2.0;
        }
        m
    };
    let pins: Vec<f32> = sheet.verts.iter().map(|p| if p[2] < -0.99 { 1.0 } else { 0.0 }).collect();
    let hung = run_cloth(&sheet, &pins, &Air { floor: None, ..Default::default() }, &Fabric::default(), &Obstacles::new(&[]), 60, 30.0);
    let end = hung.last().unwrap();
    assert!(end.iter().zip(&pins).filter(|(_, p)| **p > 0.5).all(|(v, _)| (v[1] - 2.0).abs() < 1e-5));
    assert!(end.iter().map(|p| p[1]).fold(f32::MAX, f32::min) < 0.6);
    let ball = {
        let mut m = make_sphere(0.5, 16, 12);
        for p in m.verts.iter_mut() {
            p[1] += 1.0;
        }
        m
    };
    let draped = run_cloth(&sheet, &[], &Air::default(), &Fabric::default(), &Obstacles::new(&[ball]), 45, 30.0);
    let end = draped.last().unwrap();
    assert!(end.iter().all(|p| (Vec3::from(*p) - Vec3::new(0.0, 1.0, 0.0)).length() > 0.45), "nothing falls through the ball");
    let middle = end[end.len() / 2];
    assert!(middle[1] > 1.35, "the middle rests on top: {middle:?}");
}
#[test]
fn a_soft_ball_with_shape_keeping_squashes_and_recovers_its_size() {
    let ball = {
        let mut m = make_sphere(0.5, 16, 12);
        for p in m.verts.iter_mut() {
            p[1] += 2.0;
        }
        m
    };
    let frames = run_cloth(
        &ball,
        &[],
        &Air::default(),
        &Fabric { shape: 0.4, pressure: 1.0, bend: 0.1, ..Default::default() },
        &Obstacles::new(&[]),
        90,
        30.0,
    );
    let end = frames.last().unwrap();
    let low = end.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let high = end.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(low > -0.01 && high - low > 0.55 && high - low < 1.1, "{low} {high}");
}
#[test]
fn hair_grows_from_the_surface_as_cards_or_lines_and_particles_follow_gravity() {
    let m = make_plane(1.0, 1.0, 2, 2);
    let cards = grow_hair(
        &m,
        &HashSet::new(),
        None,
        &Hair { count: 40, segments: 4, droop: 0.0, random: 0.0, clump: 0.0, ..Default::default() },
        Some(3),
    );
    assert_eq!((cards.faces.len(), cards.verts.len()), (160, 400));
    assert!(cards.bounds().max.y > 0.2 && cards.faces.iter().all(|f| f.m == Some(3)));
    let lines = grow_hair(&m, &[0].into(), None, &Hair { count: 10, cards: false, ..Default::default() }, None);
    assert_eq!(lines.wire_edges().count(), 60);
    assert!(lines.faces.is_empty());
    let roots = particle_roots(&m, 20, 1);
    let burst = Burst { emit_for: 0.0, spread: 0.0, ..Default::default() };
    let air = Air { floor: None, ..Default::default() };
    let early = particles_at(&roots, &burst, &air, 0.1);
    let late = particles_at(&roots, &burst, &air, 1.5);
    assert!(early.iter().flatten().all(|p| p.at.y > 0.0) && late.iter().flatten().all(|p| p.at.y < early[0].unwrap().at.y + 0.01));
    assert!(particles_at(&roots, &burst, &air, 5.0).iter().all(Option::is_none));
}
