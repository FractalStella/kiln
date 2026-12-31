use super::{super::tests::*, *};
use glam::Vec3;

fn order(doc: &Doc) -> Vec<Id> {
    doc.objects().iter().map(|o| o.id).collect()
}
#[test]
fn places_add_up_from_parent_to_child() {
    let (doc, [folder, body, wheel]) = scene();
    let at = doc.world(wheel).transform_point3(Vec3::ZERO);
    assert!((at - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-5, "two metres along the turned Z, one from the parent: {at}");
    let worlds = doc.worlds();
    for (i, id) in [folder, body, wheel].into_iter().enumerate() {
        same_place(worlds[i], doc.world(id));
    }
    assert_eq!(doc.branch(folder), [folder, body, wheel]);
}
#[test]
fn worlds_does_not_mind_the_order() {
    let (mut doc, [folder, body, wheel]) = scene();
    doc.objects.reverse();
    let worlds = doc.worlds();
    for (i, id) in [wheel, body, folder].into_iter().enumerate() {
        same_place(worlds[i], doc.world(id));
    }
}
#[test]
fn a_new_parent_leaves_a_thing_where_it_stands() {
    let (mut doc, [folder, body, wheel]) = scene();
    let stood = doc.world(wheel);
    assert!(doc.put_under(&[wheel], None, Some(folder)));
    assert_eq!(order(&doc), [wheel, folder, body]);
    same_place(doc.world(wheel), stood);
    assert!(doc.put_under(&[wheel], Some(body), None));
    same_place(doc.world(wheel), stood);
}
#[test]
fn nothing_goes_under_itself() {
    let (mut doc, [folder, body, wheel]) = scene();
    let before = doc.clone();
    assert!(!doc.put_under(&[folder], Some(wheel), None));
    assert!(!doc.put_under(&[body], Some(body), None));
    assert_eq!(doc, before);
}
#[test]
fn moving_a_branch_keeps_it_together() {
    let (mut doc, [_, body, wheel]) = scene();
    let other = doc.add("Other", Kind::Folder, None, Place::default());
    assert!(doc.put_under(&[wheel, body], Some(other), None));
    assert_eq!(doc.object(body).unwrap().parent, Some(other));
    assert_eq!(doc.object(wheel).unwrap().parent, Some(body));
}
#[test]
fn things_go_before_the_one_they_are_dropped_on() {
    let mut doc = Doc::default();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|n| doc.add(n, Kind::Empty, None, Place::default()));
    doc.put_under(&[a], None, Some(d));
    assert_eq!(order(&doc), [b, c, a, d]);
    doc.put_under(&[c, a], None, Some(a));
    assert_eq!(order(&doc), [b, c, a, d], "before one that moves itself");
    doc.put_under(&[b], None, None);
    assert_eq!(order(&doc), [c, a, d, b]);
}
#[test]
fn hiding_and_locking_reach_what_is_under() {
    let (mut doc, [folder, body, wheel]) = scene();
    assert!(doc.is_shown(wheel) && !doc.is_locked(wheel));
    doc.object_mut(folder).unwrap().hidden = true;
    doc.object_mut(body).unwrap().locked = true;
    assert!(!doc.is_shown(wheel) && doc.is_locked(wheel) && !doc.is_locked(folder));
}
#[test]
fn a_flat_parent_does_not_make_nonsense() {
    let (mut doc, [_, body, wheel]) = scene();
    doc.object_mut(body).unwrap().place.scale = [0.0, 1.0, 1.0];
    let place = doc.object(wheel).unwrap().place;
    doc.set_world(wheel, Mat4::IDENTITY);
    assert_eq!(doc.object(wheel).unwrap().place, place);
}
#[test]
fn something_flat_can_move_and_stays_a_number() {
    let mut doc = Doc::default();
    let parent = doc.add("Parent", Kind::Empty, None, Place::default());
    let flat = Place { turn: [0.0, 30.0, 0.0], scale: [1.0, 0.0, 1.0], ..Default::default() };
    let id = doc.add("Flat", Kind::Empty, None, flat);
    doc.put_under(&[id], Some(parent), None);
    assert_eq!(doc.object(id).unwrap().place.turn, flat.turn);
    doc.remove(&[parent]);
    let place = doc.object(id).unwrap().place;
    assert!(place.is_finite() && place.turn == flat.turn && place.scale[1] == 0.0, "{place:?}");
}
#[test]
fn what_is_in_a_folder_stays_where_it_stands() {
    let (mut doc, [folder, body, wheel]) = scene();
    let inner = doc.add("Inner", Kind::Folder, Some(folder), Place::default());
    doc.put_under(&[body], Some(inner), None);
    let stood = [body, wheel].map(|id| doc.world(id));
    let post = doc.add("Post", Kind::Empty, None, Place { at: [5.0, 1.0, 0.0], turn: [0.0, 40.0, 0.0], ..Default::default() });
    doc.put_under(&[folder], Some(post), None);
    same_place(doc.world(body), stood[0]);
    same_place(doc.world(wheel), stood[1]);
    doc.remove(&[post]);
    assert_eq!(doc.object(folder).unwrap().parent, None);
    same_place(doc.world(wheel), stood[1]);
}
