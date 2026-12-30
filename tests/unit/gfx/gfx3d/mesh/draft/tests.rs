use super::{
    super::{layers::*, tests::*},
    *,
};

#[test]
fn an_untouched_draft_is_the_same_mesh() {
    let mut m = cube();
    m.layer_mut(SEAM, "")[5] = true;
    m.layer_mut(UV, "UVMap")[7] = [0.25, 0.75];
    let done = Draft::new(&m).finish();
    sound(&done.mesh);
    assert_eq!((done.mesh.points(), done.mesh.edges()), (m.points(), m.edges()));
    assert_eq!(done.mesh.layer(SEAM, ""), m.layer(SEAM, ""));
    assert_eq!(done.mesh.layer(UV, "UVMap"), m.layer(UV, "UVMap"));
    assert_eq!(done.points[7], Some(7));
}
#[test]
fn origins_mix_by_share() {
    let (a, b) = (Origin::Same(1), Origin::Same(2));
    assert_eq!(a.toward(&b, 0.25), Origin::Mix(vec![(1, 0.75), (2, 0.25)]));
    assert_eq!(a.toward(&a, 0.3), a);
    assert_eq!(a.toward(&b, 0.0), a);
    assert_eq!(a.toward(&Origin::New, 0.5), a, "nothing to mix with");
    assert_eq!(Origin::middle([]), Origin::New);
    let Origin::Mix(parts) = Origin::middle([&a, &b, &Origin::Same(3)]) else { panic!() };
    assert!(parts.iter().all(|p| (p.1 - 1.0 / 3.0).abs() < 1e-6));
}
#[test]
fn a_cut_edge_carries_every_layer_along() {
    let mut m = grid(2, 1);
    let e = m.edge_between(1, 4).unwrap();
    m.layer_mut(SEAM, "")[e as usize] = true;
    m.layer_mut(CREASE, "")[e as usize] = 0.5;
    m.layer_mut(WEIGHT, "Arm")[4] = 1.0;
    m.layer_mut(MATERIAL, "")[1] = 3;
    let flat: Vec<[f32; 2]> = (0..8).map(|c| m.point(m.corner_point(c))).map(|p| [p.x, p.z]).collect();
    m.layer_mut(UV, "UVMap").copy_from_slice(&flat);
    let mut draft = Draft::new(&m);
    let new = draft.split_edge(e, &[0.25, 0.5]);
    let done = draft.finish();
    let cut = &done.mesh;
    sound(cut);
    let new: Vec<u32> = new.iter().map(|p| done.points[*p as usize].unwrap()).collect();
    assert_eq!((cut.face(0).len(), cut.face(1).len(), cut.points().len()), (6, 6, 8));
    assert_eq!(cut.layer(WEIGHT, "Arm").unwrap()[new[0] as usize], 0.25);
    assert_eq!(cut.layer(MATERIAL, ""), Some(&[0, 3][..]));
    for pair in [1, new[0], new[1], 4].windows(2) {
        let e = cut.edge_between(pair[0], pair[1]).unwrap() as usize;
        assert!(cut.layer(SEAM, "").unwrap()[e] && cut.layer(CREASE, "").unwrap()[e] == 0.5);
    }
    assert_eq!(cut.layer(SEAM, "").unwrap().iter().filter(|s| **s).count(), 3);
    // The UVs were the places on the ground, so they still have to be.
    for (c, uv) in (0u32..).zip(cut.layer(UV, "UVMap").unwrap()) {
        let p = cut.point(cut.corner_point(c));
        assert!((p.x - uv[0]).abs() + (p.z - uv[1]).abs() < 1e-5, "corner {c}");
    }
}
#[test]
fn a_loose_edge_can_be_cut() {
    let (m, _) = Mesh::new(vec![Vec3::ZERO, Vec3::X], &[(0, 1)], Vec::<[u32; 3]>::new());
    let mut draft = Draft::new(&m);
    draft.split_edge(0, &[0.5]);
    let done = draft.finish().mesh;
    sound(&done);
    assert_eq!(done.edges(), [(0, 2), (1, 2)]);
}
#[test]
fn points_go_with_their_last_face_but_lone_ones_stay() {
    let mut points = grid(2, 1).points().to_vec();
    points.push(Vec3::ONE);
    let (m, _) = Mesh::new(points, &[], [[0, 3, 4, 1], [1, 4, 5, 2]]);
    let mut draft = Draft::new(&m);
    draft.remove_face(1);
    let done = draft.finish();
    sound(&done.mesh);
    assert_eq!(done.points, [Some(0), Some(1), None, Some(2), Some(3), None, Some(4)]);
    assert_eq!(done.faces, [Some(0), None]);
}
#[test]
fn the_middle_leaves_out_what_is_new() {
    let half = Origin::Mix(vec![(1, 0.5), (2, 0.5)]);
    assert_eq!(Origin::middle([&Origin::Same(1), &Origin::New, &Origin::Same(2)]), half);
}
