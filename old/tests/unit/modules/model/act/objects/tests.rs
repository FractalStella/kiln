use super::*;
use crate::modules::model::{
    act::Action,
    doc::{Doc, work::Work},
};

const CUBE: Shape = Shape::Cube { size: 1.0 };
fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-4
}
fn cubes(places: &[Place]) -> (Work, Vec<Id>) {
    let mut doc = Doc::default();
    let ids: Vec<Id> = places.iter().map(|p| doc.add_mesh("Cube", CUBE.mesh(), vec![], None, *p)).collect();
    let mut work = Work::new(doc);
    work.change("Select", |s| ids.iter().for_each(|id| s.selection.click(*id, true)));
    (work, ids)
}
fn at(x: f32, y: f32, z: f32) -> Place {
    Place { at: [x, y, z], ..Default::default() }
}
fn run(work: &mut Work, tool: ObjectTool) -> Result<(), Refusal> {
    work.act(&Action::Object(tool))
}
fn box_of(work: &Work, id: Id) -> (Vec3, Vec3) {
    bounds(work.state(), id).unwrap()
}

#[test]
fn a_new_shape_stands_at_the_cursor_in_the_folder_that_is_open() {
    let mut work = Work::default();
    run(&mut work, ObjectTool::AddFolder).unwrap();
    let folder = work.doc().objects()[0].id;
    work.change("Select", |s| s.selection.click(folder, false));
    run(&mut work, ObjectTool::Add { shape: CUBE, at: Vec3::X }).unwrap();
    let cube = work.doc().objects()[1].clone();
    assert_eq!((cube.parent, cube.place.at), (Some(folder), [1.0, 0.0, 0.0]));
    assert_eq!(work.selection().active(), Some(cube.id));
    run(&mut work, ObjectTool::AddEmpty { at: Vec3::Y }).unwrap();
    assert_eq!(work.doc().objects()[2].parent, Some(folder));
}
#[test]
fn in_edit_mode_a_shape_becomes_part_of_the_mesh() {
    let (mut work, ids) = cubes(&[at(5.0, 0.0, 0.0)]);
    work.change("Mode", |s| s.set_mode(Mode::Edit));
    run(&mut work, ObjectTool::Add { shape: CUBE, at: Vec3::ZERO }).unwrap();
    assert_eq!(work.doc().objects().len(), 1);
    assert!(near(box_of(&work, ids[0]).0, Vec3::splat(-0.5)));
    assert_eq!(work.state().choice(work.state().edited().unwrap().1).unwrap().pieces().len(), 8);
}
#[test]
fn copies_are_selected_and_moved() {
    let (mut work, ids) = cubes(&[at(0.0, 0.0, 0.0), at(2.0, 0.0, 0.0)]);
    run(&mut work, ObjectTool::Duplicate { linked: true, by: Vec3::Z }).unwrap();
    assert_eq!(work.doc().objects().len(), 4);
    let copy = work.selection().active().unwrap();
    assert!(!ids.contains(&copy) && work.selection().objects().len() == 2);
    assert_eq!(work.doc().mesh_of(copy), work.doc().mesh_of(ids[1]), "the active one's copy is the active one");
    assert!(near(work.doc().world(copy).w_axis.truncate(), Vec3::new(2.0, 0.0, 1.0)));
    run(&mut work, ObjectTool::Unlink).unwrap();
    assert_ne!(work.doc().mesh_of(copy), work.doc().mesh_of(ids[1]));
}
#[test]
fn join_keeps_places_and_materials() {
    let (mut work, ids) = cubes(&[at(0.0, 0.0, 0.0), Place { scale: [2.0, 1.0, 1.0], ..at(3.0, 0.0, 0.0) }]);
    let [red, blue] = work.change("Materials", |s| {
        let materials = [s.doc.add_material("Red"), s.doc.add_material("Blue")];
        for (id, material) in ids.iter().zip(materials) {
            let mesh = s.doc.mesh_of(*id).unwrap();
            s.doc.body_mut(mesh).unwrap().slots = vec![material];
        }
        materials
    });
    run(&mut work, ObjectTool::Join).unwrap();
    assert_eq!(work.doc().objects().iter().map(|o| o.id).collect::<Vec<_>>(), [ids[1]]);
    let (low, high) = box_of(&work, ids[1]);
    assert!(near(low, Vec3::splat(-0.5)) && near(high, Vec3::new(4.0, 0.5, 0.5)));
    let body = work.doc().body(work.doc().mesh_of(ids[1]).unwrap()).unwrap();
    assert_eq!(body.slots, [blue, red]);
    let slots = body.mesh.layer(crate::gfx::gfx3d::mesh::layers::MATERIAL, "").unwrap();
    assert_eq!((slots[0], slots[11]), (0, 1));
    assert!(run(&mut work, ObjectTool::Join).is_err(), "one alone");
}
#[test]
fn moving_the_origin_moves_nothing_else() {
    let (mut work, ids) = cubes(&[Place { turn: [0.0, 30.0, 0.0], ..at(1.0, 2.0, 0.0) }]);
    let child = work.change("Child", |s| s.doc.add("Hook", Kind::Empty, Some(ids[0]), at(0.0, 1.0, 0.0)));
    let (before, hook) = (box_of(&work, ids[0]), work.doc().world(child).w_axis.truncate());
    for (to, place) in [
        (OriginTo::Bottom, Vec3::new(1.0, 1.5, 0.0)),
        (OriginTo::World, Vec3::ZERO),
        (OriginTo::Middle, Vec3::new(1.0, 2.0, 0.0)),
        (OriginTo::Cursor(Vec3::ONE), Vec3::ONE),
    ] {
        run(&mut work, ObjectTool::Origin(to)).unwrap();
        assert!(near(work.doc().world(ids[0]).w_axis.truncate(), place), "{to:?}");
        let after = box_of(&work, ids[0]);
        assert!(near(after.0, before.0) && near(after.1, before.1), "{to:?}");
        assert!(near(work.doc().world(child).w_axis.truncate(), hook), "{to:?}");
    }
}
#[test]
fn applying_turns_the_place_into_the_mesh() {
    let (mut work, ids) = cubes(&[Place { turn: [0.0, 45.0, 0.0], scale: [-2.0, 1.0, 1.0], ..at(1.0, 0.0, 0.0) }]);
    let before = box_of(&work, ids[0]);
    run(&mut work, ObjectTool::Apply { at: false, turn: true, scale: true }).unwrap();
    let place = work.doc().object(ids[0]).unwrap().place;
    assert!(near(place.scale.into(), Vec3::ONE) && near(place.turn.into(), Vec3::ZERO), "{place:?}");
    assert_eq!(place.at, [1.0, 0.0, 0.0]);
    let after = box_of(&work, ids[0]);
    assert!(near(after.0, before.0) && near(after.1, before.1));
    // Mirrored, the faces still look out.
    let mesh = &work.doc().body(work.doc().mesh_of(ids[0]).unwrap()).unwrap().mesh;
    assert!((0..6).all(|f| mesh.face_normal(f).dot(mesh.face_centre(f)) > 0.0));
    // What linked copies share can't change for one of them.
    run(&mut work, ObjectTool::Duplicate { linked: true, by: Vec3::X }).unwrap();
    assert!(run(&mut work, ObjectTool::Apply { at: true, turn: true, scale: true }).is_err());
}
#[test]
fn drop_and_align() {
    let (mut work, ids) = cubes(&[at(0.0, 3.0, 0.0), at(5.0, 1.0, 2.0)]);
    run(&mut work, ObjectTool::Align { axis: 0, side: Side::High }).unwrap();
    assert!(near(work.doc().world(ids[0]).w_axis.truncate(), Vec3::new(5.0, 3.0, 0.0)));
    run(&mut work, ObjectTool::Drop).unwrap();
    assert!(ids.iter().all(|id| box_of(&work, *id).0.y.abs() < 1e-5));
}
#[test]
fn parents() {
    let (mut work, ids) = cubes(&[at(0.0, 0.0, 0.0), at(5.0, 0.0, 0.0)]);
    run(&mut work, ObjectTool::Parent).unwrap();
    assert_eq!(work.doc().object(ids[0]).unwrap().parent, Some(ids[1]));
    assert!(near(work.doc().world(ids[0]).w_axis.truncate(), Vec3::ZERO));
    run(&mut work, ObjectTool::Unparent).unwrap();
    assert_eq!(work.doc().object(ids[0]).unwrap().parent, None);
    work.change("Select", |s| s.selection.set([]));
    assert_eq!(run(&mut work, ObjectTool::Parent), Err(NOTHING_SELECTED));
}
#[test]
fn every_shape_has_its_settings() {
    for mut shape in Shape::ALL {
        let expected = if shape == Shape::Point { 0 } else { 1 };
        assert!(shape_settings(&mut shape).len() >= expected, "{}", shape.label());
    }
}

#[test]
fn clearing_takes_back_only_what_is_asked() {
    let mut doc = Doc::default();
    let place = Place { at: [1.0, 2.0, 3.0], turn: [0.0, 45.0, 0.0], scale: [2.0; 3] };
    let id = doc.add("Thing", Kind::Empty, None, place);
    let mut work = Work::new(doc);
    work.change("Select", |s| s.selection.set([id]));
    run(&mut work, ObjectTool::Clear { at: false, turn: true, scale: false }).unwrap();
    assert_eq!(work.doc().object(id).unwrap().place, Place { turn: [0.0; 3], ..place });
}
#[test]
fn joining_keeps_a_part_without_a_material_plain() {
    let (mut work, ids) = cubes(&[at(0.0, 0.0, 0.0), at(3.0, 0.0, 0.0)]);
    let red = work.change("Material", |s| {
        let red = s.doc.add_material("Red");
        let mesh = s.doc.mesh_of(ids[1]).unwrap();
        s.doc.body_mut(mesh).unwrap().slots = vec![red];
        red
    });
    run(&mut work, ObjectTool::Join).unwrap();
    let body = work.doc().body(work.doc().mesh_of(ids[1]).unwrap()).unwrap();
    assert_eq!(body.slots, [red, crate::modules::model::doc::NO_MATERIAL]);
    let slots = body.mesh.layer(crate::gfx::gfx3d::mesh::layers::MATERIAL, "").unwrap();
    assert_eq!((slots[0], slots[11]), (0, 1));
}
#[test]
fn drop_goes_by_what_is_seen() {
    use crate::{
        gfx::gfx3d::mesh::modify::Row,
        modules::model::doc::steps::{Modifier, Step},
    };
    let (mut work, ids) = cubes(&[at(0.0, 3.0, 0.0)]);
    let row = Row::Line { sizes: [0.0, -1.0, 0.0], distance: [0.0; 3] };
    let twice = Modifier::Array { count: 2, row, about: None, merge: None };
    work.change("Modifier", |s| s.doc.object_mut(ids[0]).unwrap().steps = vec![Step::new(twice)]);
    run(&mut work, ObjectTool::Drop).unwrap();
    assert!(near(work.doc().world(ids[0]).w_axis.truncate(), Vec3::Y * 1.5), "the lower one stands on the ground");
}
