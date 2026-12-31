use super::*;

/// A cube of two metres.
fn cube() -> Mesh {
    let points = (0..8).map(|i| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0 - 1.0).collect();
    let faces = [[0u32, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Mesh::new(points, &[], faces).0
}
fn is_near(a: &Mesh, b: &Mesh) -> bool {
    a.points().len() == b.points().len() && a.points().iter().zip(b.points()).all(|(a, b)| a.distance(*b) < 1e-4)
}
/// Lifts one point.
fn lifted(mesh: &Mesh, p: usize, by: f32) -> Mesh {
    let mut mesh = mesh.clone();
    mesh.points_mut()[p] += Vec3::splat(by);
    mesh
}

#[test]
fn fine_detail_stays_when_the_simple_level_is_shown_and_follows_it() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    let second = levels.add_level(&first).unwrap();
    assert_eq!((first.face_count(), second.face_count(), levels.top()), (24, 96, 2));
    let fine = lifted(&second, 60, 0.3);
    let simple = levels.show(&fine, 0).unwrap();
    assert!(is_near(&simple, &cube()));
    let back = levels.show(&simple, 2).unwrap();
    assert!(is_near(&back, &fine));

    // The whole cube goes up, and the detail goes along.
    let simple = levels.show(&back, 0).unwrap();
    let mut up = simple.clone();
    up.points_mut().iter_mut().for_each(|p| p.y += 5.0);
    let there = levels.show(&up, 2).unwrap();
    assert!(there.points().iter().zip(fine.points()).all(|(a, b)| a.distance(*b + Vec3::Y * 5.0) < 1e-3));
}
#[test]
fn another_shape_at_the_simple_level_drops_the_finer_ones_and_is_refused_above_it() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    assert_eq!(levels.clone().take(&cube()), Err(ADDED));
    levels.show(&first, 0).unwrap();
    assert_eq!(levels.take(&first), Ok(true));
    assert_eq!(levels.top(), 0);
}
#[test]
fn a_look_at_a_level_changes_nothing() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    let was = levels.clone();
    let simple = levels.show(&first, 0).unwrap();
    levels.show(&simple, 1).unwrap();
    assert!(levels == was);
}
#[test]
fn a_layer_is_as_strong_as_wanted_and_leaves_the_others_alone() {
    let mut levels = Levels::new(&cube());
    let first = lifted(&levels.add_level(&cube()).unwrap(), 3, 0.2);
    levels.add_layer(&first, "Bark".into()).unwrap();
    let both = lifted(&first, 20, 0.4);
    let half = levels.change_layer(&both, 1, |l| l.amount = 0.5).unwrap();
    assert!(is_near(&half, &lifted(&first, 20, 0.2)));
    let hidden = levels.change_layer(&half, 1, |l| l.is_shown = false).unwrap();
    assert!(is_near(&hidden, &first) && levels.why_not().is_some());
    let shown = levels.change_layer(&hidden, 1, |l| (l.is_shown, l.amount) = (true, 1.0)).unwrap();
    assert!(is_near(&shown, &both));
    // Sculpted at half strength, the layer keeps twice as much.
    let half = levels.change_layer(&shown, 1, |l| l.amount = 0.5).unwrap();
    let more = lifted(&half, 21, 0.1);
    let whole = levels.change_layer(&more, 1, |l| l.amount = 1.0).unwrap();
    assert!(is_near(&whole, &lifted(&both, 21, 0.2)));

    let joined = levels.clone().join_down(&whole, 1).unwrap();
    assert!(is_near(&joined, &whole));
    let gone = levels.delete_layer(&whole, 1).unwrap();
    assert!(is_near(&gone, &first) && levels.delete_layer(&gone, 0).is_err());
}
#[test]
fn the_simpler_levels_take_the_sculpted_form() {
    let mut levels = Levels::new(&cube());
    let mut fine = levels.add_level(&cube()).unwrap();
    fine.points_mut().iter_mut().for_each(|p| p.x *= 3.0);
    let same = levels.reshape_simpler(&fine).unwrap();
    assert!(is_near(&same, &fine) && is_near(&levels.build(1), &fine));
    let wide = |m: &Mesh| m.points().iter().map(|p| p.x).fold(0.0, f32::max);
    assert!(wide(&levels.build(0)) > 2.0);
}
#[test]
fn the_mask_and_the_face_sets_go_along() {
    let mut levels = Levels::new(&cube());
    let mut simple = cube();
    simple.layer_mut(MASK, "")[2] = 1.0;
    simple.layer_mut(FACE_SET, "")[4] = 7;
    let fine = {
        let first = levels.add_level(&simple).unwrap();
        levels.add_level(&first).unwrap()
    };
    let sets = |m: &Mesh| m.layer(FACE_SET, "").unwrap().iter().filter(|s| **s == 7).count();
    assert_eq!((sets(&fine), fine.layer(MASK, "").unwrap()[2]), (16, 1.0));
    let first = levels.show(&fine, 1).unwrap();
    assert_eq!((sets(&first), first.layer(MASK, "").unwrap()[2]), (4, 1.0));
    let simple = levels.show(&first, 0).unwrap();
    assert_eq!(simple.layer(FACE_SET, "").unwrap(), [0, 0, 0, 0, 7, 0]);
}
#[test]
fn hidden_faces_stay_hidden_at_another_level() {
    let mut levels = Levels::new(&cube());
    let mut simple = cube();
    simple.layer_mut(HIDDEN, "")[4] = true;
    let first = levels.add_level(&simple).unwrap();
    let count = |m: &Mesh| m.layer(HIDDEN, "").map_or(0, |h| h.iter().filter(|h| **h).count());
    let fine = levels.add_level(&first).unwrap();
    assert_eq!((count(&first), count(&fine)), (4, 16));
    let mut open = fine.clone();
    open.layer_mut(HIDDEN, "").fill(false);
    assert_eq!((count(&levels.show(&fine, 0).unwrap()), levels.level()), (1, 0));
    levels.show(&simple, 2).unwrap();
    let low = levels.show(&open, 0).unwrap();
    assert_eq!(count(&low), 0);
    // Hidden or shown on the simple mesh while a finer level is there.
    let shown = levels.show(&low, 2).unwrap();
    let mut other = cube();
    other.layer_mut(HIDDEN, "")[..2].fill(true);
    let shown = levels.follow(&shown, &other).unwrap();
    assert_eq!(count(&shown), 32);
    assert_eq!(count(&levels.follow(&shown, &other).unwrap()), 32);
    assert_eq!(count(&levels.follow(&shown, &cube()).unwrap()), 0);
}
#[test]
fn what_a_level_stands_on_is_made_anew_when_it_changes() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    levels.add_layer(&first, "Bark".into()).unwrap();
    let low = lifted(&first, 3, 0.4);
    let second = levels.add_level(&low).unwrap();
    let fine = lifted(&second, 40, 0.2);
    // The layer has something at both levels, so its strength moves the ground of the finer one too.
    let half = levels.change_layer(&fine, 1, |l| l.amount = 0.5).unwrap();
    let mut anew = Levels { ground: OnceLock::new(), ..levels.clone() };
    assert!(is_near(&half, &anew.build(2)) && !is_near(&half, &fine));
    assert!(is_near(&levels.change_layer(&half, 1, |l| l.amount = 1.0).unwrap(), &fine));
    anew.delete_layer(&half, 1).unwrap();
    assert!(is_near(&anew.build(2), &Levels { ground: OnceLock::new(), ..anew.clone() }.build(2)));
}
#[test]
fn a_loose_edge_and_a_layer_of_another_length_do_not_fit() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    levels.take(&lifted(&first, 9, 0.5)).unwrap();
    assert_eq!([0, 1].map(|k| levels.points(k)), [8, first.points().len()]);
    assert!(Levels::from_bytes(&levels.to_bytes()).is_some_and(|back| back == levels));
    levels.layers[0].by[1] = Some(Arc::new(vec![Vec3::ONE; 5]));
    assert!(Levels::from_bytes(&levels.to_bytes()).is_none());

    let faces: Vec<Vec<u32>> = (0..6).map(|f| cube().face(f).to_vec()).collect();
    let loose = Mesh::new(cube().points().to_vec(), &[(0, 7)], faces).0;
    assert!(!loose.is_shaped_as(&cube()) && !levels.fits(&loose));
}
#[test]
fn a_change_of_the_simple_mesh_elsewhere_takes_the_detail_along() {
    let mut levels = Levels::new(&cube());
    let first = levels.add_level(&cube()).unwrap();
    let second = levels.add_level(&first).unwrap();
    assert_eq!([0, 1, 2].map(|k| levels.faces(k)), [6, 24, 96]);
    let sculpted = lifted(&second, 30, 0.2);
    let mut simple = cube();
    simple.points_mut().iter_mut().for_each(|p| p.x += 5.0);
    let there = levels.follow(&sculpted, &simple).unwrap();
    let aside = sculpted.placed(Mat4::from_translation(Vec3::X * 5.0));
    assert!(is_near(&there, &aside) && levels.level() == 2);
    // Other faces have no place for the detail.
    let mut dropped = levels.clone();
    assert!(levels.fits(&simple) && !levels.fits(&first));
    assert!(is_near(&dropped.follow(&there, &first).unwrap(), &first) && !dropped.is_detailed());
}
#[test]
fn detail_is_stretched_and_mirrored_with_its_mesh() {
    let mut levels = Levels::new(&cube());
    let first = lifted(&levels.add_level(&cube()).unwrap(), 9, 0.3);
    levels.add_layer(&first, "Wrinkles".into()).unwrap();
    let both = lifted(&first, 12, 0.1);
    levels.show(&both, 1).unwrap();
    for size in [Vec3::new(3.0, 1.0, 0.5), Vec3::new(-1.0, 2.0, 1.0)] {
        let m = Mat4::from_scale(size) * Mat4::from_rotation_x(0.4);
        assert!(is_near(&levels.placed(m).build(1), &both.placed(m)));
    }
}
#[test]
fn levels_come_back_from_their_bytes() {
    let mut levels = Levels::new(&cube());
    let first = lifted(&levels.add_level(&cube()).unwrap(), 9, 0.3);
    levels.add_layer(&first, "Wrinkles".into()).unwrap();
    levels.show(&lifted(&first, 3, 0.1), 0).unwrap();
    let bytes = levels.to_bytes();
    assert_eq!(Levels::from_bytes(&bytes).unwrap(), levels);
    assert!(Levels::from_bytes(&bytes[..bytes.len() - 1]).is_none() && Levels::from_bytes(&[]).is_none());
    assert_eq!(levels.bytes_beside(Some(&levels.clone())), 0);
    assert!(levels.bytes_beside(None) > 0);
}
