use super::{layers::*, *};

/// A flat grid of `w` by `d` four-sided faces that look up, one metre each.
pub(super) fn grid(w: u32, d: u32) -> Mesh {
    let points = (0..=d).flat_map(|z| (0..=w).map(move |x| Vec3::new(x as f32, 0.0, z as f32))).collect();
    let at = |x: u32, z: u32| z * (w + 1) + x;
    let faces = (0..d).flat_map(|z| (0..w).map(move |x| [at(x, z), at(x, z + 1), at(x + 1, z + 1), at(x + 1, z)]));
    Mesh::new(points, &[], faces).0
}
/// A box from 0 to 1, whose faces look out. Face 0 is the top.
pub(super) fn cube() -> Mesh {
    let points = (0..8).map(|i| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32)).collect();
    let faces = [[2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [1, 0, 2, 3], [5, 1, 3, 7], [0, 4, 6, 2]];
    Mesh::new(points, &[], faces).0
}
#[track_caller]
pub(super) fn sound(m: &Mesh) {
    assert_eq!(m.faults(), Vec::<String>::new());
}

#[test]
fn a_mesh_knows_its_parts() {
    let m = cube();
    sound(&m);
    assert_eq!((m.points().len(), m.edges().len(), m.face_count(), m.corner_count()), (8, 12, 6, 24));
    assert_eq!(m.face(0), [2, 6, 7, 3]);
    assert_eq!(m.edges()[m.face_edges(0)[0] as usize], (2, 6));
    assert_eq!(m.bounds(), Some((Vec3::ZERO, Vec3::ONE)));
    sound(&Mesh::default());
    assert_eq!(Mesh::default().bounds(), None);
}
#[test]
fn faces_that_make_no_sense_stay_out() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
    let (m, taken) = Mesh::new(points, &[(2, 0), (0, 2), (1, 1), (0, 9)], [vec![0, 1], vec![0, 1, 2], vec![0, 1, 0], vec![0, 1, 7]]);
    sound(&m);
    assert_eq!(taken, [1]);
    assert_eq!(m.edges()[0], (0, 2), "loose edges come first, once each");
    assert_eq!(m.edges().len(), 3);
}
#[test]
fn a_copy_shares_what_does_not_change() {
    let mut m = cube();
    m.layer_mut(UV, "UVMap")[0] = [0.5, 0.5];
    let before = m.clone();
    m.points_mut()[0].x = -1.0;
    m.layer_mut(MATERIAL, "")[0] = 2;
    assert_eq!(before.point(0), Vec3::ZERO);
    assert_eq!(before.layer(MATERIAL, ""), None);
    assert!(std::ptr::eq(before.layer(UV, "UVMap").unwrap(), m.layer(UV, "UVMap").unwrap()));
    assert!(std::ptr::eq(before.topology(), m.topology()), "moving points changes no neighbours");
}
#[test]
fn a_layer_starts_with_its_plain_value() {
    let mut m = cube();
    assert_eq!(m.layer_mut(COLOUR, "Paint").len(), 24);
    m.layer_mut(WEIGHT, "Arm")[3] = 0.5;
    m.layer_mut(WEIGHT, "Leg");
    assert_eq!(m.layer(COLOUR, "Paint").unwrap()[23], [1.0; 4]);
    assert_eq!(m.layer(WEIGHT, "Arm").unwrap()[3], 0.5);
    assert_eq!(m.layer(WEIGHT, "Leg").unwrap()[3], 0.0);
    sound(&m);
    m.remove_layer(Role::Weight, "Arm");
    assert_eq!((m.layer(WEIGHT, "Arm"), m.layers().len()), (None, 2));
}
