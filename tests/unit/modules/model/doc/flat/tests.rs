use super::*;
use crate::{
    gfx::gfx3d::mesh::shapes::Shape,
    modules::model::doc::{Place, work::Mode},
};

/// A cube in Edit mode, worked on by `element`, with one of them chosen.
fn cube(element: Element) -> (State, Id) {
    let mut state = State::default();
    let id = state.doc.add_mesh("Cube", Shape::Cube { size: 1.0 }.mesh(), vec![], None, Place::default());
    state.selection.click(id, false);
    state.set_element(element);
    assert!(state.set_mode(Mode::Edit));
    let mesh = state.edited().unwrap().1;
    state.set_choice(mesh, Choice::new(element, [0]));
    (state, mesh)
}

#[test]
fn a_choice_in_the_3d_view_is_corners_in_the_flat_one() {
    // A corner of a cube is in three faces, and an edge has two ends in two faces.
    for (element, count) in [(Element::Point, 3), (Element::Edge, 4), (Element::Face, 4)] {
        let (state, mesh) = cube(element);
        assert_eq!(state.uv_corners(mesh).len(), count, "{element:?}");
    }
}
#[test]
fn corners_of_hidden_faces_are_not_chosen() {
    let (mut state, mesh) = cube(Element::Point);
    let all = state.uv_corners(mesh);
    let body = state.doc.body_mut(mesh).unwrap();
    let face = body.mesh.topology().corner_face[*all.first().unwrap() as usize];
    body.mesh.hide(&Choice::new(Element::Face, [face]), false);
    assert_eq!(state.uv_corners(mesh).len(), 2);
}
#[test]
fn the_flat_view_can_have_a_selection_of_its_own_until_the_mesh_changes() {
    let (mut state, mesh) = cube(Element::Face);
    state.set_uv_apart(true);
    state.set_choice(mesh, Choice::new(Element::Face, []));
    assert_eq!(state.uv_corners(mesh).len(), 4, "it starts as what was chosen");
    state.set_uv_corners(mesh, BTreeSet::from([5]));
    let doc = state.doc.clone();
    state.selection.flat.settle(&doc);
    assert_eq!(state.uv_corners(mesh), BTreeSet::from([5]));
    state.doc.body_mut(mesh).unwrap().mesh = Shape::Plane { size: 1.0 }.mesh();
    let doc = state.doc.clone();
    state.selection.flat.settle(&doc);
    assert!(state.uv_corners(mesh).is_empty());
}
#[test]
fn the_first_map_is_worked_on_until_another_one_is_picked() {
    let (mut state, mesh) = cube(Element::Face);
    let body = state.doc.body_mut(mesh).unwrap();
    body.mesh.set_uv_places("Light", &[]);
    assert_eq!(state.uv_map(mesh), "UVMap");
    state.set_uv_map(mesh, "Light");
    assert_eq!(state.uv_map(mesh), "Light");
    state.doc.body_mut(mesh).unwrap().mesh.remove_layer(Role::Uv, "Light");
    let doc = state.doc.clone();
    state.selection.flat.settle(&doc);
    assert_eq!(state.uv_map(mesh), "UVMap");
}
