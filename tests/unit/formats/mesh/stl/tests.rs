use super::*;

#[test]
fn it_goes_out_with_z_up_and_comes_back() {
    let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y];
    let file = write(&[triangle, [Vec3::ZERO, Vec3::Y, Vec3::Z]], 1000.0);
    assert_eq!(file.len(), 84 + 2 * 50);
    let part = read(&file, 0.001).unwrap();
    assert_eq!(part.points.len(), 4, "the triangles share their points");
    let place = |k: usize| Vec3::from(part.points[part.faces[0].points[k] as usize]);
    assert!((0..3).all(|k| place(k).distance(triangle[k]) < 1e-6));
}
#[test]
fn it_reads_text_and_refuses_the_rest() {
    let text = |points: &str| format!("solid a\nfacet normal 0 0 1\nouter loop\n{points}endloop\nendfacet\nendsolid");
    let part = read(text("vertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\n").as_bytes(), 1.0).unwrap();
    assert_eq!(part.faces.len(), 1);
    for wrong in ["", "vertex 0 0 0\n", "vertex 0 0\n", "vertex 0 0 0\nvertex 1 0 0\nvertex 0 inf 0\n"] {
        assert!(read(text(wrong).as_bytes(), 1.0).is_err(), "{wrong}");
    }
    assert!(read(b"nonsense", 1.0).is_err());
}
