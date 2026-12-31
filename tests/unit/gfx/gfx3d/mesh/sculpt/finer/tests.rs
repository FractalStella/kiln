use super::{
    super::{
        Symmetry,
        brush::{Brush, Dab, Kind},
    },
    *,
};
use crate::gfx::gfx3d::{mesh::shapes::Shape, transform::PropShape};

#[test]
fn the_mesh_gets_finer_only_near_the_place_and_stays_closed() {
    let cube = Shape::Cube { size: 2.0 }.mesh();
    let mut clay = Clay::new(cube.clone());
    let at = Vec3::new(1.0, 1.0, 1.0);
    assert!(clay.refine(&[at], 0.3, 0.1, &mut Stroke::default()));
    let mesh = clay.mesh();
    assert_eq!(mesh.faults(), Vec::<String>::new());
    assert!(mesh.points().starts_with(cube.points()));
    assert!((0..mesh.edges().len() as u32).all(|e| !mesh.is_border(e)));
    let close = |p: u32| mesh.point(p).distance(at) < 0.3;
    let length = |e: &(u32, u32)| mesh.point(e.0).distance(mesh.point(e.1));
    assert!(mesh.edges().iter().filter(|e| close(e.0) && close(e.1)).all(|e| length(e) <= 0.1 * TOO_LONG));
    assert!(mesh.edges().iter().any(|e| length(e) > 0.9));
    assert!(!clay.refine(&[at], 0.3, 0.1, &mut Stroke::default()), "It is fine enough now");
}
#[test]
fn a_stroke_goes_on_over_the_points_that_it_adds() {
    let brush = Brush {
        kind: Kind::Layer,
        radius: 0.8,
        strength: 1.0,
        falloff: PropShape::Smooth,
        symmetry: Symmetry::default(),
        is_inverse: false,
        smooths: 0.0,
        offset: 0.0,
        faces: None,
        holds_edges: false,
    };
    let mut clay = Clay::new(Shape::Grid { size: 4.0, across: 20, deep: 20 }.mesh());
    let mut stroke = Stroke::default();
    let dab = Dab { at: Vec3::ZERO, travel: Vec3::ZERO, force: 1.0 };
    for _ in 0..30 {
        clay.dab(&brush, dab, &mut stroke);
    }
    let top = |clay: &Clay| clay.mesh().points().iter().map(|p| p.y).fold(0.0, f32::max);
    let high = top(&clay);
    assert!(high > 0.1 && clay.refine(&[Vec3::ZERO], 0.8, 0.08, &mut stroke));
    for _ in 0..30 {
        clay.dab(&brush, dab, &mut stroke);
    }
    assert!((top(&clay) - high).abs() < 0.02, "one height for the stroke: {high} and {}", top(&clay));
    let mut alone = Stroke::default();
    assert!(clay.refine(&[Vec3::ZERO], 0.5, 0.03, &mut alone) && !alone.is_empty(), "new faces are a change");
}
