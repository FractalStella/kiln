use super::*;
use crate::{
    gfx::gfx3d::{camera::Cam, mesh::shapes::Shape},
    modules::model::doc::{Doc, Kind, Place, work::Work},
};

const SIZE: Vec2 = Vec2::new(800.0, 600.0);
/// Looks along -Z at the origin, 10 metres away.
fn cam() -> Cam {
    Cam::orbit_about(Vec3::ZERO, 0.0, 0.0, 10.0, 1.0, 0.05, 1000.0)
}
fn around(p: Vec3, reach: f32) -> Area {
    let cam = cam();
    let at = Eye { cam: &cam, size: SIZE }.place_of(p).unwrap();
    Area::frame(at + reach, at - reach)
}
fn count(kind: Element, frame: Area, open: bool) -> usize {
    let cam = cam();
    let mesh = Shape::Cube { size: 2.0 }.mesh();
    pieces_in(&mesh, kind, Sight::new(Eye { cam: &cam, size: SIZE }, Mat4::IDENTITY), frame, &|p| open || p.z > 0.0).len()
}

#[test]
fn a_place_is_seen_where_the_camera_shows_it() {
    let cam = cam();
    let eye = Eye { cam: &cam, size: SIZE };
    let p = Vec3::new(1.0, 2.0, 3.0);
    let seen = Sight::new(eye, Mat4::from_translation(p)).seen(Vec3::ZERO);
    assert!(seen.truncate().distance(eye.place_of(p).unwrap()) < 1e-2 && (seen.z - 7.0).abs() < 1e-3, "{seen}");
    assert!(Sight::new(eye, Mat4::IDENTITY).place(Vec3::Z * 20.0).is_none(), "behind the eye");
}
#[test]
fn a_box_takes_what_is_in_it() {
    let all = Area::frame(Vec2::ZERO, SIZE);
    assert_eq!([Element::Point, Element::Edge, Element::Face].map(|k| count(k, all, true)), [8, 12, 6]);
    assert_eq!(count(Element::Point, all, false), 4, "only what can be seen");
    let corner = around(Vec3::ONE, 5.0);
    assert_eq!([Element::Point, Element::Face].map(|k| count(k, corner, true)), [1, 0]);
    assert_eq!(count(Element::Edge, corner, true), 3);
    // An edge that only crosses the box, with both its points outside.
    assert_eq!(count(Element::Edge, around(Vec3::new(0.0, 1.0, 1.0), 5.0), true), 1);
}
#[test]
fn a_line_touches_a_box_or_not() {
    let frame = Area::frame(Vec2::ZERO, Vec2::splat(10.0));
    let touches = |a: [f32; 2], b: [f32; 2]| frame.touches(a.into(), b.into());
    assert!(touches([-5.0, 5.0], [15.0, 5.0]) && touches([2.0, 2.0], [3.0, 3.0]) && touches([-5.0, 5.0], [5.0, -5.0]));
    assert!(!touches([-5.0, 4.0], [4.0, -5.0]) && !touches([-5.0, 12.0], [15.0, 12.0]) && !touches([11.0, 11.0], [20.0, 20.0]));
}
#[test]
fn objects_are_taken_by_their_edges_or_their_origin() {
    let mut doc = Doc::default();
    let cube = doc.add_mesh("Cube", Shape::Cube { size: 2.0 }.mesh(), vec![], None, Place::default());
    let empty = doc.add("Empty", Kind::Empty, None, Place { at: [3.0, 0.0, 0.0], ..Default::default() });
    let work = Work::new(doc);
    let cam = cam();
    let doc = work.doc();
    let body = |id| doc.body(doc.mesh_of(id)?);
    let found = |frame| objects_in(work.state(), &[cube, empty], &body, Eye { cam: &cam, size: SIZE }, frame);
    assert_eq!(found(around(Vec3::X * 3.0, 5.0)), [empty]);
    assert_eq!(found(around(Vec3::new(0.0, 1.0, 1.0), 5.0)), [cube]);
    assert_eq!(found(Area::frame(Vec2::ZERO, SIZE)), [cube, empty]);
}
#[test]
fn a_brush_takes_what_it_passes() {
    let stroke = Area::Stroke { from: Vec2::ZERO, to: Vec2::new(10.0, 0.0), reach: 2.0 };
    assert!(stroke.holds(Vec2::new(5.0, 1.9)) && stroke.holds(Vec2::new(11.0, 0.0)) && !stroke.holds(Vec2::new(5.0, 2.1)));
    let touches = |a: [f32; 2], b: [f32; 2]| stroke.touches(a.into(), b.into());
    assert!(touches([5.0, -9.0], [5.0, 9.0]), "a line across it");
    assert!(touches([-5.0, 1.0], [20.0, 1.0]) && touches([5.0, 1.0], [5.0, 9.0]));
    assert!(!touches([-5.0, 3.0], [20.0, 3.0]) && !touches([13.0, -9.0], [13.0, 9.0]));
    let still = Area::Stroke { from: Vec2::ONE, to: Vec2::ONE, reach: 1.0 };
    assert!(still.holds(Vec2::new(1.5, 1.0)) && !still.holds(Vec2::new(3.0, 1.0)));
}
