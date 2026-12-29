use super::*;

fn canvases(ids: &[u32]) -> Links {
    let mut l = Links::default();
    for pair in ids.windows(2) {
        l.connect(End::Canvas(pair[0]), End::Canvas(pair[1])).unwrap();
    }
    l
}

#[test]
fn a_chain_is_read_from_its_first_page_whichever_is_asked() {
    let l = canvases(&[4, 2, 9]);
    for c in [4, 2, 9] {
        assert_eq!(l.chain(c), [4, 2, 9]);
    }
    assert_eq!(l.chain(7), [7], "a canvas on its own");
}

#[test]
fn a_page_has_one_page_before_and_one_after() {
    let mut l = canvases(&[1, 2, 3]);
    l.connect(End::Canvas(1), End::Canvas(3)).unwrap();
    assert_eq!((l.chain(1), l.chain(2)), (vec![1, 3], vec![2]));
}

#[test]
fn pages_never_go_round_in_a_circle() {
    let mut l = canvases(&[1, 2, 3]);
    let was = l.clone();
    assert!(l.connect(End::Canvas(3), End::Canvas(1)).is_err());
    assert!(l.connect(End::Canvas(2), End::Canvas(2)).is_err());
    assert_eq!(l, was);
}

#[test]
fn a_new_page_goes_in_between() {
    let mut l = canvases(&[1, 2]);
    l.insert(1, 5, Way::Out);
    l.insert(1, 6, Way::In);
    l.insert(2, 7, Way::In);
    assert_eq!(l.chain(5), [6, 1, 5, 7, 2]);
}

#[test]
fn deleting_a_canvas_joins_the_pages_beside_it() {
    let mut l = canvases(&[1, 2, 3]);
    let palette = l.add_node(Kind::Palette, [0, 0], 100);
    l.connect(End::Canvas(2), End::Node(palette)).unwrap();
    l.remove_canvas(2);
    assert_eq!(l.chain(1), [1, 3]);
    assert_eq!(l.inputs(palette).count(), 0);
}

#[test]
fn a_booklet_has_one_cover() {
    let mut l = canvases(&[1, 2, 3]);
    l.set_role(2, Role::Cover);
    l.set_role(1, Role::Cover);
    assert_eq!((l.role(1), l.role(2)), (Role::Cover, Role::Page));
}

#[test]
fn arrows_only_carry_what_the_node_takes() {
    let mut l = Links::default();
    let [palette, recolour, note, check] = [Kind::Palette, Kind::Recolour, Kind::Note, Kind::Check].map(|k| l.add_node(k, [0, 0], 100));
    assert!(l.connect(End::Canvas(1), End::Node(palette)).is_ok());
    assert!(l.connect(End::Canvas(2), End::Node(palette)).is_ok());
    assert_eq!(l.inputs(palette).count(), 2, "a palette takes many canvases");
    assert!(l.connect(End::Node(palette), End::Node(recolour)).is_ok());
    assert!(l.connect(End::Canvas(1), End::Node(recolour)).is_ok());
    assert!(l.connect(End::Canvas(2), End::Node(recolour)).is_ok());
    assert_eq!(l.inputs(recolour).collect::<Vec<_>>(), [End::Node(palette), End::Canvas(2)], "one picture and one palette");
    assert!(l.connect(End::Node(palette), End::Canvas(1)).is_err());
    assert!(l.connect(End::Node(palette), End::Node(check)).is_err());
    assert!(l.connect(End::Node(note), End::Node(recolour)).is_err());
}

/// Undo on one canvas leaves what was joined since on others.
#[test]
fn an_undo_step_holds_only_what_it_changed() {
    let before = canvases(&[1, 2]);
    let mut now = before.clone();
    now.insert(1, 5, Way::Out);
    now.set_role(5, Role::Double);
    let (undo, redo) = before.change(&now).unwrap();
    assert!(now.change(&now).is_none());
    let mut later = now.clone();
    later.connect(End::Canvas(8), End::Canvas(9)).unwrap();
    later.put(&undo, |_| true);
    assert_eq!((later.chain(1), later.chain(8), later.role(5)), (vec![1, 2], vec![8, 9], Role::Page));
    later.put(&redo, |_| true);
    assert_eq!((later.chain(1), later.role(5)), (vec![1, 5, 2], Role::Double));
}

#[test]
fn undo_brings_back_a_deleted_node_with_its_arrows() {
    let mut l = Links::default();
    let id = l.add_node(Kind::Palette, [3, 4], 100);
    l.connect(End::Canvas(1), End::Node(id)).unwrap();
    let was = l.clone();
    l.remove_node(id);
    let (undo, _) = was.change(&l).unwrap();
    l.put(&undo, |_| true);
    assert_eq!(l, was);
}

/// Undo on another canvas may bring a deleted node back: a new one must not have taken its number.
#[test]
fn a_node_never_gets_the_number_of_a_deleted_one() {
    let mut l = Links::default();
    let old = l.add_node(Kind::Palette, [0, 0], 100);
    let was = l.clone();
    l.remove_node(old);
    let (undo, _) = was.change(&l).unwrap();
    let new = l.add_node(Kind::Note, [0, 0], 100);
    l.put(&undo, |_| true);
    assert_eq!((l.node(old).unwrap().kind, l.node(new).unwrap().kind), (Kind::Palette, Kind::Note));
}

#[test]
fn a_saved_board_drops_what_is_not_there() {
    let mut l = canvases(&[1, 2, 3]);
    l.set_role(3, Role::BackCover);
    l.arrows.push(Arrow { from: End::Canvas(1), to: End::Node(44) });
    l.tidy(|id| id != 3);
    assert_eq!(l, canvases(&[1, 2]));
}
