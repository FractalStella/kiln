use super::*;
use crate::gfx::gfx3d::mesh::tests::{grid, set};

#[test]
fn an_edge_goes_with_its_last_face() {
    let mut m = grid(2, 1);
    m.hide(&Choice::new(Element::Face, [0]), false);
    let shared = m.edge_between(1, 4).unwrap();
    let outer = m.edge_between(0, 3).unwrap();
    assert!(m.is_hidden(Element::Edge, outer) && !m.is_hidden(Element::Edge, shared));
    assert!(m.is_hidden(Element::Point, 0) && !m.is_hidden(Element::Point, 1));
    assert_eq!(m.reveal(Element::Point), [0, 3]);
    assert!(m.hidden_faces().is_none());
}
#[test]
fn a_point_takes_its_faces_along_and_others_leaves_only_the_chosen() {
    let mut m = grid(3, 1);
    m.hide(&Choice::new(Element::Point, [0]), false);
    assert_eq!(m.hidden_faces().unwrap(), [true, false, false]);
    m.reveal(Element::Face);
    m.hide(&Choice::new(Element::Face, [1]), true);
    assert_eq!(m.hidden_faces().unwrap(), [true, false, true]);
}
#[test]
fn what_is_hidden_can_not_stay_chosen() {
    let mut m = grid(2, 1);
    let mut choice = Choice::new(Element::Face, [0, 1]);
    m.hide(&Choice::new(Element::Face, [0]), false);
    assert!(!choice.fits(&m));
    choice.fit(&m);
    assert_eq!(choice.pieces(), &set([1]));
}
#[test]
fn a_tool_leaves_hidden_faces_hidden() {
    let mut m = grid(2, 1);
    m.hide(&Choice::new(Element::Face, [0]), false);
    let made = m.extrude_faces(&set([1]), crate::gfx::gfx3d::mesh::edit::lift::Together::Region);
    let new = &made.done.mesh;
    assert_eq!(new.hidden_faces().unwrap().iter().filter(|h| **h).count(), 1);
    assert!(new.hidden_faces().unwrap()[made.done.faces[0].unwrap() as usize]);
}
