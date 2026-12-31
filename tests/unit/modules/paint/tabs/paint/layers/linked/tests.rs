use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];

/// A picture `w` wide and 4 high, red with its last column blue.
fn picture(w: usize) -> Vec<u8> {
    (0..4 * w).flat_map(|i| if i % w == w - 1 { BLUE } else { RED }).collect()
}
fn at(px: &[u8], x: usize, y: usize) -> [u8; 4] {
    px[(y * 8 + x) * 4..][..4].try_into().unwrap()
}
fn linked(size: (i32, i32)) -> Linked {
    Linked::new(End::Canvas(1), Dot::Main, size, (8, 8))
}

#[test]
fn a_picture_lies_in_the_middle_and_is_cut_at_the_edge() {
    let mut l = linked((4, 4));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    assert_eq!([(1, 2), (2, 2), (5, 5), (6, 5)].map(|(x, y)| at(&px, x, y)), [CLEAR, RED, BLUE, CLEAR]);
    l.place(|(x, y)| (x - 4.0, y));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    assert_eq!([(0, 2), (1, 2), (2, 2)].map(|(x, y)| at(&px, x, y)), [RED, BLUE, CLEAR]);
    l.place(|(x, y)| (x - 40.0, y));
    assert!(l.picture(&picture(4), (4, 4), (8, 8)).iter().all(|v| *v == 0), "off the canvas there is nothing");
    // Beside it, with rows that are still level with the canvas.
    let mut beside = linked((4, 4));
    for by in [-60.0, 120.0] {
        beside.place(|(x, y)| (x + by, y + 3.0));
        assert!(beside.picture(&picture(4), (4, 4), (8, 8)).iter().all(|v| *v == 0));
    }
}

/// A canvas that is cropped or made larger does not stretch what others show of it.
#[test]
fn a_picture_of_another_size_keeps_its_scale() {
    let l = linked((4, 4));
    let px = l.picture(&picture(6), (6, 4), (8, 8));
    assert_eq!([(2, 2), (6, 2), (7, 2)].map(|(x, y)| at(&px, x, y)), [RED, RED, BLUE]);
}

#[test]
fn a_turned_picture_is_turned() {
    let mut l = linked((4, 4));
    l.smooth = false;
    // Left to right becomes top to bottom.
    l.place(|(x, y)| (8.0 - y, x));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    assert_eq!([(3, 2), (3, 5)].map(|(x, y)| at(&px, x, y)), [RED, BLUE]);
}

#[test]
fn moving_is_one_step_and_a_file_keeps_the_wire() {
    let (mut s, mut b) = Stack::with_background(8, 8, vec![255; 8 * 8 * 4]);
    s.resync();
    let l = linked((4, 4));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    s.add_linked(&mut b, l.clone(), "Boat", px);
    let before = s.steps().0.len();
    assert_eq!(before, 1, "the layer and its wire are one step");
    s.place_linked(&mut b, |l| l.place(|(x, y)| (x + 1.0, y)));
    assert_eq!(s.steps().0.len(), before + 1);
    let moved = s.linked_here().unwrap().clone();
    assert_ne!(moved, l);
    let saved: Linked = serde_json::from_value(serde_json::to_value(&moved).unwrap()).unwrap();
    assert_eq!(saved, moved);
    s.undo(&mut b);
    assert_eq!(s.linked_here(), Some(&l));
}

#[test]
fn a_guide_is_seen_and_does_not_leave_the_canvas() {
    let (mut s, mut b) = Stack::with_background(8, 8, vec![255; 8 * 8 * 4]);
    s.resync();
    let l = linked((4, 4));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    s.add_linked(&mut b, l, "Sketch", px);
    s.turn_guide();
    assert_eq!(s.seen(&b, 2, 2), RED);
    assert!(s.flat(&b).iter().all(|v| *v == 255));
    s.undo(&mut b);
    assert!(!s.has_guides(), "undo goes back over it alone");
    s.redo(&mut b);
    s.let_go(s.active);
    assert!(s.flat(&b).iter().all(|v| *v == 255), "nor without its wire");
}

#[test]
fn an_unplugged_layer_goes_even_when_it_is_the_only_one() {
    let (mut s, mut b) = Stack::with_background(8, 8, vec![255; 8 * 8 * 4]);
    s.resync();
    let l = linked((4, 4));
    let px = l.picture(&picture(4), (4, 4), (8, 8));
    s.add_linked(&mut b, l, "Boat", px);
    let boat = s.list[s.active].uid;
    let others: Vec<u32> = s.list.iter().map(|l| l.uid).filter(|uid| *uid != boat).collect();
    let steps = s.steps().0.len();
    s.unplug(&mut b, boat);
    let left: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    assert_eq!((left, s.steps().0.len()), (others.clone(), steps + 1));
    s.undo(&mut b);
    assert!(s.list.iter().any(|l| l.uid == boat && l.linked.is_some()), "one step brings back both");
    s.remove_many(&mut b, &others);
    s.track(true);
    let steps = s.steps().0.len();
    s.unplug(&mut b, boat);
    assert!(s.list.len() == 1 && s.list[0].linked.is_none());
    assert_eq!(s.seen(&b, 2, 2), [0; 4], "an empty layer is left");
    assert_eq!(s.steps().0.len(), steps + 1);
    s.undo(&mut b);
    assert!(s.list.len() == 1 && s.list[0].uid == boat, "and one step takes it back");
}
