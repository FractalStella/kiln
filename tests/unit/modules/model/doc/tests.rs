use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

pub(super) fn cube() -> Mesh {
    Shape::Cube { size: 1.0 }.mesh()
}
/// Two cubes in a folder, the second of them under the first.
pub(super) fn scene() -> (Doc, [Id; 3]) {
    let mut doc = Doc::default();
    let folder = doc.add("Van", Kind::Folder, None, Place::default());
    let body =
        doc.add_mesh("Body", cube(), vec![], Some(folder), Place { at: [1.0, 0.0, 0.0], turn: [0.0, 90.0, 0.0], ..Default::default() });
    let wheel = doc.add_mesh("Wheel", cube(), vec![], Some(body), Place { at: [0.0, 0.0, 2.0], ..Default::default() });
    (doc, [folder, body, wheel])
}
#[track_caller]
pub(super) fn same_place(a: Mat4, b: Mat4) {
    assert!(a.abs_diff_eq(b, 1e-4), "{a} is not {b}");
}

#[test]
fn a_place_comes_back_from_its_matrix() {
    let place = Place { at: [1.0, 2.0, 3.0], turn: [20.0, -75.0, 130.0], scale: [1.0, 2.0, 0.5] };
    let back = Place::from_matrix(place.matrix(), [0.0; 3]);
    same_place(back.matrix(), place.matrix());
    assert!(back.turn.iter().zip(place.turn).all(|(a, b)| (a - b).abs() < 1e-3), "{back:?}");
}
#[test]
fn new_things_get_a_free_name() {
    let mut doc = Doc::default();
    let names: Vec<String> = ["Cone", "Cone", "Cone 2", "Wall 9a"]
        .map(|n| doc.add(n, Kind::Empty, None, Place::default()))
        .map(|id| doc.object(id).unwrap().name.clone())
        .to_vec();
    assert_eq!(names, ["Cone", "Cone 2", "Cone 3", "Wall 9a"]);
    let (a, b) = (doc.add_material("Paint"), doc.add_material("Paint"));
    assert_ne!(a, b);
    assert_eq!(doc.materials[1].name, "Paint 2");
}
#[test]
fn removing_a_parent_leaves_its_children_where_they_stand() {
    let (mut doc, [folder, body, wheel]) = scene();
    let stood = doc.world(wheel);
    let gone = doc.mesh_of(body).unwrap();
    doc.remove(&[body]);
    assert_eq!(doc.object(wheel).unwrap().parent, Some(folder));
    same_place(doc.world(wheel), stood);
    assert!(doc.body(gone).is_none(), "nothing shows the mesh any more");
    let (mut doc, [folder, body, wheel]) = scene();
    doc.remove(&[body, folder]);
    assert_eq!(doc.object(wheel).unwrap().parent, None);
    same_place(doc.world(wheel), stood);
}
#[test]
fn a_linked_copy_shares_its_mesh_and_a_plain_one_does_not() {
    let (mut doc, [_, _, wheel]) = scene();
    let mesh = doc.mesh_of(wheel).unwrap();
    let linked = doc.duplicate(&[wheel], true)[0].1;
    let plain = doc.duplicate(&[wheel], false)[0].1;
    assert_eq!(doc.mesh_of(linked), Some(mesh));
    assert_ne!(doc.mesh_of(plain), Some(mesh));
    assert_eq!(doc.users(mesh).count(), 2);
    doc.unlink(linked);
    assert_eq!(doc.users(mesh).count(), 1);
    doc.unlink(wheel);
    assert_eq!(doc.mesh_of(wheel), Some(mesh), "it had the mesh for itself");
    let order: Vec<&str> = doc.objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(order, ["Van", "Body", "Wheel", "Wheel 3", "Wheel 2"]);
}
#[test]
fn copies_keep_to_each_other() {
    let (mut doc, [folder, body, wheel]) = scene();
    let other = doc.duplicate(&[wheel], true)[0].1;
    let made = doc.duplicate(&[body, wheel, other], false);
    let copy = |id: Id| made.iter().find(|m| m.0 == id).unwrap().1;
    assert_eq!(doc.object(copy(wheel)).unwrap().parent, Some(copy(body)));
    assert_eq!(doc.object(copy(body)).unwrap().parent, Some(folder));
    assert_eq!(doc.mesh_of(copy(wheel)), doc.mesh_of(copy(other)), "linked copies stay linked to each other");
    assert_ne!(doc.mesh_of(copy(wheel)), doc.mesh_of(wheel));
}
#[test]
fn a_changed_mesh_has_another_key() {
    let (mut doc, [_, body, _]) = scene();
    let before = doc.clone();
    let mesh = doc.mesh_of(body).unwrap();
    assert_eq!(doc, before);
    doc.body_mut(mesh).unwrap().mesh.points_mut()[0].x = 9.0;
    assert_ne!(doc, before);
    assert_ne!(before.body(mesh).unwrap().mesh.point(0).x, 9.0);
}
#[test]
fn numbers_never_run_out() {
    let mut doc = Doc { last: Id::MAX - 1, ..Default::default() };
    let ids = [0; 3].map(|_| doc.add("x", Kind::Empty, None, Place::default()));
    assert_eq!(ids, [Id::MAX, 0, 1]);
    doc.last = Id::MAX;
    assert_eq!(doc.add("x", Kind::Empty, None, Place::default()), 2);
}
