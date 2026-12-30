use super::{mesh::MeshTool, objects::ObjectTool, *};
use crate::{
    gfx::gfx3d::mesh::{
        choice::{Choice, Element},
        shapes::Shape,
    },
    modules::model::doc::{Doc, Place, work::Mode},
};

/// A cube of one metre around the origin, moved up to stand at Y 1 and twice as wide, with these faces chosen.
pub(super) fn cube_in_edit(faces: impl IntoIterator<Item = u32>) -> Work {
    let mut doc = Doc::default();
    let place = Place { at: [0.0, 1.0, 0.0], scale: [2.0, 1.0, 1.0], ..Default::default() };
    let id = doc.add_mesh("Box", Shape::Cube { size: 1.0 }.mesh(), vec![], None, place);
    let mut work = Work::new(doc);
    work.change("Select", |s| {
        s.selection.click(id, false);
        s.set_element(Element::Face);
        assert!(s.set_mode(Mode::Edit));
        s.set_choice(s.edited().unwrap().1, Choice::new(Element::Face, faces));
    });
    work
}

#[test]
fn an_action_is_one_step_and_can_be_done_again_in_another_way() {
    let mut work = Work::default();
    let mut add = Action::Object(ObjectTool::Add { shape: Shape::Cube { size: 1.0 }, at: Vec3::ZERO });
    work.act(&add).unwrap();
    assert_eq!((work.doc().objects().len(), work.next_step(false)), (1, Some("Cube")));
    for setting in add.settings() {
        if let Setting::Length("Size", size, _) = setting {
            *size = 3.0;
        }
    }
    work.act_again(&add).unwrap();
    let mesh = work.doc().mesh_of(work.doc().objects()[0].id).unwrap();
    assert_eq!(work.doc().body(mesh).unwrap().mesh.bounds().map(|b| b.1 - b.0), Some(Vec3::splat(3.0)));
    assert!(work.step(false) && !work.step(false), "still one step");
}
#[test]
fn a_refusal_leaves_everything_as_it_was() {
    let mut work = cube_in_edit([]);
    let before = work.revision();
    assert!(work.act(&Action::Mesh(MeshTool::Fill)).is_err());
    assert_eq!((work.revision(), work.is_going_on()), (before, false));
    // Tried out over several frames: the last try counts.
    let mut work = cube_in_edit([0]);
    let lift = |y| Action::Mesh(MeshTool::Extrude { by: Vec3::Y * y, each: false });
    work.try_out(&lift(1.0)).unwrap();
    work.try_out(&lift(2.0)).unwrap();
    work.finish("Extrude");
    let faces = |work: &Work| work.doc().body(work.state().edited().unwrap().1).unwrap().mesh.face_count();
    assert_eq!(faces(&work), 10);
    assert!(work.act_again(&Action::Mesh(MeshTool::Fill)).is_err());
    assert_eq!(faces(&work), 10, "a refused change leaves the last action alone");
}
#[test]
fn an_action_with_settings_is_a_step_even_when_it_does_nothing() {
    let mut work = cube_in_edit(0..6);
    work.act(&Action::Mesh(MeshTool::MergeNear { distance: 0.001 })).unwrap();
    assert_eq!(work.next_step(false), Some("Merge by distance"), "a larger distance can still be tried");
}
#[test]
fn a_setting_can_change_the_name_of_the_step() {
    let mut work = cube_in_edit([]);
    work.change("Mode", |s| s.set_mode(Mode::Object));
    let copy = |linked| Action::Object(ObjectTool::Duplicate { linked, by: Vec3::X });
    work.act(&copy(false)).unwrap();
    work.act_again(&copy(true)).unwrap();
    assert_eq!(work.next_step(false), Some(copy(true).label()));
}
