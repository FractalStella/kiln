use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

fn at(z: f32, outline: &[(f32, f32)]) -> Vec<Vec3> {
    outline.iter().map(|(x, y)| Vec3::new(*x, *y, z)).collect()
}

#[test]
fn a_corner_goes_right_through_and_the_cut_is_closed() {
    let cube = Shape::Cube { size: 2.0 }.mesh();
    let mut corner = vec![(0.5, 0.5), (3.0, 0.5), (3.0, 3.0), (0.5, 3.0)];
    for _ in 0..2 {
        let made = cube.trimmed(&at(2.0, &corner), &at(-2.0, &corner), &Symmetry::default()).unwrap();
        assert!((0..made.edges().len() as u32).all(|e| !made.is_border(e)));
        assert!(made.points().iter().all(|p| p.x < 0.501 || p.y < 0.501));
        assert!(made.points().iter().any(|p| p.x > 0.99) && made.points().iter().any(|p| p.x < -0.99 && p.y > 0.99));
        // Drawn the other way round it does the same.
        corner.reverse();
    }
}
#[test]
fn symmetry_trims_both_sides() {
    let cube = Shape::Cube { size: 2.0 }.mesh();
    let end = [(0.5, -3.0), (3.0, -3.0), (3.0, 3.0), (0.5, 3.0)];
    let both = Symmetry { mirror: [true, false, false], ..Default::default() };
    let made = cube.trimmed(&at(2.0, &end), &at(-2.0, &end), &both).unwrap();
    let (low, high) = made.bounds().unwrap();
    assert!((low.x + 0.5).abs() < 1e-3 && (high.x - 0.5).abs() < 1e-3, "{low} {high}");
}
#[test]
fn a_loop_in_the_outline_is_noticed() {
    let square = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    let eight = [Vec2::ZERO, Vec2::ONE, Vec2::X, Vec2::Y];
    assert!(!crosses_itself(&square) && crosses_itself(&eight));
}
