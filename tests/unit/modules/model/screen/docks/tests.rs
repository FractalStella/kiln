use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

#[test]
fn a_dragged_row_takes_the_others_along_only_when_it_is_selected() {
    let chosen = BTreeSet::from([2, 5]);
    assert_eq!(dragged_with(5, &chosen), [2, 5]);
    assert_eq!(dragged_with(3, &chosen), [3]);
}
#[test]
fn a_mesh_is_shared_when_two_objects_have_it() {
    let mut doc = Doc::default();
    let mut add = |name: &str| doc.add_mesh(name, Shape::Cube { size: 1.0 }.mesh(), vec![], None, Place::default());
    let (one, _alone) = (add("One"), add("Alone"));
    assert!(shared(&doc).is_empty());
    doc.duplicate(&[one], true);
    assert_eq!(shared(&doc), HashSet::from([doc.mesh_of(one).unwrap()]));
}
