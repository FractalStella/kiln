use super::*;

/// Two layers of one colour each, the upper one with a mask.
fn two() -> (Stack, PixBuf) {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(2, 1, vec![10; 8]));
    s.add(&mut b, Some(vec![20; 8]), None);
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, false);
    s.track(true);
    (s, b)
}
fn colours(s: &Stack, live: &PixBuf) -> Vec<u8> {
    (0..s.list.len()).map(|k| s.pixels(k, live).px[0]).collect()
}

#[test]
fn a_copy_opens_with_the_same_layers() {
    let (s, b) = two();
    let (made, live, _) = s.copied(&b, &Shares::default()).open();
    assert_eq!((colours(&made, &live), made.active), (vec![10, 20], 1));
    assert!(made.list[1].masked() && !made.has_history());
    assert_eq!(made.flat(&live), s.flat(&b));
}

#[test]
fn what_changed_elsewhere_comes_back_as_one_step_and_the_rest_stays() {
    let (mut s, mut b) = two();
    let own: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    let mut shares = Shares::default();
    let (mut other, mut live, there) = s.copied(&b, &shares).open();
    // Nothing changed: no step.
    assert!(s.take_over(&mut b, other.copied(&live, &there), &mut shares).is_empty());
    let at = s.at();
    s.track(true);
    assert_eq!(s.at(), at);
    // Painted on the upper layer, and a new one over it in a folder.
    live.begin();
    live.put(0, 0, [77; 4]);
    live.end();
    other.add_folder(&mut live);
    other.add(&mut live, Some(vec![30; 8]), None);
    let replaced = s.take_over(&mut b, other.copied(&live, &there), &mut shares);
    s.track(true);
    assert_eq!(s.at(), at + 1);
    assert_eq!(s.list.len(), 4);
    assert_eq!(s.list[0].uid, own[0]);
    assert_eq!(replaced, [(own[1], s.list[1].uid)]);
    assert_eq!(s.flat(&b), other.flat(&live));
    let folder = s.list.iter().find(|l| l.folder).unwrap().uid;
    assert_eq!(s.list.iter().filter(|l| l.parent == folder).count(), 1);
    s.undo(&mut b);
    assert_eq!((s.list.iter().map(|l| l.uid).collect::<Vec<_>>(), colours(&s, &b)), (own, vec![10, 20]));
    s.redo(&mut b);
    assert_eq!(s.flat(&b), other.flat(&live));
}

#[test]
fn layers_find_their_own_again_after_both_canvases_changed() {
    let (mut s, mut b) = two();
    let mut shares = Shares::default();
    let (mut other, mut live, mut there) = s.copied(&b, &shares).open();
    live.begin();
    live.put(0, 0, [77; 4]);
    live.end();
    s.take_over(&mut b, other.copied(&live, &there), &mut shares);
    s.track(true);
    let own: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    // The other way: nothing is new there.
    assert!(other.take_over(&mut live, s.copied(&b, &shares), &mut there).is_empty());
    // And back: nothing is new here either.
    assert!(s.take_over(&mut b, other.copied(&live, &there), &mut shares).is_empty());
    assert_eq!(s.list.iter().map(|l| l.uid).collect::<Vec<_>>(), own);
}
