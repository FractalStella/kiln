use super::*;
fn live() -> PixBuf {
    PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16))
}
#[test]
fn layers_composite_with_modes_opacity_and_clipping() {
    let mut b = live();
    let mut s = Stack::default();
    assert!(s.simple());
    s.add(&mut b, None, None);
    b.put(1, 1, [100, 0, 0, 255]);
    assert_eq!(&s.flat(&b)[(5 * 4)..(5 * 4 + 4)], &[100, 0, 0, 255]);
    s.list[1].mode = 1;
    assert_eq!(&s.flat(&b)[20..24], &[78, 0, 0, 255]);
    s.list[1].mode = 0;
    s.list[1].opacity = 0.5;
    assert_eq!(&s.flat(&b)[20..24], &[150, 100, 100, 255]);
    s.list[1].shown = false;
    assert_eq!(&s.flat(&b)[20..24], &[200, 200, 200, 255]);
    let mut base = PixBuf::new(4, 4, vec![0; 64]);
    base.put(0, 0, [0, 0, 0, 255]);
    let mut c = Stack::default();
    c.add(&mut base, Some([255u8, 0, 0, 255].repeat(16)), None);
    c.list[1].clipped = true;
    let flat = c.flat(&base);
    assert_eq!(&flat[0..4], &[255, 0, 0, 255]);
    assert_eq!(flat[4 * 5 + 3], 0, "clipped paint only shows where the layer below has paint");
}
#[test]
fn undo_follows_the_order_you_worked_in_across_layers() {
    let mut b = live();
    let mut s = Stack::default();
    let paint = |s: &mut Stack, b: &mut PixBuf, x: i32| {
        b.begin();
        b.put(x, 0, [1, 2, 3, 255]);
        if b.end() {
            s.wrote();
        }
    };
    paint(&mut s, &mut b, 0);
    s.add(&mut b, None, None);
    paint(&mut s, &mut b, 1);
    s.switch(&mut b, 0);
    paint(&mut s, &mut b, 2);
    assert!(s.undo(&mut b));
    assert_eq!(s.active, 0);
    assert_eq!(b.get(2, 0), [200, 200, 200, 255]);
    assert!(s.undo(&mut b));
    assert_eq!(s.active, 1);
    assert_eq!(b.get(1, 0)[3], 0);
    assert!(s.redo(&mut b));
    assert_eq!(b.get(1, 0), [1, 2, 3, 255]);
}
#[test]
fn merge_delete_restore_resize_and_saving() {
    let mut b = live();
    let mut s = Stack::default();
    s.add(&mut b, None, None);
    b.put(1, 1, [10, 20, 30, 255]);
    let before = s.flat(&b);
    let (meta, pics) = s.save(&b).unwrap();
    let (back, buf) = Stack::load(&meta, &pics, &before, 4, 4).unwrap();
    assert_eq!(back.list.len(), 2);
    assert_eq!(back.flat(&buf), before);
    assert!(Stack::load(&meta, &pics, &vec![9; 64], 4, 4).is_none(), "a picture changed elsewhere drops the old layers");
    s.remove(&mut b);
    assert_eq!(s.list.len(), 1);
    s.restore(&mut b);
    assert_eq!(s.flat(&b), before);
    s.merge_down(&mut b);
    assert_eq!(s.list.len(), 1);
    assert_eq!(b.px, before);
    s.add(&mut b, None, None);
    b.replace_all(8, 8, vec![0; 256]);
    s.same_size(8, 8);
    assert_eq!(s.flat(&b).len(), 256);
}
