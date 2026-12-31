use super::{super::tests::*, *};
use crate::{
    gfx::gfx3d::mesh::choice::Join,
    modules::model::doc::{Kind, Place},
};

fn work() -> (Work, [Id; 3]) {
    let (doc, ids) = scene();
    (Work::new(doc), ids)
}
fn move_to(state: &mut State, id: Id, x: f32) {
    state.doc.object_mut(id).unwrap().place.at[0] = x;
}
fn x(work: &Work, id: Id) -> f32 {
    work.doc().object(id).unwrap().place.at[0]
}

#[test]
fn undo_brings_back_the_scene_and_what_was_selected() {
    let (mut w, [_, body, wheel]) = work();
    let start = w.revision();
    w.change("Select", |s| s.selection.click(wheel, false));
    assert_eq!(w.revision(), start, "selecting is no unsaved work");
    w.change("Move", |s| move_to(s, wheel, 5.0));
    assert_ne!(w.revision(), start);
    w.change("Delete", |s| s.doc.remove(&[wheel]));
    assert_eq!((w.selection().active(), w.selection().objects().len()), (None, 0));
    assert_eq!(w.next_step(false), Some("Delete"));
    assert!(w.step(false) && w.step(false));
    assert_eq!((w.revision(), w.selection().active()), (start, Some(wheel)), "the same scene has the same number");
    assert!(w.step(false) && !w.step(false));
    assert!(w.step(true) && w.step(true));
    assert_eq!(x(&w, wheel), 5.0);
    w.change("Nothing", |s| move_to(s, wheel, 5.0));
    assert_eq!(w.next_step(true), Some("Delete"), "no step, so redo is still there");
    w.change("Select", |s| s.selection.set([body, wheel]));
    assert_eq!((w.selection().active(), w.next_step(true)), (Some(wheel), None));
}
#[test]
fn a_drag_is_one_step_and_can_be_dropped() {
    let (mut w, [_, body, _]) = work();
    let start = w.revision();
    for i in 0..5u8 {
        let state = w.begin();
        assert_eq!(state.doc.object(body).unwrap().place.at[0], 1.0, "always from the start");
        move_to(state, body, f32::from(i));
    }
    w.cancel();
    assert_eq!((x(&w, body), w.revision(), w.next_step(false)), (1.0, start, None));
    move_to(w.begin(), body, 7.0);
    w.finish("Move");
    assert_eq!((x(&w, body), w.is_going_on()), (7.0, false));
    assert!(w.step(false) && !w.step(false));
    assert_eq!(x(&w, body), 1.0);
}
#[test]
fn the_last_action_can_be_made_again_in_another_way() {
    let (mut w, [_, body, _]) = work();
    assert_eq!(w.change_last("Move", |_| Err("never run")), Ok(()), "there is no last action");
    w.change("Move", |s| move_to(s, body, 2.0));
    w.change_last("Move", |s| Ok::<_, ()>(move_to(s, body, 1.0))).unwrap();
    assert_eq!((x(&w, body), w.next_step(false)), (1.0, Some("Move")), "still a step, though nothing is different");
    w.change_last("Move", |s| Ok::<_, ()>(move_to(s, body, 3.0))).unwrap();
    w.change_last("Slide", |s| Ok::<_, ()>(move_to(s, body, 3.0))).unwrap();
    assert_eq!(w.next_step(false), Some("Slide"), "another way can have another name");
    w.change_last("Move", |s| Ok::<_, ()>(move_to(s, body, 3.0))).unwrap();
    assert!(w.change_last("Move", |s| Err(move_to(s, body, 9.0))).is_err());
    assert_eq!((x(&w, body), w.next_step(false)), (3.0, Some("Move")), "after an error it is as it was");
    assert!(w.step(false) && !w.step(false));
    assert_eq!(x(&w, body), 1.0);
}
#[test]
fn only_a_mesh_can_be_edited() {
    let (mut w, [folder, body, _]) = work();
    assert!(!w.change("Edit", |s| s.set_mode(Mode::Edit)));
    w.change("Select", |s| s.selection.click(folder, false));
    assert!(!w.change("Edit", |s| s.set_mode(Mode::Edit)));
    w.change("Select", |s| s.selection.click(body, false));
    assert!(w.change("Edit", |s| s.set_mode(Mode::Edit)));
    let mesh = w.doc().mesh_of(body).unwrap();
    assert_eq!(w.state().edited(), Some((body, mesh)));
    w.change("Delete", |s| s.doc.remove(&[body]));
    assert_eq!(w.selection().mode(), Mode::Object);
}
#[test]
fn what_is_chosen_of_a_mesh_stays_until_the_next_time() {
    let (mut w, [_, body, wheel]) = work();
    let mesh = w.doc().mesh_of(body).unwrap();
    w.change("Edit", |s| {
        s.selection.click(body, false);
        s.set_element(Element::Face);
        s.set_mode(Mode::Edit)
    });
    w.change("Select", |s| {
        let mut choice = s.choice(mesh).unwrap().clone();
        choice.join([0], Join::Add);
        s.set_choice(mesh, choice);
    });
    w.change("Points", |s| s.set_element(Element::Point));
    assert_eq!(w.state().choice(mesh).unwrap().pieces().len(), 4);
    w.change("Other", |s| {
        s.set_mode(Mode::Object);
        s.selection.click(wheel, false);
        s.set_element(Element::Face);
        s.set_mode(Mode::Edit)
    });
    w.change("Back", |s| s.selection.click(body, false));
    let choice = w.state().choice(mesh).unwrap();
    assert_eq!((choice.kind(), choice.pieces().len()), (Element::Face, 1));
    w.change("Clear", |s| s.doc.body_mut(mesh).unwrap().mesh = Default::default());
    assert!(w.state().choice(mesh).unwrap().is_empty());
}
#[test]
fn a_step_counts_only_the_meshes_it_changed() {
    let (doc, [_, body, _]) = scene();
    let before = State { doc, ..Default::default() };
    let mut after = before.clone();
    let list = size_of_val(before.doc.objects());
    after.doc.object_mut(body).unwrap().place = Place::default();
    assert_eq!(after.bytes_beside(&before), list);
    let mesh = after.doc.mesh_of(body).unwrap();
    after.doc.body_mut(mesh).unwrap().mesh.points_mut()[0].x = 3.0;
    assert_eq!(after.bytes_beside(&before), list + 8 * 12);
    after.doc.add("New", Kind::Empty, None, Place::default());
    assert!(after.bytes_beside(&before) > list + 8 * 12);
}
#[test]
fn a_mesh_that_ends_as_it_began_is_no_change() {
    let (mut w, [_, body, _]) = work();
    let (start, mesh) = (w.revision(), w.doc().mesh_of(body).unwrap());
    let raise = |s: &mut State, by: f32| s.doc.body_mut(mesh).unwrap().mesh.points_mut().iter_mut().for_each(|p| p.y += by);
    raise(w.begin(), 1.0);
    raise(w.begin(), 0.0);
    w.finish("Move");
    assert_eq!((w.revision(), w.next_step(false)), (start, None));
    w.change("Move", |s| raise(s, 1.0));
    assert_eq!(w.next_step(false), Some("Move"));
}
#[test]
fn a_choice_always_fits_its_mesh() {
    let (mut w, [_, body, _]) = work();
    let mesh = w.doc().mesh_of(body).unwrap();
    w.change("Choose", |s| s.set_choice(mesh, Choice::new(Element::Point, [1, 5000])));
    assert_eq!(w.state().choice(mesh).unwrap().pieces().len(), 1, "in Object mode too");
}
#[test]
fn isolated_things_are_on_view_with_what_is_under_them() {
    let mut doc = Doc::default();
    let folder = doc.add("Folder", Kind::Folder, None, Place::default());
    let car = doc.add("Car", Kind::Empty, Some(folder), Place::default());
    let wheel = doc.add("Wheel", Kind::Empty, Some(car), Place::default());
    let tree = doc.add("Tree", Kind::Empty, None, Place::default());
    let mut work = Work::new(doc);
    assert!(!work.change("Isolate", State::turn_isolated), "nothing is selected");
    work.change("Select", |state| state.selection.set([car]));
    work.change("Isolate", State::turn_isolated);
    let shown = |work: &Work| [folder, car, wheel, tree].map(|id| work.state().is_shown(id));
    assert_eq!(shown(&work), [true, true, true, false]);
    let new = work.change("Add", |state| state.doc.add("New", Kind::Empty, None, Place::default()));
    assert!(work.state().is_shown(new), "a new thing shows");
    work.change("Delete", |state| state.doc.remove(&[folder, car, wheel, new]));
    assert!(work.state().is_shown(tree), "with nothing left on view everything shows");
    work.step(false);
    work.step(false);
    work.step(false);
    assert_eq!(shown(&work), [true; 4], "undo shows everything again");
}
#[test]
fn what_is_only_sculpted_is_a_step_too() {
    let (mut w, [_, body, _]) = work();
    let id = w.doc().mesh_of(body).unwrap();
    let mesh = |w: &Work| w.doc().body(id).unwrap().sculpted();
    let simple = mesh(&w);
    w.change("Add a level", |s| s.doc.body_mut(id).unwrap().change_levels(|levels, mesh| levels.add_level(mesh)).unwrap());
    let fine = mesh(&w);
    assert!(fine.face_count() > simple.face_count() && w.doc().body(id).unwrap().is_detailed());
    let mut stroked = fine.clone();
    stroked.points_mut()[10].y += 0.5;
    w.change("Draw", |s| s.doc.body_mut(id).unwrap().set_sculpted(stroked.clone()));
    assert!(mesh(&w).is_same(&stroked));
    assert!(w.step(false) && mesh(&w).is_same(&fine));
    assert!(w.step(false) && mesh(&w).is_same(&simple));
    assert!(w.step(true) && w.step(true) && mesh(&w).is_same(&stroked));
    let revision = w.revision();
    w.change("Draw", |s| s.doc.body_mut(id).unwrap().set_sculpted(stroked));
    assert_eq!(w.revision(), revision, "the same clay is no change");
}
