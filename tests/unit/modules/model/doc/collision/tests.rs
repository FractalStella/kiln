use super::*;
use crate::gfx::gfx3d::mesh::{Mesh, shapes::Shape};

/// A post of 1 by 4 by 1 metres that stands off the middle.
fn post() -> Body {
    let place = Mat4::from_translation(Vec3::new(3.0, 2.0, 0.0)) * Mat4::from_scale(Vec3::new(1.0, 4.0, 1.0));
    Body::new(Mesh::joined(&[(&Shape::Cube { size: 1.0 }.mesh(), place)], |_, slot| slot), vec![])
}
fn bounds(lines: &[[Vec3; 2]]) -> (Vec3, Vec3) {
    let all = || lines.iter().flatten().copied();
    (all().reduce(Vec3::min).unwrap(), all().reduce(Vec3::max).unwrap())
}

#[test]
fn every_shape_reaches_around_the_mesh() {
    let body = post();
    let (low, high) = body.mesh.bounds().unwrap();
    for (kind, name, _) in Collision::ALL {
        let lines = kind.lines(&body);
        assert_eq!(lines.is_empty(), kind == Collision::None, "{name}");
        if lines.is_empty() {
            continue;
        }
        let (a, b) = bounds(&lines);
        assert!(a.cmple(low + 1e-3).all() && b.cmpge(high - 1e-3).all(), "{name} {a} {b}");
        if kind != Collision::Ball {
            assert!((a.y, b.y) == (0.0, 4.0) || (a.y.abs() < 1e-4 && (b.y - 4.0).abs() < 1e-4), "{name} is as tall");
        }
        assert!(kind.lines(&Body::new(Mesh::default(), vec![])).is_empty());
    }
    assert_eq!([Collision::Box, Collision::Hull, Collision::Mesh].map(|k| k.lines(&body).len()), [12; 3]);
}
