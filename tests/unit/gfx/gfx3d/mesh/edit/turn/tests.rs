use crate::gfx::gfx3d::mesh::tests::*;

#[test]
fn turned_faces_find_out_again() {
    let m = cube();
    for wrong in [set([1]), set([0, 2, 5]), (0..6).collect()] {
        let bad = m.flip(&wrong).mesh;
        let good = bad.face_out(&(0..6).collect()).mesh;
        closed(&good);
        assert!((volume(&good) - 1.0).abs() < 1e-5);
    }
}
#[test]
fn a_flip_takes_the_uvs_along() {
    let m = with_flat_uvs(grid(2, 1));
    let out = m.flip(&set([0])).mesh;
    uvs_fit(&out);
    assert_eq!((out.face_normal(0).y, out.face_normal(1).y), (-1.0, 1.0));
}
