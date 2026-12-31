use super::{
    super::{choice::Element, layers::*, tests::*},
    *,
};
use glam::Vec3;

#[test]
fn joined_meshes_stand_side_by_side_with_their_layers() {
    let (mut a, mut b) = (cube(), with_flat_uvs(cube()));
    a.layer_mut(SEAM, "")[5] = true;
    a.layer_mut(WEIGHT, "Arm").fill(0.5);
    b.layer_mut(SEAM, "")[7] = true;
    b.layer_mut(MATERIAL, "")[2] = 1;
    let away = Mat4::from_translation(Vec3::X * 3.0);
    let m = Mesh::joined(&[(&a, Mat4::IDENTITY), (&b, away)], |part, slot| part as i32 * 10 + slot);
    closed(&m);
    assert_eq!(sizes(&m), (16, 24, 12));
    assert!((volume(&m) - 2.0).abs() < 1e-4);
    let seams = m.layer(SEAM, "").unwrap();
    assert_eq!((0..24).filter(|e| seams[*e]).collect::<Vec<_>>(), [5, 19]);
    let weights = m.layer(WEIGHT, "Arm").unwrap();
    assert_eq!((weights[7], weights[8]), (0.5, 0.0));
    assert_eq!(m.layer(MATERIAL, "").unwrap()[4..9], [0, 0, 10, 10, 11]);
    assert_eq!(m.layer(UV, "UVMap").unwrap()[24..], *b.layer(UV, "UVMap").unwrap());
    let plain = Mesh::joined(&[(&cube(), Mat4::IDENTITY), (&cube(), away)], |part, slot| part as i32 + slot);
    assert_eq!(plain.layer(MATERIAL, "").unwrap()[5..7], [0, 1], "slots are told apart even when neither had any");
    assert_eq!(sizes(&Mesh::joined(&[], |_, slot| slot)), (0, 0, 0));
}
#[test]
fn a_mirrored_mesh_still_looks_out() {
    let mut m = cube();
    m.layer_mut(SHAPE, "Wide")[1] = [1.0, 0.0, 0.0];
    let out = m.placed(Mat4::from_scale(Vec3::new(-2.0, 1.0, 1.0)));
    closed(&out);
    assert!((volume(&out) - 2.0).abs() < 1e-5);
    assert_eq!(out.layer(SHAPE, "Wide").unwrap()[1], [-2.0, 0.0, 0.0]);
}
#[test]
fn chosen_pieces_can_stand_alone() {
    let m = with_flat_uvs(grid(3, 1));
    let faces = m.only(&Choice::new(Element::Face, [1]));
    assert_eq!(sizes(&faces.mesh), (4, 4, 1));
    uvs_fit(&faces.mesh);
    let edges = m.only(&Choice::new(Element::Edge, [m.edge_between(0, 1).unwrap(), m.edge_between(1, 2).unwrap()]));
    assert_eq!(sizes(&edges.mesh), (3, 2, 0));
    let points = m.only(&Choice::new(Element::Point, [0, 1, 4, 5, 7]));
    assert_eq!(sizes(&points.mesh), (5, 4, 1), "a face whose points are all chosen comes along");
}
#[test]
fn copies_are_chosen_and_the_old_ones_stay() {
    let m = with_flat_uvs(grid(2, 1));
    for (kind, piece, sizes_now) in [(Element::Face, 1, (10, 11, 3)), (Element::Edge, 0, (8, 8, 2)), (Element::Point, 3, (7, 7, 2))] {
        let made = m.duplicate(&Choice::new(kind, [piece]));
        assert_eq!(sizes(&made.done.mesh), sizes_now, "{kind:?}");
        assert_eq!(made.choice.pieces().len(), 1);
        assert!(made.choice.points(&made.done.mesh).iter().all(|p| *p >= 6), "{kind:?}: the copy is chosen");
    }
}
