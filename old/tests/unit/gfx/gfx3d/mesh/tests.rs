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

/// Every edge has two faces, which run along it in opposite directions.
#[track_caller]
pub(super) fn closed(m: &Mesh) {
    sound(m);
    for e in 0..m.edges().len() as u32 {
        let starts: Vec<u32> = m.topology().edge_corners.row(e).iter().map(|c| m.corner_point(*c)).collect();
        assert!(starts.len() == 2 && starts[0] != starts[1], "edge {e} {:?} has faces starting at {starts:?}", m.edges()[e as usize]);
    }
}
/// What a closed mesh holds.
pub(super) fn volume(m: &Mesh) -> f32 {
    m.triangles().corners.iter().map(|t| t.map(|c| m.point(m.corner_point(c)))).map(|[a, b, c]| a.cross(b).dot(c) / 6.0).sum()
}
pub(super) fn sizes(m: &Mesh) -> (usize, usize, usize) {
    sound(m);
    (m.points().len(), m.edges().len(), m.face_count())
}
pub(super) fn set<const N: usize>(pieces: [u32; N]) -> std::collections::BTreeSet<u32> {
    pieces.into()
}
/// A UV map in which every corner's UV is its place, seen from above.
pub(super) fn with_flat_uvs(mut m: Mesh) -> Mesh {
    let uvs: Vec<[f32; 2]> = (0..m.corner_count() as u32).map(|c| m.point(m.corner_point(c))).map(|p| [p.x, p.z]).collect();
    m.layer_mut(UV, "UVMap").copy_from_slice(&uvs);
    m
}
#[track_caller]
pub(super) fn uvs_fit(m: &Mesh) {
    for (c, uv) in (0u32..).zip(m.layer(UV, "UVMap").unwrap()) {
        let p = m.point(m.corner_point(c));
        assert!((p.x - uv[0]).abs() + (p.z - uv[1]).abs() < 1e-4, "corner {c} at {p} has {uv:?}");
    }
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

#[test]
fn a_layer_can_get_another_name_and_come_first() {
    let mut m = shapes::Shape::Cube { size: 1.0 }.mesh();
    let corners = m.corner_count();
    let first = m.layers().iter().find(|l| l.role == Role::Uv).unwrap().name.clone();
    m.set_uv_places("Light", &vec![glam::Vec2::ONE; corners]);
    m.rename_layer(Role::Uv, "Light", "Baked");
    m.put_layer_first(Role::Uv, "Baked");
    let names: Vec<_> = m.layers().iter().filter(|l| l.role == Role::Uv).map(|l| l.name.clone()).collect();
    assert_eq!(names, ["Baked".to_owned(), first]);
}
