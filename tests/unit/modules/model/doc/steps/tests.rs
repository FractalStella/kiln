use super::*;
use crate::{
    gfx::gfx3d::mesh::{layers::MATERIAL, modify::BoolOp, shapes::Shape},
    modules::model::doc::Place,
};

fn at(x: f32) -> Place {
    Place { at: [x, 0.0, 0.0], ..Default::default() }
}
fn cube(doc: &mut Doc, name: &str, slots: Vec<Id>, x: f32) -> Id {
    doc.add_mesh(name, Shape::Cube { size: 1.0 }.mesh(), slots, None, at(x))
}
fn faces(doc: &Doc, id: Id, on: Stage) -> usize {
    doc.finished(id, on).unwrap().body.mesh.face_count()
}
fn cut(with: Id) -> Step {
    Step::new(Modifier::Boolean { op: BoolOp::Subtract, with: Some(with) })
}

#[test]
fn a_modifier_works_only_where_it_is_on() {
    let mut doc = Doc::default();
    let id = cube(&mut doc, "Cube", vec![], 0.0);
    let round = Step { in_edit: false, in_game: false, ..Step::new(Modifier::Subdivision { levels: 1 }) };
    doc.object_mut(id).unwrap().steps = vec![round];
    assert_eq!([Stage::Screen, Stage::Edit, Stage::Game].map(|on| faces(&doc, id, on)), [24, 6, 6]);
    assert_eq!(doc.body(doc.mesh_of(id).unwrap()).unwrap().mesh.face_count(), 6, "the mesh itself stays");
}
#[test]
fn a_cut_brings_the_material_of_the_cutter() {
    let mut doc = Doc::default();
    let (red, blue) = (doc.add_material("Red"), doc.add_material("Blue"));
    let (block, cutter) = (cube(&mut doc, "Block", vec![red], 0.0), cube(&mut doc, "Cutter", vec![blue], 0.5));
    doc.object_mut(cutter).unwrap().place.scale = [1.0, 0.5, 0.5];
    doc.object_mut(block).unwrap().steps = vec![cut(cutter)];
    let done = doc.finished(block, Stage::Screen).unwrap();
    assert!(done.troubles.is_empty());
    assert_eq!(done.body.slots, [red, blue]);
    assert_eq!(done.body.mesh.layer(MATERIAL, "").unwrap().iter().filter(|s| **s == 1).count(), 5, "the pocket is blue");
    let bare = cube(&mut doc, "Bare", vec![], 0.0);
    doc.object_mut(bare).unwrap().steps = vec![cut(cutter)];
    assert_eq!(doc.finished(bare, Stage::Screen).unwrap().body.slots, [super::super::NO_MATERIAL, blue]);
}
#[test]
fn a_circle_and_a_lost_object_are_told_and_the_rest_works() {
    let mut doc = Doc::default();
    let (a, b) = (cube(&mut doc, "A", vec![], 0.0), cube(&mut doc, "B", vec![], 0.5));
    doc.object_mut(a).unwrap().steps = vec![cut(b), Step::new(Modifier::Subdivision { levels: 1 })];
    assert!(doc.can_lend_to(b).next().is_none(), "A already waits for B");
    doc.object_mut(b).unwrap().steps = vec![cut(a)];
    assert!(doc.finished(a, Stage::Screen).is_some());
    doc.remove(&[b]);
    let done = doc.finished(a, Stage::Screen).unwrap();
    assert_eq!(done.troubles, [(0, Trouble::NoObject)]);
    assert_eq!(done.body.mesh.face_count(), 24);
}
#[test]
fn results_are_made_again_only_when_something_changed() {
    let mut doc = Doc::default();
    let (block, cutter) = (cube(&mut doc, "Block", vec![], 0.0), cube(&mut doc, "Cutter", vec![], 0.5));
    doc.object_mut(block).unwrap().steps = vec![cut(cutter)];
    let mut results = Results::default();
    let mut key = |doc: &Doc| {
        results.update(doc, None);
        results.of(block).unwrap().body.key()
    };
    let first = key(&doc);
    doc.object_mut(block).unwrap().name = "Other".into();
    assert_eq!(key(&doc), first);
    doc.object_mut(cutter).unwrap().place.at[0] = 0.6;
    let moved = key(&doc);
    assert_ne!(moved, first);
    doc.object_mut(cutter).unwrap().steps.push(Step::new(Modifier::Subdivision { levels: 1 }));
    assert_ne!(key(&doc), moved, "what the cutter looks like counts too");
}
#[test]
fn applying_changes_the_mesh_for_good_but_not_that_of_a_linked_copy() {
    let mut doc = Doc::default();
    let id = cube(&mut doc, "Cube", vec![], 0.0);
    let copy = doc.duplicate(&[id], true)[0].1;
    doc.object_mut(id).unwrap().steps = vec![Step::new(Modifier::Subdivision { levels: 1 }), cut(999)];
    assert_eq!(doc.apply_step(id, 1), Err(Trouble::NoObject));
    doc.apply_step(id, 0).unwrap();
    let count = |id| doc.body(doc.mesh_of(id).unwrap()).unwrap().mesh.face_count();
    assert_eq!((count(id), count(copy), doc.object(id).unwrap().steps.len()), (24, 6, 1));
}
#[test]
fn a_copy_with_its_cutter_is_cut_by_the_copy_of_it() {
    let mut doc = Doc::default();
    let (block, cutter) = (cube(&mut doc, "Block", vec![], 0.0), cube(&mut doc, "Cutter", vec![], 0.5));
    doc.object_mut(block).unwrap().steps = vec![cut(cutter)];
    let made = doc.duplicate(&[block, cutter], false);
    let copy = |id| made.iter().find(|m| m.0 == id).unwrap().1;
    assert_eq!(doc.object(copy(block)).unwrap().steps[0].what.other(), Some(copy(cutter)));
    let alone = doc.duplicate(&[block], false)[0].1;
    assert_eq!(doc.object(alone).unwrap().steps[0].what.other(), Some(cutter));
}
#[test]
fn a_warning_stays_with_its_modifier() {
    let mut doc = Doc::default();
    let id = cube(&mut doc, "Cube", vec![], 0.0);
    let off = Step { on_screen: false, ..Step::new(Modifier::Triangulate) };
    doc.object_mut(id).unwrap().steps = vec![off, cut(999)];
    let mut results = Results::default();
    let mut place = |doc: &Doc| {
        results.update(doc, None);
        results.of(id).unwrap().troubles[0].0
    };
    assert_eq!(place(&doc), 1);
    doc.object_mut(id).unwrap().steps.remove(0);
    assert_eq!(place(&doc), 0);
}
#[test]
fn another_scene_with_the_same_numbers_has_its_own_results() {
    let scene = |x| {
        let mut doc = Doc::default();
        let id = cube(&mut doc, "Cube", vec![], x);
        doc.object_mut(id).unwrap().steps = vec![Step::new(Modifier::Subdivision { levels: 1 + x as u32 })];
        (doc, id)
    };
    let ((first, id), (second, same)) = (scene(0.0), scene(1.0));
    assert_eq!(id, same);
    let mut results = Results::default();
    let mut faces = |doc: &Doc| {
        results.update(doc, None);
        results.of(id).unwrap().body.mesh.face_count()
    };
    assert_eq!((faces(&first), faces(&second)), (24, 96));
}
