use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

#[test]
fn the_line_of_a_loop_cut_goes_once_around_a_cube() {
    let cube = Shape::Cube { size: 2.0 }.mesh();
    let lines = cut_lines(&cube, 0, 1);
    assert_eq!(lines.len(), 4);
    // Every line lies in a side of the cube, halfway up the edge that is cut.
    let (a, b) = cube.edges()[0];
    let along = (cube.point(b) - cube.point(a)).normalize();
    assert!(lines.iter().all(|(a, b)| a.dot(along).abs() < 1e-5 && b.dot(along).abs() < 1e-5));
    assert_eq!(cut_lines(&cube, 0, 3).len(), 12);
}
