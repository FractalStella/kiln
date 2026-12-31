use super::{super::tests::*, *};
use crate::project::entries::{Entries, Loaded};
use glam::Vec3;

/// A cube with one level over it, on which one point stands out.
fn sculpted() -> (Body, Mesh) {
    let mut body = Body::new(cube(), vec![]);
    body.change_levels(|levels, mesh| levels.add_level(mesh)).unwrap();
    let mut mesh = body.sculpted();
    mesh.points_mut()[20] += Vec3::Y;
    body.set_sculpted(mesh.clone());
    (body, mesh)
}
fn is_near(a: &Mesh, b: &Mesh) -> bool {
    a.is_shaped_as(b) && a.points().iter().zip(b.points()).all(|(a, b)| a.distance(*b) < 1e-4)
}

#[test]
fn the_scene_keeps_the_simple_mesh() {
    let (body, mesh) = sculpted();
    assert!(body.mesh.is_shaped_as(&cube()) && body.is_detailed());
    assert!(is_near(&body.sculpted(), &mesh) && is_near(&body.levels().build(1), &mesh));
}
#[test]
fn without_levels_a_stroke_changes_the_mesh_itself() {
    let mut body = Body::new(cube(), vec![]);
    let mut mesh = body.sculpted();
    mesh.points_mut()[0] += Vec3::X;
    body.set_sculpted(mesh.clone());
    assert!(!body.is_detailed() && body.mesh.is_same(&mesh));
    body.change_levels(|_, mesh| Ok(mesh.clone())).unwrap();
    assert!(body.detail.is_none());
}
#[test]
fn detail_follows_the_simple_mesh_and_refuses_other_faces() {
    let (mut body, mesh) = sculpted();
    let aside = Mat4::from_translation(Vec3::X * 4.0);
    body.mesh = body.mesh.placed(aside);
    assert!(is_near(&body.sculpted(), &mesh.placed(aside)));
    body.place(Mat4::from_scale(Vec3::splat(2.0)));
    assert!(is_near(&body.sculpted(), &mesh.placed(Mat4::from_scale(Vec3::splat(2.0)) * aside)));

    let (mut doc, [_, object, _]) = scene();
    let id = doc.mesh_of(object).unwrap();
    *doc.body_mut(id).unwrap() = body;
    assert_eq!(doc.check_detail(), Ok(()));
    doc.body_mut(id).unwrap().mesh = mesh;
    assert_eq!(doc.check_detail(), Err(DETAILED));
}
#[test]
fn a_file_keeps_the_detail_with_its_mask() {
    let (mut doc, [_, object, _]) = scene();
    let id = doc.mesh_of(object).unwrap();
    let (mut body, mut mesh) = sculpted();
    mesh.layer_mut(MASK, "")[3] = 0.5;
    body.set_sculpted(mesh.clone());
    *doc.body_mut(id).unwrap() = body;
    let mut out = Entries::new();
    doc.save(&mut out);
    let file: std::collections::HashMap<_, _> = out.into_vec().into_iter().collect();
    let back = Doc::load(&Loaded(&file)).unwrap();
    let body = back.body(id).unwrap();
    assert!(is_near(&body.sculpted(), &mesh) && body.sculpted().layer(MASK, "").unwrap()[3] == 0.5);
}
#[test]
fn a_copy_shares_the_memory_of_its_detail() {
    let (body, _) = sculpted();
    assert_eq!(body.bytes_beside(Some(&body.clone())), 0);
    assert!(body.bytes_beside(None) > 0);
}
