use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREY: [u8; 4] = [200, 200, 200, 255];

/// A grey layer under a red one whose new mask hides pixel 0 only; the mask is being painted on.
fn masked() -> (Stack, PixBuf) {
    let mut b = PixBuf::new(4, 4, GREY.repeat(16));
    let mut s = Stack::default();
    s.add(&mut b, Some(RED.repeat(16)), None);
    s.track(true);
    let mut values = vec![255u8; 16];
    values[0] = 0;
    s.add_mask(&mut b, Some(values));
    s.track(true);
    (s, b)
}

fn at(px: &[u8], i: usize) -> [u8; 4] {
    [px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]]
}

#[test]
fn mask_value_is_lightness_times_alpha() {
    assert_eq!(mask_value(&[255, 255, 255, 255]), 255);
    assert_eq!(mask_value(&[0, 0, 0, 255]), 0);
    assert_eq!(mask_value(&[255, 255, 255, 0]), 0, "an erased mask hides");
    assert_eq!(values_to_mask(&[7]), vec![7, 7, 7, 255]);
}

#[test]
fn a_mask_hides_its_layer_where_it_is_dark_and_can_be_turned_off() {
    let (mut s, b) = masked();
    assert!(s.editing_mask(), "a new mask is what the tools paint on");
    assert!(!s.simple());
    let flat = s.flat(&b);
    assert_eq!(at(&flat, 0), GREY);
    assert_eq!(at(&flat, 1), RED);
    s.list[1].mask_on = false;
    assert_eq!(at(&s.flat(&b), 0), RED);
}

#[test]
fn painting_on_the_mask_undoes_on_the_mask() {
    let (mut s, mut b) = masked();
    b.begin();
    b.put(1, 0, [0, 0, 0, 255]);
    assert!(b.end());
    s.wrote();
    assert_eq!(at(&s.flat(&b), 1), GREY);
    assert_eq!(s.steps().0.last().map(|r| r.glyph), Some("mask"));
    assert!(s.edit_mask(&mut b, false));
    assert_eq!(b.get(1, 0), RED, "the live buffer holds the layer's pixels again");
    assert!(s.undo(&mut b));
    assert!(s.editing_mask(), "undo goes back to the mask it changes");
    assert_eq!(at(&s.flat(&b), 1), RED);
}

/// QA-0294: the mask being painted on stays, so undo marks only the stroke's part of the canvas.
#[test]
fn undoing_a_mask_stroke_marks_only_what_it_changed() {
    let mut b = PixBuf::new(256, 256, [200u8, 200, 200, 255].repeat(256 * 256));
    let mut s = Stack::default();
    s.add_mask(&mut b, None);
    s.resync();
    b.begin();
    b.put(70, 70, [0, 0, 0, 255]);
    assert!(b.end());
    s.wrote();
    for back in [true, false] {
        b.dirty = None;
        assert!(if back { s.undo(&mut b) } else { s.redo(&mut b) });
        assert!(s.editing_mask());
        assert_eq!(b.dirty, Some(super::super::Rect::new(64, 64, 64, 64)));
    }
}

#[test]
fn adding_and_deleting_a_mask_undo() {
    let (mut s, mut b) = masked();
    assert!(s.undo(&mut b));
    assert!(!s.list[1].masked() && !s.editing_mask());
    assert_eq!(at(&s.flat(&b), 0), RED);
    assert!(s.redo(&mut b));
    assert!(s.list[1].masked());
    assert_eq!(at(&s.flat(&b), 0), GREY, "redo brings the same mask back");
    s.delete_mask(&mut b);
    s.track(true);
    assert_eq!(at(&s.flat(&b), 0), RED);
    assert!(s.undo(&mut b));
    assert_eq!(at(&s.flat(&b), 0), GREY);
}

#[test]
fn apply_mask_bakes_it_in_as_one_step() {
    let (mut s, mut b) = masked();
    s.apply_mask(&mut b);
    assert!(!s.list[1].masked() && !s.editing_mask());
    assert_eq!(b.get(0, 0)[3], 0);
    assert_eq!(at(&s.flat(&b), 0), GREY);
    assert!(s.undo(&mut b));
    assert!(s.list[1].masked());
    assert_eq!(b.get(0, 0), RED);
    assert_eq!(at(&s.flat(&b), 0), GREY);
    assert!(s.redo(&mut b));
    assert!(!s.list[1].masked());
    assert_eq!(b.get(0, 0)[3], 0);
}

#[test]
fn merging_down_keeps_what_the_mask_hid_hidden() {
    let (mut s, mut b) = masked();
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    assert_eq!(b.get(0, 0), GREY);
    assert_eq!(b.get(1, 0), RED);
}

#[test]
fn masks_survive_save_and_load_and_copies() {
    let (mut s, b) = masked();
    s.list[1].mask_on = false;
    let flat = s.flat(&b);
    let (meta, pics) = s.save(&b).unwrap().unwrap();
    assert_eq!(pics.len(), 3, "two layers and one mask");
    let (mut back, mut live) = Stack::load(&meta, &pics, &flat, 4, 4).unwrap();
    assert!(back.list[1].masked() && !back.list[1].mask_on && !back.editing_mask());
    back.list[1].mask_on = true;
    assert_eq!(at(&back.flat(&live), 0), GREY);
    back.duplicate(&mut live);
    assert!(back.list[2].masked());
    assert_eq!(back.mask_values(2, &live).unwrap()[0], 0);
    s.list[1].mask_on = true;
    for buf in s.stored_bufs() {
        buf.replace_all(2, 2, vec![0; 16]);
    }
    assert_eq!(s.list[1].buf.as_ref().map(|m| m.w), Some(2), "resize reaches the pixels waiting behind a mask");
}

#[test]
fn a_selection_turns_into_mask_values_and_back() {
    use super::super::super::lasso::Shape;
    let sel = Shape::from_rect(super::super::super::buf::Rect::new(1, 1, 2, 2)).unwrap();
    let values = sel.values(4, 4);
    assert_eq!(values.iter().filter(|v| **v == 255).count(), 4);
    assert_eq!(values[5], 255);
    assert_eq!(values[0], 0);
    let back = Shape::from_values(values, 4, 4).unwrap();
    assert_eq!(back.area, sel.area);
}

/// Deletes the current mask, then gives the layer a new one that hides pixel 5 only.
fn replace_mask(s: &mut Stack, b: &mut PixBuf) {
    s.delete_mask(b);
    s.track(true);
    let mut values = vec![255u8; 16];
    values[5] = 0;
    s.add_mask(b, Some(values));
    s.track(true);
}

#[test]
fn undo_brings_back_the_deleted_mask_not_the_one_made_after_it() {
    let (mut s, mut b) = masked();
    // A stroke on the first mask, which its undo must still find.
    b.begin();
    b.put(1, 0, [0, 0, 0, 255]);
    b.end();
    s.wrote();
    replace_mask(&mut s, &mut b);
    assert!(s.undo(&mut b));
    assert!(s.undo(&mut b));
    let flat = s.flat(&b);
    assert_eq!((at(&flat, 0), at(&flat, 1), at(&flat, 5)), (GREY, GREY, RED), "the first mask, as it was painted");
    s.forget_lost(&b);
    assert!(s.undo(&mut b), "the stroke on it");
    assert_eq!(at(&s.flat(&b), 1), RED);
    for _ in 0..3 {
        assert!(s.redo(&mut b));
    }
    let flat = s.flat(&b);
    assert_eq!((at(&flat, 0), at(&flat, 5)), (RED, GREY), "redo ends on the second mask");
}

#[test]
fn undo_past_a_new_mask_brings_back_the_one_that_was_applied() {
    let (mut s, mut b) = masked();
    s.apply_mask(&mut b);
    s.add_mask(&mut b, None);
    s.track(true);
    assert!(s.undo(&mut b));
    assert!(s.undo(&mut b));
    assert_eq!(b.get(0, 0), RED, "the pixels are whole again");
    assert_eq!(at(&s.flat(&b), 0), GREY, "and the applied mask hides one");
}

#[test]
fn masks_no_step_can_bring_back_are_let_go() {
    let (mut s, mut b) = masked();
    replace_mask(&mut s, &mut b);
    s.edit_mask(&mut b, false);
    assert_eq!(s.list[1].masks.len(), 2);
    s.drop_oldest(s.history.len());
    s.prune_masks();
    assert_eq!(s.list[1].masks.len(), 1);
    assert_eq!(s.mask_values(1, &b).unwrap()[5], 0, "the one in use stays");
}

/// Stands in for a selection: what it is does not matter to the history.
struct Sel;

impl super::super::Aside for Sel {
    fn label(&self, _: &dyn super::super::Aside) -> (&'static str, String) {
        ("hole", "Selection".to_string())
    }
    fn with_pixels(&self) -> (&'static str, &'static str) {
        ("scale", "Transform")
    }
    fn weighs(&self, _: &dyn super::super::Aside) -> Vec<(usize, usize)> {
        vec![]
    }
}

#[test]
fn a_transform_kept_on_a_mask_undoes_with_its_selection() {
    let (mut s, mut b) = masked();
    b.begin();
    b.put(1, 0, [0, 0, 0, 255]);
    b.end();
    s.wrote_moving(Sel, Sel);
    assert!(s.undo(&mut b));
    assert!(s.editing_mask() && s.applied.is_some());
    assert_eq!(at(&s.flat(&b), 1), RED);
}
