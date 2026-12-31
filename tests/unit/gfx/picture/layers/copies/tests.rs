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

/// The same picture on two canvases, as they are after "Open in Paint".
fn both() -> ((Stack, PixBuf, Shares), (Stack, PixBuf, Shares)) {
    let (s, b) = two();
    let mut shares = Shares::default();
    let mut there = s.copied(&b, &mut shares, true).open();
    there.0.track(true);
    ((s, b, shares), there)
}
fn paint(s: &mut Stack, live: &mut PixBuf, k: usize, value: u8) {
    s.switch(live, k);
    live.begin();
    live.put(0, 0, [value; 4]);
    live.end();
    s.wrote();
}
/// Sends what changed on `a` to `b`.
fn send(a: &mut (Stack, PixBuf, Shares), b: &mut (Stack, PixBuf, Shares)) -> Option<Taken> {
    let sent = a.0.copied(&a.1, &mut a.2, false);
    let taken = b.0.take_over(&mut b.1, sent, &mut b.2);
    b.0.track(true);
    taken
}

#[test]
fn a_copy_opens_with_the_same_layers() {
    let (s, b) = two();
    let (made, live, _) = s.copied(&b, &mut Shares::default(), true).open();
    assert_eq!((colours(&made, &live), made.active), (vec![10, 20], 1));
    assert!(made.list[1].masked() && !made.has_history());
    assert_eq!(made.flat(&live), s.flat(&b));
}

#[test]
fn what_changed_elsewhere_comes_back_as_one_step_and_the_rest_stays() {
    let (mut here, mut there) = both();
    let own: Vec<u32> = here.0.list.iter().map(|l| l.uid).collect();
    let at = here.0.at();
    assert_eq!(send(&mut there, &mut here), None);
    assert_eq!(here.0.at(), at);
    // Painted on the upper layer, and a new one over it in a folder.
    paint(&mut there.0, &mut there.1, 1, 77);
    there.0.add_folder(&mut there.1);
    there.0.add(&mut there.1, Some(vec![30; 8]), None);
    let taken = send(&mut there, &mut here).unwrap();
    assert_eq!(here.0.at(), at + 1);
    assert_eq!((here.0.list.len(), here.0.list[0].uid), (4, own[0]));
    assert_eq!(taken, Taken { replaced: vec![(own[1], here.0.list[1].uid)], ..Taken::default() });
    assert_eq!(here.0.flat(&here.1), there.0.flat(&there.1));
    let folder = here.0.list.iter().find(|l| l.folder).unwrap().uid;
    assert_eq!(here.0.list.iter().filter(|l| l.parent == folder).count(), 1);
    here.0.undo(&mut here.1);
    assert_eq!((here.0.list.iter().map(|l| l.uid).collect::<Vec<_>>(), colours(&here.0, &here.1)), (own, vec![10, 20]));
    here.0.redo(&mut here.1);
    assert_eq!(here.0.flat(&here.1), there.0.flat(&there.1));
}

#[test]
fn what_changed_on_one_canvas_only_stays() {
    let (mut here, mut there) = both();
    paint(&mut here.0, &mut here.1, 0, 55);
    here.0.list[1].opacity = 0.5;
    here.0.add(&mut here.1, Some(vec![40; 8]), None);
    here.0.track(true);
    paint(&mut there.0, &mut there.1, 1, 77);
    let taken = send(&mut there, &mut here).unwrap();
    assert!(!taken.is_clash);
    assert_eq!(colours(&here.0, &here.1), [55, 77, 40]);
    assert_eq!(here.0.list[1].opacity, 0.5);
    // What was not sent before still goes.
    assert!(!send(&mut here, &mut there).unwrap().is_clash);
    assert_eq!(colours(&there.0, &there.1), [55, 77, 40]);
    assert_eq!(there.0.list[1].opacity, 0.5);
    assert_eq!(send(&mut there, &mut here), None);
}

#[test]
fn a_layer_painted_on_both_canvases_says_so() {
    let (mut here, mut there) = both();
    paint(&mut here.0, &mut here.1, 0, 55);
    paint(&mut there.0, &mut there.1, 0, 66);
    assert!(send(&mut there, &mut here).unwrap().is_clash);
    assert_eq!(colours(&here.0, &here.1), [66, 20]);
    here.0.undo(&mut here.1);
    assert_eq!(colours(&here.0, &here.1), [55, 20]);
}

#[test]
fn a_layer_is_still_the_same_one_after_undo() {
    let (mut here, mut there) = both();
    paint(&mut there.0, &mut there.1, 1, 77);
    send(&mut there, &mut here);
    here.0.undo(&mut here.1);
    let own = here.0.list[1].uid;
    paint(&mut there.0, &mut there.1, 1, 88);
    let taken = send(&mut there, &mut here).unwrap();
    assert_eq!((here.0.list.len(), taken.replaced), (2, vec![(own, here.0.list[1].uid)]));
}

#[test]
fn a_deleted_layer_goes_on_the_other_canvas_unless_it_was_painted_on() {
    let (mut here, mut there) = both();
    there.0.switch(&mut there.1, 1);
    there.0.remove(&mut there.1);
    send(&mut there, &mut here);
    assert_eq!(colours(&here.0, &here.1), [10]);
    let (mut here, mut there) = both();
    paint(&mut here.0, &mut here.1, 1, 55);
    there.0.switch(&mut there.1, 1);
    there.0.remove(&mut there.1);
    send(&mut there, &mut here);
    assert_eq!(colours(&here.0, &here.1), [10, 55]);
}

#[test]
fn what_was_never_read_is_sent_again() {
    let (mut here, mut there) = both();
    paint(&mut there.0, &mut there.1, 0, 66);
    let first = there.0.copied(&there.1, &mut there.2, false);
    paint(&mut there.0, &mut there.1, 1, 77);
    let second = there.0.copied(&there.1, &mut there.2, false);
    here.0.take_over(&mut here.1, second.after(first), &mut here.2);
    assert_eq!(colours(&here.0, &here.1), [66, 77]);
}

#[test]
fn an_extra_layer_never_splits_a_folder() {
    // 9 stood between 1 and 2; now those are in folder 5.
    let base = vec![(1, 5), (2, 5), (5, 0)];
    assert_eq!(joined(&base, &vec![(1, 0), (9, 0), (2, 0)], |_| true), [(1, 5), (2, 5), (5, 0), (9, 0)]);
    // At the bottom of its own folder it stays in it.
    assert_eq!(joined(&base, &vec![(9, 5), (1, 5), (2, 5), (5, 0)], |_| true)[0], (9, 5));
    // The folder is gone.
    assert_eq!(joined(&base, &vec![], |k| k != 5), [(1, 0), (2, 0)]);
}

#[test]
fn a_new_layer_there_leaves_the_order_here() {
    let (mut here, mut there) = both();
    // Here the two are in a folder, and there a third one comes on top.
    here.0.add_folder(&mut here.1);
    let folder = here.0.list[2].uid;
    (here.0.list[0].parent, here.0.list[1].parent) = (folder, folder);
    here.0.track(true);
    there.0.add(&mut there.1, Some(vec![30; 8]), None);
    send(&mut there, &mut here);
    assert_eq!(here.0.list.iter().filter(|l| l.parent == folder).count(), if here.0.list[2].uid == folder { 2 } else { 3 });
    assert_eq!((here.0.list[0].parent, here.0.list[1].parent), (folder, folder));
    send(&mut here, &mut there);
    assert_eq!(here.0.flat(&here.1), there.0.flat(&there.1));
    assert_eq!(here.0.list.len(), there.0.list.len());
}

#[test]
fn a_deletion_that_was_undone_brings_the_layer_back_there_too() {
    let (mut here, mut there) = both();
    there.0.switch(&mut there.1, 1);
    there.0.remove(&mut there.1);
    there.0.track(true);
    send(&mut there, &mut here);
    here.0.undo(&mut here.1);
    assert_eq!(colours(&here.0, &here.1), [10, 20]);
    send(&mut here, &mut there);
    assert_eq!(colours(&there.0, &there.1), [10, 20]);
}

#[test]
fn a_deleted_layer_and_the_one_that_took_its_name_both_stay() {
    let (mut here, mut there) = both();
    here.0.switch(&mut here.1, 1);
    here.0.remove(&mut here.1);
    here.0.track(true);
    paint(&mut there.0, &mut there.1, 1, 77);
    assert_eq!(send(&mut there, &mut here).unwrap().returned.len(), 1);
    here.0.restore(&mut here.1);
    here.0.track(true);
    assert_eq!(here.0.list.len(), 3);
    paint(&mut there.0, &mut there.1, 0, 66);
    send(&mut there, &mut here);
    assert_eq!(here.0.list.len(), 3);
    send(&mut here, &mut there);
    assert_eq!(colours(&there.0, &there.1), colours(&here.0, &here.1));
}
