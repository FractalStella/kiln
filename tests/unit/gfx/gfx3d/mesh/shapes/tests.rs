use super::{super::tests::sound, *};

#[test]
fn every_shape_is_sound_and_named_once() {
    let mut names = std::collections::HashSet::new();
    for shape in Shape::ALL {
        let m = shape.mesh();
        sound(&m);
        assert!(names.insert(shape.label()));
        assert!(!m.points().is_empty(), "{shape:?}");
        if let Some(uvs) = m.layer(UV, FIRST_UV) {
            assert!(uvs.iter().flatten().all(|v| (-0.001..=1.001).contains(v)), "{shape:?} leaves the picture");
        }
    }
}
#[test]
fn closed_shapes_have_no_gaps_and_look_out() {
    let closed = |s: Shape| {
        matches!(s, Shape::Cube { .. } | Shape::Cylinder { .. } | Shape::Cone { .. } | Shape::Ball { .. } | Shape::Icosphere { .. })
    };
    let upside_down = Shape::Cone { radius: 0.0, top: 0.5, height: 1.0, sides: 8, filled: true };
    for shape in Shape::ALL.into_iter().filter(|s| closed(*s)).chain([upside_down]) {
        let m = shape.mesh();
        assert!((0..m.edges().len() as u32).all(|e| m.edge_faces(e).count() == 2), "{shape:?} has a gap");
        assert!((0..m.face_count() as u32).all(|f| m.face_normal(f).dot(m.face_centre(f)) > 0.0), "{shape:?} looks in");
    }
    let ring = Shape::ALL[7].mesh();
    for f in 0..ring.face_count() as u32 {
        let c = ring.face_centre(f);
        let middle = Vec3::new(c.x, 0.0, c.z).normalize() * 0.5;
        assert!(ring.face_normal(f).dot(c - middle) > 0.0);
        assert_eq!(ring.face(f).len(), 4);
    }
    for flat in [Shape::ALL[0], Shape::ALL[8], Shape::Circle { radius: 1.0, sides: 6, filled: true }] {
        assert_eq!(flat.mesh().face_normal(0), Vec3::Y);
    }
}
#[test]
fn sizes_are_what_was_asked() {
    let size = |s: Shape| s.mesh().bounds().map(|(lo, hi)| hi - lo).unwrap();
    assert_eq!(size(Shape::Cube { size: 2.0 }), Vec3::splat(2.0));
    assert!((size(Shape::Cylinder { radius: 0.5, height: 3.0, sides: 4, filled: false }) - Vec3::new(1.0, 3.0, 1.0)).length() < 1e-5);
    let m = Shape::Icosphere { radius: 2.0, divisions: 3 }.mesh();
    assert_eq!((m.points().len(), m.face_count()), (642, 1280));
    assert!(m.points().iter().all(|p| (p.length() - 2.0).abs() < 1e-5));
    assert_eq!(Shape::Ball { radius: 1.0, sides: 8, rings: 4 }.mesh().points().len(), 26);
}
#[test]
fn numbers_that_make_no_shape_are_raised() {
    for shape in [
        Shape::Circle { radius: 1.0, sides: 0, filled: true },
        Shape::Ball { radius: 1.0, sides: 1, rings: 0 },
        Shape::Grid { size: 1.0, across: 0, deep: 0 },
        Shape::Torus { radius: 1.0, tube: 0.1, sides: 2, tube_sides: 1 },
        Shape::Icosphere { radius: 1.0, divisions: 0 },
        Shape::Cone { radius: 0.0, top: 0.0, height: 1.0, sides: 2, filled: true },
    ] {
        sound(&shape.mesh());
    }
}
