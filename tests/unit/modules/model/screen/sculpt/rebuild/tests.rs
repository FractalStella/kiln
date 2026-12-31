use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

#[test]
fn a_rebuilt_mesh_is_light_and_keeps_its_detail_when_asked() {
    let mut body = Body::new(Shape::Cube { size: 2.0 }.mesh(), vec![7]);
    for _ in 0..4 {
        body.change_levels(|levels, mesh| levels.add_level(mesh)).unwrap();
    }
    let (plain, none) = made(&body, 200, false).unwrap();
    assert!(none.is_none() && (120..300).contains(&plain.face_count()), "{}", plain.face_count());
    let (simple, detail) = made(&body, 200, true).unwrap();
    let (levels, shown) = detail.unwrap();
    assert!(levels.top() > 0 && shown.face_count() >= body.sculpted().face_count());
    body.replace(simple.clone(), Some((levels, shown.clone())));
    assert!(body.is_detailed() && body.mesh.is_same(&simple) && body.sculpted().is_same(&shown));
}
#[test]
fn a_single_sheet_is_refused() {
    assert!(made(&Body::new(Shape::Plane { size: 2.0 }.mesh(), vec![]), 500, false).is_err());
}
