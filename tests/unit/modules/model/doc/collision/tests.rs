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
        let lines = kind.lines(&body, Vec3::ONE);
        assert_eq!(lines.is_empty(), kind == Collision::None, "{name}");
        if lines.is_empty() {
            continue;
        }
        let (a, b) = bounds(&lines);
        assert!(a.cmple(low + 1e-3).all() && b.cmpge(high - 1e-3).all(), "{name} {a} {b}");
        if kind != Collision::Ball {
            assert!((a.y, b.y) == (0.0, 4.0) || (a.y.abs() < 1e-4 && (b.y - 4.0).abs() < 1e-4), "{name} is as tall");
        }
        assert!(kind.lines(&Body::new(Mesh::default(), vec![]), Vec3::ONE).is_empty());
    }
    assert_eq!([Collision::Box, Collision::Hull, Collision::Mesh].map(|k| k.lines(&body, Vec3::ONE).len()), [12; 3]);
}

#[test]
fn what_is_round_stays_round_under_a_stretched_object() {
    let body = post();
    let scale = Vec3::new(2.0, 0.5, 1.0);
    let Some(Bumper::Ball { middle, radius }) = Collision::Ball.shape(&body, scale) else { panic!() };
    assert_eq!(middle, Vec3::new(6.0, 1.0, 0.0));
    assert!((radius - Vec3::new(1.0, 1.0, 0.5).length()).abs() < 1e-5, "{radius}");
    let (low, high) = bounds(&Collision::Ball.lines(&body, scale).into_iter().map(|l| l.map(|p| p * scale)).collect::<Vec<_>>());
    assert!((high - low - Vec3::splat(radius * 2.0)).abs().max_element() < 0.01, "{low} {high}");
    // Lower than it is wide, a capsule is a ball.
    let Some(Bumper::Capsule { radius, height, .. }) = Collision::Capsule.shape(&body, scale) else { panic!() };
    assert_eq!(height, radius * 2.0);
    let Some(Bumper::Box { size, .. }) = Collision::Box.shape(&body, scale) else { panic!() };
    assert_eq!(size, Vec3::new(2.0, 2.0, 1.0));
}

#[test]
fn nothing_to_bump_into_without_a_scale() {
    for (kind, name, _) in Collision::ALL {
        assert_eq!(kind.shape(&post(), Vec3::new(1.0, 0.0, 1.0)), None, "{name}");
    }
}
