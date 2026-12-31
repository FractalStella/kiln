use super::super::super::buf::PixBuf;
use super::super::{Fill, Stack};
use super::*;

fn stack() -> (Stack, PixBuf) {
    let mut b = PixBuf::new(4, 4, [0u8; 64].to_vec());
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    (s, b)
}

#[test]
fn a_layer_reads_its_kind_from_its_data() {
    let (mut s, mut b) = stack();
    assert_eq!(s.list[s.active].kind(), LayerKind::Pixels);
    s.add_fill(&mut b, Fill::solid([255, 0, 0, 255]));
    assert_eq!(s.list[s.active].kind(), LayerKind::Fill);
    assert!(LayerKind::Fill.made() && LayerKind::Text.made() && LayerKind::Panels.made() && !LayerKind::Pixels.made());
    s.add_folder(&mut b);
    assert_eq!(s.list[s.active].kind(), LayerKind::Folder);
}

#[test]
fn why_not_says_what_blocks_an_edit() {
    let (mut s, mut b) = stack();
    assert_eq!(s.why_not(Edit::Paint), None);
    let k = s.active;
    s.list[k].lock_pos = true;
    assert_eq!(s.why_not(Edit::Paint), None, "a locked position still takes paint");
    assert!(s.why_not(Edit::Transform).is_some_and(|w| w.contains("position")));
    s.list[k].shown = false;
    assert_eq!(s.why_not(Edit::Paint), None);
    assert!(s.why_not(Edit::Filter).is_some_and(|w| w.contains("hidden")));
    s.list[k].lock_pixels = true;
    assert!(s.why_not(Edit::Paint).is_some_and(|w| w.contains("locked")));
    s.add_fill(&mut b, Fill::solid([255, 0, 0, 255]));
    assert!(s.why_not(Edit::Paint).is_some_and(|w| w.contains("fill layer")));
    s.add_mask(&mut b, None);
    assert_eq!(s.why_not(Edit::Paint), None, "a fill layer's mask takes paint");
    s.edit_mask(&mut b, false);
    s.add_folder(&mut b);
    assert!(s.why_not(Edit::Paint).is_some_and(|w| w.contains("folder")));
}
