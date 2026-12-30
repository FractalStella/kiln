use super::{super::tests::*, *};
use crate::gfx::gfx3d::mesh::edit::Delete;

fn chosen(c: &Choice) -> Vec<u32> {
    c.pieces().iter().copied().collect()
}
#[test]
fn a_second_click_with_shift_takes_the_active_piece_out() {
    let mut c = Choice::default();
    c.click(1, false);
    c.click(2, true);
    c.click(1, true);
    assert_eq!((chosen(&c), c.active()), (vec![1, 2], Some(1)), "the first click makes a chosen piece the active one");
    c.click(1, true);
    assert_eq!((chosen(&c), c.active()), (vec![2], None));
    c.click(5, false);
    assert_eq!(chosen(&c), [5]);
}
#[test]
fn a_box_adds_replaces_and_takes_away() {
    let mut c = Choice::new(Element::Face, [1, 2]);
    c.click(3, true);
    c.join([4], Join::Add);
    assert_eq!((chosen(&c), c.active()), (vec![1, 2, 3, 4], Some(3)));
    c.join([3, 9], Join::Remove);
    assert_eq!((chosen(&c), c.active()), (vec![1, 2, 4], None));
    c.join([7], Join::Replace);
    assert_eq!(chosen(&c), [7]);
}
#[test]
fn another_kind_covers_the_same_place() {
    let m = cube();
    let mut c = Choice::new(Element::Face, [0]);
    c.become_kind(Element::Point, &m);
    assert_eq!(chosen(&c), [2, 3, 6, 7]);
    c.become_kind(Element::Edge, &m);
    assert_eq!(c.pieces().len(), 4);
    c.become_kind(Element::Face, &m);
    assert_eq!(chosen(&c), [0]);
    c = Choice::new(Element::Point, [2, 3, 6]);
    c.become_kind(Element::Face, &m);
    assert!(c.is_empty(), "three of four points are no face");
}
#[test]
fn growing_and_shrinking_undo_each_other_inside_a_mesh() {
    let m = grid(5, 5);
    for (kind, start) in [(Element::Point, 14), (Element::Face, 12)] {
        let mut c = Choice::new(kind, [start]);
        c.grow(&m);
        assert_eq!(c.pieces().len(), 9, "{kind:?}");
        c.shrink(&m);
        assert_eq!(chosen(&c), [start], "{kind:?}");
    }
    let mut all = Choice::new(Element::Edge, []);
    all.all(&m);
    let whole = all.clone();
    all.shrink(&m);
    assert_eq!(all, whole, "the border of the mesh is not the edge of the choice");
    all.invert(&m);
    assert!(all.is_empty());
}
#[test]
fn linked_pieces_stop_at_a_gap() {
    let m = grid(3, 1);
    let two = m.delete(Delete::Faces, &[1]).mesh;
    let mut c = Choice::new(Element::Face, [0]);
    c.grow_linked(&two);
    assert_eq!(chosen(&c), [0]);
    let mut c = Choice::new(Element::Face, [0]);
    c.grow_linked(&m);
    assert_eq!(c.pieces().len(), 3);
}
#[test]
fn a_choice_follows_its_pieces_through_a_tool() {
    let m = grid(3, 1);
    let done = m.delete(Delete::Faces, &[0]);
    let mut c = Choice::new(Element::Face, [0, 1]);
    c.click(2, true);
    let after = c.follow(&m, &done);
    assert_eq!((chosen(&after), after.active()), (vec![0, 1], Some(1)));
    let shared = m.edge_between(1, 5).unwrap();
    let after = Choice::new(Element::Edge, [shared]).follow(&m, &done);
    let edge = done.mesh.edges()[chosen(&after)[0] as usize];
    assert_eq!((done.mesh.point(edge.0), done.mesh.point(edge.1)), (m.point(1), m.point(5)));
}
#[test]
fn pieces_that_are_gone_are_let_go() {
    let mut c = Choice::new(Element::Face, [0, 5, 6, 90]);
    c.click(7, true);
    c.fit(&cube());
    assert_eq!((chosen(&c), c.active()), (vec![0, 5], None));
}
