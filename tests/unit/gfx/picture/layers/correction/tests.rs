use super::super::{LayerKind, Place};
use super::*;

const GREY: [u8; 4] = [100, 100, 100, 255];

fn px(c: [u8; 4]) -> Vec<u8> {
    c.repeat(4)
}
fn invert() -> Arc<Correction> {
    Correction::new(Kind::Invert, &Params::default()).unwrap()
}
/// Grey on the whole canvas, and Invert over it, which is current.
fn inverted() -> (Stack, PixBuf) {
    let (mut s, mut b) = (Stack { blend: BlendSpace::Gamma, ..Stack::default() }, PixBuf::new(2, 2, px(GREY)));
    s.add_correction(&mut b, invert());
    (s, b)
}

#[test]
fn it_recolours_what_is_under_it_and_nothing_over_it() {
    let (mut s, mut b) = inverted();
    assert_eq!(s.list[1].kind(), LayerKind::Correction);
    assert_eq!(s.list[1].name, "Invert colours");
    assert_eq!(s.seen(&b, 0, 0), [155, 155, 155, 255]);
    s.list[1].opacity = 0.5;
    assert_eq!(s.seen(&b, 0, 0)[0], 128, "half way");
    s.list[1].opacity = 1.0;
    let mut half = px([0; 4]);
    half[..4].copy_from_slice(&[9, 9, 9, 255]);
    s.add(&mut b, Some(half), None);
    assert_eq!(s.seen(&b, 0, 0), [9, 9, 9, 255]);
    s.list[1].shown = false;
    assert_eq!(s.seen(&b, 1, 0), GREY);
}

#[test]
fn clear_stays_clear() {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(2, 2, px([0; 4])));
    s.add_correction(&mut b, invert());
    assert_eq!(s.seen(&b, 0, 0)[3], 0);
}

#[test]
fn its_mask_and_its_clip_base_say_where() {
    let (mut s, mut b) = inverted();
    s.add_mask(&mut b, Some(vec![255, 0, 255, 255]));
    s.edit_mask(&mut b, false);
    assert_eq!((s.seen(&b, 0, 0)[0], s.seen(&b, 1, 0)[0]), (155, 100));
    s.apply_mask(&mut b);
    assert!(s.list[1].masked(), "there are no pixels to bake it into");
    s.delete_mask(&mut b);
    // A dot over the grey, and the correction clipped to it.
    s.switch(&mut b, 0);
    let mut dot = px([0; 4]);
    dot[..4].copy_from_slice(&[200, 200, 200, 255]);
    s.add(&mut b, Some(dot), None);
    s.list[2].clipped = true;
    assert_eq!((s.seen(&b, 0, 0)[0], s.seen(&b, 1, 0)[0]), (55, 100));
}

#[test]
fn a_folder_that_passes_through_lets_it_reach_what_is_under_the_folder() {
    let (mut s, mut b) = inverted();
    let uid = s.list[1].uid;
    s.group(&mut b, &[uid]);
    assert_eq!(s.seen(&b, 0, 0)[0], 155);
    assert_eq!(s.picture_under(&b, 1, 1).d[..4], GREY, "the grey under the folder");
    let folder = s.active;
    s.list[folder].isolated = true;
    assert_eq!(s.seen(&b, 0, 0)[0], 100);
}

#[test]
fn paint_goes_on_its_mask_only() {
    let (mut s, mut b) = inverted();
    assert!(s.why_not(super::super::Edit::Paint).unwrap().contains("mask"));
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, true);
    assert_eq!(s.why_not(super::super::Edit::Paint), None);
}

#[test]
fn merging_down_bakes_it_into_the_layer_below() {
    let (mut s, mut b) = inverted();
    s.track(true);
    assert_eq!(s.merge_down_why_not(1), None);
    s.merge_down(&mut b);
    assert_eq!((s.list.len(), s.list[0].kind()), (1, LayerKind::Pixels));
    assert_eq!(b.px[..4], [155, 155, 155, 255]);
    s.undo(&mut b);
    assert_eq!((s.list.len(), s.list[1].kind()), (2, LayerKind::Correction));
    assert_eq!(s.seen(&b, 0, 0)[0], 155);
    // Nothing merges into a correction, and a merge leaves out one that is lowest.
    s.move_many(&mut b, &[s.list[1].uid], 0, Place::Below);
    assert!(s.merge_down_why_not(1).is_some());
    let all: Vec<u32> = s.list.iter().map(|l| l.uid).collect();
    assert!(s.merge_picks_why_not(&all).is_some());
}

#[test]
fn its_settings_undo_and_save() {
    let (mut s, mut b) = inverted();
    let mut p = Params { hsbc: [40.0, 0.0, -10.5, 0.0], threshold: 9.0, ..Params::default() };
    p.curves[1].insert(1, [64.0, 20.0]);
    let hue = Correction::new(Kind::HueSat, &p).unwrap();
    assert_eq!(hue.params.threshold, Params::default().threshold, "only its own settings");
    s.track(true);
    s.list[1].correction = Some(hue.clone());
    s.track(true);
    s.undo(&mut b);
    assert_eq!(s.list[1].correction, Some(invert()));
    s.redo(&mut b);
    assert_eq!(s.list[1].correction, Some(hue.clone()));
    let (meta, pictures) = s.save(&b).unwrap().unwrap();
    let (loaded, live) = Stack::load(&meta, &pictures, &s.flat(&b), 2, 2).unwrap();
    assert_eq!(loaded.list[1].correction, Some(hue));
    assert_eq!(loaded.flat(&live), s.flat(&b));
    for kind in CORRECTIONS {
        let c = Correction::new(kind, &p).unwrap();
        assert_eq!(Correction::from_json(&c.json()), Some(c), "{kind:?}");
    }
    assert!(Correction::from_json(&json!({ "kind": "of a later Kiln" })).is_none());
}
