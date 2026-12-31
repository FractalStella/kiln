use super::super::super::buf::PixBuf;
use super::*;

#[test]
fn a_clipped_layer_stands_in_and_so_does_what_a_clipped_folder_holds() {
    let (mut s, mut b) = (Stack::default(), PixBuf::new(2, 2, vec![0; 16]));
    s.add(&mut b, None, None);
    let picked = [s.list[1].uid];
    s.group(&mut b, &picked);
    assert_eq!((inset(&s, 1), inset(&s, 2)), (0.0, 0.0));
    s.list[2].clipped = true;
    assert_eq!((inset(&s, 0), inset(&s, 1), inset(&s, 2)), (0.0, GUTTER, GUTTER));
    s.list[1].clipped = true;
    assert_eq!(inset(&s, 1), 2.0 * GUTTER);
    assert_eq!(s.clip_base_of(2), Some(0));
    assert_eq!(s.clip_base_of(1), None, "nothing under it in its folder");
}
