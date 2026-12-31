use super::super::super::buf::PixBuf;
use super::*;

fn live() -> PixBuf {
    PixBuf::new(2, 2, vec![0; 16])
}

fn names(s: &Stack) -> Vec<&str> {
    s.list.iter().map(|l| l.name.as_str()).collect()
}

/// Layer 1 at the bottom, then Layer 2 and Layer 3 over it; Layer 3 is current.
fn three() -> (Stack, PixBuf) {
    let (mut s, mut b) = (Stack::default(), live());
    s.add(&mut b, None, None);
    s.add(&mut b, None, None);
    (s, b)
}

#[test]
fn a_layer_below_goes_under_the_current_one_and_becomes_current() {
    let (mut s, mut b) = three();
    s.switch(&mut b, 1);
    s.add_below(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Layer 4", "Layer 2", "Layer 3"]);
    assert_eq!(s.active, 1);
}

#[test]
fn grouping_puts_the_picked_layers_in_a_new_folder_in_their_order() {
    let (mut s, mut b) = three();
    let picked = [s.list[0].uid, s.list[2].uid];
    s.group(&mut b, &picked);
    assert_eq!(names(&s), ["Layer 2", "Layer 1", "Layer 3", "Folder 1"]);
    let folder = s.list[3].uid;
    assert!(s.list[3].folder && s.active == 3);
    assert_eq!((s.list[1].parent, s.list[2].parent, s.list[0].parent), (folder, folder, 0));
}

#[test]
fn ungrouping_leaves_the_layers_where_the_folder_was() {
    let (mut s, mut b) = three();
    let picked = [s.list[0].uid, s.list[2].uid];
    s.group(&mut b, &picked);
    let folder = s.list[s.active].uid;
    s.track(true);
    assert!(s.ungroup(&mut b, &[folder]));
    assert_eq!(names(&s), ["Layer 2", "Layer 1", "Layer 3"]);
    assert!(s.list.iter().all(|l| l.parent == 0) && s.active == 2);
    assert!(!s.ungroup(&mut b, &[s.list[0].uid]));
    s.track(true);
    assert!(s.undo(&mut b));
    assert_eq!(names(&s), ["Layer 2", "Layer 1", "Layer 3", "Folder 1"]);
}

#[test]
fn deleting_picked_layers_keeps_one_and_bring_back_returns_them_in_place() {
    let (mut s, mut b) = three();
    let picked = [s.list[0].uid, s.list[2].uid];
    s.remove_many(&mut b, &picked);
    assert_eq!(names(&s), ["Layer 2"]);
    assert_eq!(s.removed.len(), 1);
    s.restore(&mut b);
    assert_eq!(names(&s), ["Layer 1", "Layer 2", "Layer 3"]);
    let every: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    s.remove_many(&mut b, &every);
    assert_eq!(s.list.len(), 1, "something always stays");
}

#[test]
fn a_picked_folder_takes_its_contents_along() {
    let (mut s, mut b) = three();
    let picked = [s.list[1].uid];
    s.group(&mut b, &picked);
    let (folder, inner) = (s.list[2].uid, s.list[1].uid);
    assert_eq!(s.outermost(&[folder, inner]), vec![folder]);
}

#[test]
fn alt_click_shows_one_layer_alone_and_again_shows_all() {
    let (mut s, mut b) = three();
    s.solo(1);
    assert_eq!(s.list.iter().map(|l| l.shown).collect::<Vec<_>>(), [false, true, false]);
    s.solo(1);
    assert!(s.list.iter().all(|l| l.shown));
    let picked = [s.list[1].uid];
    s.group(&mut b, &picked);
    s.solo(1);
    assert_eq!(s.list.iter().map(|l| l.shown).collect::<Vec<_>>(), [false, true, true, false], "the folder it is in shows too");
}

#[test]
fn alt_click_again_puts_back_the_visibility_from_before() {
    let (mut s, _) = three();
    s.list[0].shown = false;
    s.solo(1);
    assert_eq!(s.list.iter().map(|l| l.shown).collect::<Vec<_>>(), [false, true, false]);
    s.solo(2);
    s.solo(2);
    assert_eq!(s.list.iter().map(|l| l.shown).collect::<Vec<_>>(), [false, true, true], "the hidden layer stays hidden");
}

#[test]
fn the_picture_of_picked_layers_shows_only_them() {
    // Red in Layer 1, green in Layer 2, blue in Layer 3 (current, so its pixels are the live buffer).
    let (mut s, mut b) = three();
    for (k, i, c) in [(0, 0, [255, 0, 0, 255]), (1, 4, [0, 255, 0, 255])] {
        s.list[k].buf.as_mut().expect("a layer that is not current keeps its pixels").px[i..i + 4].copy_from_slice(&c);
    }
    b.px[8..12].copy_from_slice(&[0, 0, 255, 255]);
    let px = s.picture_of(&b, &[0, 1]);
    let near = |i: usize, c: [u8; 4]| (0..4).all(|j| px[i + j].abs_diff(c[j]) <= 1);
    assert!(near(0, [255, 0, 0, 255]) && near(4, [0, 255, 0, 255]), "the picked layers show");
    assert_eq!(px[11], 0, "the layer that is not picked does not");
}

#[test]
fn picked_layers_move_into_a_folder_together_and_keep_their_order() {
    let (mut s, mut b) = three();
    s.add_folder(&mut b);
    let folder = s.list[3].uid;
    let current = s.list[s.active].uid;
    // Top first or not, the order is the list's.
    let picked = [s.list[0].uid, s.list[2].uid];
    s.move_many(&mut b, &picked, 3, Place::Into);
    assert_eq!(names(&s), ["Layer 2", "Layer 1", "Layer 3", "Folder 1"]);
    assert_eq!((s.list[0].parent, s.list[1].parent, s.list[2].parent), (0, folder, folder));
    assert_eq!(s.list[s.active].uid, current);
    // Out again, under the layer below the folder.
    s.move_many(&mut b, &picked, 0, Place::Below);
    assert_eq!(names(&s), ["Layer 1", "Layer 3", "Layer 2", "Folder 1"]);
    assert!(s.list.iter().all(|l| l.parent == 0));
}

#[test]
fn picked_layers_do_not_move_beside_or_into_themselves() {
    let (mut s, mut b) = three();
    let picked = [s.list[1].uid, s.list[2].uid];
    s.group(&mut b, &picked);
    let folder = s.list[3].uid;
    let before = names(&s).join(",");
    s.move_many(&mut b, &[folder, s.list[0].uid], 1, Place::Above);
    assert_eq!(names(&s).join(","), before, "a folder can't go inside itself, so nothing moves");
}

#[test]
fn a_merge_that_can_not_happen_says_why() {
    let (mut s, mut b) = three();
    assert!(s.merge_down_why_not(0).unwrap().contains("nothing is below"));
    assert_eq!(s.merge_down_why_not(2), None);
    s.list[1].lock_pixels = true;
    assert!(s.merge_down_why_not(2).unwrap().contains("locked"));
    let one = [s.list[2].uid];
    assert!(s.merge_picks_why_not(&one).is_some());
    let all: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    assert_eq!(s.merge_picks_why_not(&all), None, "only the lowest one takes paint");
    s.merge_picks(&mut b, &all);
    assert_eq!(names(&s), ["Layer 1"]);
    s.add_folder(&mut b);
    assert!(s.merge_down_why_not(s.active).unwrap().contains("Convert"));
}
