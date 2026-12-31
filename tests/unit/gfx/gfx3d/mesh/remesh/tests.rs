use super::*;
use crate::gfx::gfx3d::mesh::{
    layers::{MATERIAL, UV},
    shapes::Shape,
};
use glam::Mat4;

fn cube(size: f32) -> Mesh {
    Shape::Cube { size }.mesh()
}
fn volume(m: &Mesh) -> f32 {
    surface(m).triangles().iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum()
}
fn is_closed(m: &Mesh) -> bool {
    (0..m.edges().len() as u32).all(|e| !m.is_border(e))
}

#[test]
fn a_form_comes_back_even_closed_and_of_the_same_size() {
    let made = remesh(&cube(2.0), 2000).unwrap();
    assert_eq!(made.faults(), Vec::<String>::new());
    assert!((1600..2400).contains(&made.face_count()), "{}", made.face_count());
    assert!(is_closed(&made) && (0..made.face_count() as u32).all(|f| made.face(f).len() == 4));
    assert!((volume(&made) - 8.0).abs() < 0.3, "{}", volume(&made));
}
#[test]
fn an_inside_out_form_turns_right_side_out() {
    let inverted = cube(2.0).placed(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
    assert!((volume(&remesh(&inverted, 1500).unwrap()) - 8.0).abs() < 0.3);
}
#[test]
fn parts_that_run_into_each_other_become_one() {
    let (one, other) = (cube(2.0), cube(1.0));
    let both = Mesh::joined(&[(&one, Mat4::IDENTITY), (&other, Mat4::from_translation(Vec3::X))], |_, slot| slot);
    let made = remesh(&both, 3000).unwrap();
    assert!(is_closed(&made) && (volume(&made) - 8.5).abs() < 0.4, "{}", volume(&made));
    assert_eq!(made.linked([0]).len(), made.points().len());
}
#[test]
fn materials_come_along_and_uvs_go() {
    let mut mesh = cube(2.0);
    let top = (0..6).find(|f| mesh.face_normal(*f).y > 0.9).unwrap();
    mesh.layer_mut(MATERIAL, "")[top as usize] = 3;
    mesh.layer_mut(UV, "UVMap");
    let made = remesh(&mesh, 1000).unwrap();
    let slots = made.layer(MATERIAL, "").unwrap();
    for f in 0..made.face_count() as u32 {
        let at = made.face_centre(f);
        if at.y > 0.95 || at.y < 0.85 {
            assert_eq!(slots[f as usize] == 3, at.y > 0.95, "{at}");
        }
    }
    assert!(made.layers().iter().all(|l| l.role != Role::Uv));
}
#[test]
fn finer_levels_take_over_the_detail() {
    let mut detail = remesh(&cube(2.0), 6000).unwrap();
    detail.points_mut().iter_mut().for_each(|p| *p *= 1.0 + 0.05 * (p.x * 9.0).sin());
    let simple = remesh(&detail, 400).unwrap();
    let (levels, shown) = detail_of(&simple, &detail).unwrap();
    assert!(levels.top() >= 1 && shown.face_count() >= detail.face_count());
    let surface = surface(&detail);
    assert!(shown.points().iter().all(|p| surface.nearest(*p).unwrap().0.distance(*p) < 1e-3));
}
#[test]
fn a_sheet_has_no_inside() {
    assert_eq!(remesh(&Shape::Plane { size: 1.0 }.mesh(), 100).err(), Some(NOT_CLOSED));
    assert_eq!(remesh(&Mesh::default(), 100).err(), Some(NOT_CLOSED));
}
