use super::*;
fn live() -> PixBuf {
    PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16))
}

fn names(s: &Stack) -> Vec<String> {
    s.list.iter().map(|l| l.name.clone()).collect()
}
/// Background, then a folder holding one red layer, with "Top" over the folder.
fn with_folder() -> (Stack, PixBuf) {
    let mut b = live();
    let mut s = Stack::default();
    s.blend = BlendSpace::Gamma;
    s.add_folder(&mut b);
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), Some("Red".into()));
    s.list[2].open = false;
    s.switch(&mut b, 2);
    s.add(&mut b, None, Some("Top".into()));
    s.list[2].open = true;
    (s, b)
}

/// Audit A1: Resize is one undo step over every layer, mask and deleted layer; undo and redo bring back each
/// one's own pixels, not a rescaled copy.
#[test]
fn a_canvas_change_is_one_step_over_every_layer() {
    let mut b = live();
    let mut s = Stack::default();
    s.track(true);
    s.add(&mut b, None, Some("B".into()));
    s.track(true);
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, false);
    s.add(&mut b, None, Some("C".into()));
    s.track(true);
    s.remove(&mut b);
    s.track(true);
    s.switch(&mut b, 0);
    b.begin();
    b.put(3, 3, [1, 2, 3, 255]);
    assert!(b.end());
    s.wrote();
    let rows = s.steps().0.len();
    s.reshape(&mut b, ("fit", "Resize canvas"), Remap::framed((1.0, 1.0), (0, 0)), |i| super::super::ops::crop_pad(i, 2, 2, 0, 0));
    assert_eq!(s.steps().0.len(), rows + 1, "one step");
    assert_eq!((b.w, b.h), (2, 2));
    for buf in s.stored_bufs() {
        assert_eq!((buf.w, buf.h), (2, 2));
    }
    assert!(s.removed.iter().flatten().flat_map(|(_, g)| g).all(|l| l.buf.as_ref().is_some_and(|x| (x.w, x.h) == (2, 2))));
    assert!(s.undo(&mut b));
    assert_eq!((b.w, b.h), (4, 4));
    assert_eq!(b.get(3, 3), [1, 2, 3, 255], "the corner cut away comes back");
    for buf in s.stored_bufs() {
        assert_eq!((buf.w, buf.h), (4, 4));
    }
    assert!(s.undo(&mut b), "the stroke before it still undoes");
    assert_eq!(b.get(3, 3), [200, 200, 200, 255]);
    assert!(s.redo(&mut b) && s.redo(&mut b));
    assert_eq!((b.w, b.h), (2, 2));
    // "Bring back" after the resize gives a layer of the new size.
    s.restore(&mut b);
    assert_eq!((b.w, b.h), (2, 2));
}

#[test]
fn moving_a_folder_moves_its_layers_in_one_undo_step() {
    let (mut s, mut b) = with_folder();
    s.switch(&mut b, 2);
    s.shift_folder(&mut b, 2, 1, 0);
    let flat = s.flat(&b);
    assert_eq!(&flat[0..4], &[200, 200, 200, 255], "the red moved off the first column");
    assert_eq!(&flat[4..8], &[255, 0, 0, 255]);
    assert!(s.undo(&mut b));
    assert_eq!(&s.flat(&b)[0..4], &[255, 0, 0, 255], "one undo puts it back");
    assert!(s.redo(&mut b));
    assert_eq!(&s.flat(&b)[0..4], &[200, 200, 200, 255], "and redo moves it again");
}

fn revision_of(s: &Stack, b: &PixBuf) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.revision(b, &mut h);
    h.finish()
}
#[test]
fn a_ruler_change_counts_as_unsaved() {
    let mut b = live();
    let mut s = Stack::default();
    s.edit_rulers(&b, |r| r.sym.x = false);
    let before = revision_of(&s, &b);
    s.edit_rulers(&b, |r| r.sym.x = true);
    assert_ne!(revision_of(&s, &b), before);
    s.set_blend(&mut b, BlendSpace::Gamma);
    assert_eq!(s.steps().0.last().map(|r| r.text.as_str()), Some("Linear blending off"));
    assert!(s.undo(&mut b));
    assert_eq!(s.blend, BlendSpace::Linear);
    assert!(s.redo(&mut b));
    assert_eq!(s.blend, BlendSpace::Gamma);
}

