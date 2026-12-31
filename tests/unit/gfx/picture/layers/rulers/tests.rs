use super::super::super::buf::PixBuf;
use super::super::{Edit, LayerKind};
use super::*;
use crate::ui::canvas2d::assist::Kind;

fn stack() -> (Stack, PixBuf) {
    let mut b = PixBuf::new(4, 4, [0u8; 64].to_vec());
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    (s, b)
}

#[test]
fn a_ruler_edit_adds_a_ruler_layer_on_top_and_keeps_the_current_layer() {
    let (mut s, b) = stack();
    let active = s.active;
    s.edit_rulers(&b, |r| r.sym.x = true);
    assert_eq!(s.active, active, "the brush stays on the layer being painted");
    let top = s.list.len() - 1;
    assert_eq!(s.list[top].kind(), LayerKind::Rulers);
    assert!(s.symmetry().x);
    s.edit_rulers(&b, |r| r.rulers.push(Ruler::preset(Kind::Line, 4.0, 4.0, 1)));
    assert_eq!(s.list.iter().filter(|l| l.rulers.is_some()).count(), 1, "edits go to the same ruler layer");
    assert_eq!(s.rulers_shown().len(), 1);
}

#[test]
fn a_hidden_ruler_layer_neither_guides_nor_mirrors() {
    let (mut s, b) = stack();
    s.edit_rulers(&b, |r| {
        r.sym.x = true;
        r.rulers.push(Ruler::preset(Kind::Line, 4.0, 4.0, 1));
    });
    let top = s.list.len() - 1;
    s.list[top].shown = false;
    assert!(!s.symmetry().active());
    assert!(s.rulers_shown().is_empty());
    assert_eq!(s.ruler_target(), None, "a hidden ruler layer is not the target");
    s.edit_rulers(&b, |r| r.sym.y = true);
    assert_eq!(s.list.iter().filter(|l| l.rulers.is_some()).count(), 1, "an edit shows the hidden ruler layer, it adds none");
    assert!(s.list[top].shown && s.symmetry().y);
}

#[test]
fn the_target_ruler_layer_gives_the_symmetry() {
    let (mut s, mut b) = stack();
    let low = s.add_ruler_layer(&b, RulerLayer { sym: Symmetry { x: true, ..Symmetry::default() }, ..Default::default() });
    let high = s.add_ruler_layer(&b, RulerLayer { sym: Symmetry { y: true, ..Symmetry::default() }, ..Default::default() });
    assert!(high > low);
    assert!(s.symmetry().y && !s.symmetry().x);
    s.list[high].shown = false;
    assert!(s.symmetry().x);
    s.list[high].shown = true;
    s.switch(&mut b, low);
    assert!(s.symmetry().x, "the current ruler layer is the target");
}

#[test]
fn rulers_are_held_only_from_their_own_layer() {
    let (mut s, mut b) = stack();
    s.edit_rulers(&b, |r| r.sym.x = true);
    assert_eq!(s.held_rulers(), None, "from a paint layer the line mirrors but cannot be moved");
    let top = s.list.len() - 1;
    s.switch(&mut b, top);
    assert_eq!(s.held_rulers(), Some(top));
    s.list[top].shown = false;
    assert_eq!(s.held_rulers(), None);
}

#[test]
fn a_ruler_layer_takes_no_paint_and_no_merge() {
    let (mut s, mut b) = stack();
    let k = s.add_ruler_layer(&b, RulerLayer::default());
    s.switch(&mut b, k);
    assert!(s.why_not(Edit::Paint).is_some_and(|w| w.contains("ruler layer")));
    assert!(s.merge_down_why_not(s.active).is_some());
}

#[test]
fn ruler_layers_save_and_load() {
    let (mut s, b) = stack();
    s.edit_rulers(&b, |r| {
        r.sym.n = 9;
        r.rulers.push(Ruler::preset(Kind::Ellipse, 4.0, 4.0, 1));
    });
    let saved = RulerLayer::from_json(&s.list[s.list.len() - 1].rulers.as_ref().unwrap().json());
    assert_eq!(saved.as_ref(), s.list[s.list.len() - 1].rulers.as_ref());
    assert_eq!(RulerLayer::from_json(&serde_json::Value::Null), None);
}

/// Rulers and the mirror line stay on the picture when the whole canvas is cropped, turned or flipped, and come back
/// with one undo.
#[test]
fn rulers_follow_a_crop_a_turn_and_a_flip() {
    use super::super::super::ops;
    let mut b = PixBuf::new(8, 4, vec![0u8; 8 * 4 * 4]);
    let mut s = Stack::default();
    s.edit_rulers(&b, |r| {
        r.rulers.push(Ruler { kind: Kind::Line, pts: vec![(1.0, 0.0), (6.0, 3.0)] });
        r.sym.at = (0.25, 0.5);
    });
    s.track(true);
    let was = s.symmetry();
    let points = |s: &Stack| s.rulers_shown()[0].pts.clone();
    s.reshape(&mut b, ("rotate", "Rotate 90°"), Remap::quarter(4), ops::rot90);
    assert_eq!((b.w, b.h), (4, 8));
    assert_eq!(points(&s), [(4.0, 1.0), (1.0, 6.0)]);
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(near(s.symmetry().at.0, 0.5) && near(s.symmetry().at.1, 0.25) && near(s.symmetry().angle, 90.0));
    assert!(s.undo(&mut b));
    assert_eq!((points(&s), s.symmetry()), (vec![(1.0, 0.0), (6.0, 3.0)], was));
    s.reshape(&mut b, ("mirror", "Flip horizontal"), Remap::flip_h(8), |i| i.clone());
    assert_eq!(points(&s), [(7.0, 0.0), (2.0, 3.0)]);
    assert!(near(s.symmetry().at.0, 0.75));
    s.reshape(&mut b, ("fit", "Crop"), Remap::framed((1.0, 1.0), (-2, 0)), |i| ops::crop_pad(i, 6, 4, 0, 0));
    assert_eq!(points(&s), [(5.0, 0.0), (0.0, 3.0)]);
}
