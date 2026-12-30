use super::*;
use crate::{
    gfx::gfx3d::mesh::shapes::Shape,
    modules::model::doc::{Doc, Kind, Place},
};

fn with(doc: Doc) -> State {
    let mut state = State::default();
    state.doc = doc;
    state
}
fn cube_with(kind: Element, pieces: &[u32]) -> State {
    let mut state = State::default();
    let id = state.doc.add_mesh("Cube", Shape::Cube { size: 1.0 }.mesh(), vec![], None, Place::default());
    state.selection.click(id, false);
    state.set_mode(Mode::Edit);
    state.set_element(kind);
    let mesh = state.doc.mesh_of(id).unwrap();
    state.set_choice(mesh, Choice::new(kind, pieces.iter().copied()));
    state
}
fn chosen(state: &State) -> usize {
    state.choice(state.edited().unwrap().1).unwrap().pieces().len()
}
fn after(kind: Element, pieces: &[u32], what: Pick) -> usize {
    let mut state = cube_with(kind, pieces);
    select(&mut state, what);
    chosen(&state)
}

#[test]
fn pieces_of_a_mesh() {
    assert_eq!(after(Element::Face, &[], Pick::All), 6);
    assert_eq!(after(Element::Edge, &[1, 2], Pick::Nothing), 0);
    assert_eq!(after(Element::Point, &[0], Pick::Invert), 7);
    assert_eq!(after(Element::Point, &[0], Pick::Linked), 8);
    // On a cube the row of edges side by side goes once around.
    assert_eq!(after(Element::Edge, &[0], Pick::Rings), 4);
}

#[test]
fn faces_go_along_the_ring_of_an_edge() {
    let mut state = cube_with(Element::Face, &[]);
    choose(&mut state, |choice, mesh| run_along(choice, mesh, 0, false, Join::Replace));
    assert_eq!(chosen(&state), 4);
}

#[test]
fn hidden_and_locked_objects_are_left_out() {
    let mut doc = Doc::default();
    let ids: Vec<Id> = (0..4).map(|_| doc.add("Thing", Kind::Empty, None, Place::default())).collect();
    doc.object_mut(ids[1]).unwrap().hidden = true;
    doc.object_mut(ids[2]).unwrap().locked = true;
    let mut state = with(doc);
    select(&mut state, Pick::All);
    assert!(state.selection.objects().iter().eq([&ids[0], &ids[3]]));
    state.selection.set([ids[0]]);
    select(&mut state, Pick::Invert);
    assert!(state.selection.objects().iter().eq([&ids[3]]));
}

#[test]
fn objects_go_down_the_tree_and_back() {
    let mut doc = Doc::default();
    let top = doc.add("Top", Kind::Empty, None, Place::default());
    let mid = doc.add("Middle", Kind::Empty, Some(top), Place::default());
    let low = doc.add("Low", Kind::Empty, Some(mid), Place::default());
    let mut state = with(doc);
    let count = |s: &State| s.selection.objects().len();
    state.selection.set([top]);
    select(&mut state, Pick::More);
    assert_eq!(count(&state), 2);
    select(&mut state, Pick::Less);
    assert!(state.selection.objects().iter().eq([&mid]));
    select(&mut state, Pick::Linked);
    assert!(state.selection.objects().iter().eq([&mid, &low]));
}
#[test]
fn a_way_runs_from_the_last_piece_to_the_next() {
    let mut state = cube_with(Element::Point, &[]);
    let mesh = state.edited().unwrap().1;
    let points = state.doc.body(mesh).unwrap().mesh.points().to_vec();
    let far = (0..8).max_by(|a: &usize, b| points[*a].distance(points[0]).total_cmp(&points[*b].distance(points[0]))).unwrap() as u32;
    choose(&mut state, |choice, mesh| run_to(choice, mesh, 0));
    assert_eq!(chosen(&state), 1, "with nothing chosen it is a click");
    choose(&mut state, |choice, mesh| run_to(choice, mesh, far));
    assert_eq!(chosen(&state), 4, "three edges to the opposite corner");
    assert_eq!(state.choice(mesh).unwrap().active(), Some(far));
}
