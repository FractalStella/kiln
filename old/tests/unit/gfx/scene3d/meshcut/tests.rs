use super::*;
use crate::gfx::scene3d::meshtools::open_edges;
fn volume(m: &EMesh) -> f32 {
    m.triangles().iter().map(|t| v3(m.verts[t.1 as usize]).dot(v3(m.verts[t.2 as usize]).cross(v3(m.verts[t.3 as usize]))) / 6.0).sum()
}
#[test]
fn one_square_insets_like_a_scale_and_two_inset_as_one_region() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let walls = inset(&mut m, &[4].into(), 0.25, 0.0, false, false);
    assert_eq!((walls.len(), m.faces.len()), (4, 10));
    assert!(
        m.faces[4]
            .v
            .iter()
            .all(|&v| (m.verts[v as usize][0].abs() - 0.75).abs() < 1e-4 && (m.verts[v as usize][2].abs() - 0.75).abs() < 1e-4)
    );
    let mut plane = make_plane(4.0, 2.0, 2, 1);
    let region = inset(&mut plane, &[0, 1].into(), 0.25, 0.5, false, false);
    assert_eq!(region.len(), 6);
    let mut apart = make_plane(4.0, 2.0, 2, 1);
    assert_eq!(inset(&mut apart, &[0, 1].into(), 0.25, 0.0, false, true).len(), 8);
    assert!(plane.faces[0].v.iter().all(|&v| (plane.verts[v as usize][1] - 0.5).abs() < 1e-4));
    let mut out = make_plane(2.0, 2.0, 1, 1);
    inset(&mut out, &[0].into(), 0.25, 0.0, true, false);
    assert!((out.bounds().max.x - 1.25).abs() < 1e-4);
}
#[test]
fn number_of_cuts_makes_a_grid_and_leaves_no_cracks() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let all: HashSet<usize> = (0..6).collect();
    let made = subdivide_cuts(&mut m, &all, 3, 0.0, 0.0, 0);
    assert_eq!((made.len(), m.faces.len(), m.verts.len(), open_edges(&m).len()), (96, 96, 98, 0));
    assert!((volume(&m) - 8.0).abs() < 1e-3);
    let mut one = make_box(2.0, 2.0, 2.0);
    subdivide_cuts(&mut one, &[4].into(), 2, 0.0, 0.0, 0);
    assert_eq!((one.faces.len(), open_edges(&one).len()), (14, 0));
    let mut round = make_box(2.0, 2.0, 2.0);
    subdivide_cuts(&mut round, &all, 3, 1.0, 0.0, 0);
    assert!(volume(&round) > 9.0 && open_edges(&round).is_empty(), "{}", volume(&round));
    let mut rough = make_box(2.0, 2.0, 2.0);
    subdivide_cuts(&mut rough, &all, 3, 0.0, 0.5, 3);
    assert!(rough.verts[8..].iter().any(|p| p.iter().all(|c| c.abs() != 1.0)));
}
#[test]
fn flattening_removes_the_warp() {
    let mut m = make_plane(2.0, 2.0, 1, 1);
    m.verts[0][1] = 0.5;
    let before = warp_of(&m, &m.faces[0]);
    flatten_faces(&mut m, &[0].into(), 1.0, 20);
    assert!(warp_of(&m, &m.faces[0]) < before * 0.01);
}
