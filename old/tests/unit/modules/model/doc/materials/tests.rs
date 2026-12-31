use super::*;
use crate::{gfx::gfx3d::mesh::shapes::Shape, modules::model::doc::Place};

/// A cube with these materials, whose first three faces have one each.
fn scene() -> (Doc, Id, [Id; 3]) {
    let mut doc = Doc::default();
    let all = ["Red", "Green", "Blue"].map(|name| doc.add_material(name));
    let cube = doc.add_mesh("Cube", Shape::Cube { size: 1.0 }.mesh(), all.to_vec(), None, Place::default());
    let mesh = doc.mesh_of(cube).unwrap();
    doc.body_mut(mesh).unwrap().mesh.layer_mut(MATERIAL, "")[..3].copy_from_slice(&[0, 1, 2]);
    (doc, mesh, all)
}
/// The materials of the first three faces.
fn of_faces(doc: &Doc, mesh: Id) -> [Id; 3] {
    let body = doc.body(mesh).unwrap();
    let slots = body.mesh.layer(MATERIAL, "").unwrap();
    [0, 1, 2].map(|f| body.slots[slots[f] as usize])
}

#[test]
fn faces_keep_their_material_when_another_goes() {
    let (mut doc, mesh, [red, green, blue]) = scene();
    doc.remove_slot(mesh, 1);
    assert_eq!(of_faces(&doc, mesh), [red, red, blue]);
    doc.remove_slot(mesh, 0);
    assert_eq!(of_faces(&doc, mesh), [blue; 3]);
    doc.remove_slot(mesh, 7);
    assert_eq!((doc.materials.len(), doc.meshes_with(green), doc.meshes_with(blue)), (3, 0, 1));
}
#[test]
fn a_deleted_material_is_gone_from_every_mesh() {
    let (mut doc, mesh, [red, green, blue]) = scene();
    doc.body_mut(mesh).unwrap().slots.push(green);
    doc.delete_material(green);
    assert_eq!(doc.body(mesh).unwrap().slots, [red, blue]);
    assert_eq!(of_faces(&doc, mesh), [red, red, blue]);
    assert!(doc.material(green).is_none() && doc.material(blue).is_some());
    for m in [red, blue] {
        doc.delete_material(m);
    }
    assert!(doc.body(mesh).unwrap().slots.is_empty(), "back to no material");
}
