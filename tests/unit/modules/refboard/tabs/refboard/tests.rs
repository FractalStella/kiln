use super::*;
#[test]
fn pasted_plain_text_becomes_a_note() {
    let mut b = RefBoard::fresh();
    b.paste_text("remember the red scarf");
    assert_eq!(b.doc.items[0].text, "remember the red scarf");
}
#[test]
fn pictures_are_placed_turned_and_sampled() {
    let mut b = RefBoard::fresh();
    let mut px = vec![0u8; 4 * 2 * 1];
    px[0..4].copy_from_slice(&[255, 0, 0, 255]);
    px[4..8].copy_from_slice(&[0, 0, 255, 255]);
    b.add_picture(2, 1, px, vec![]);
    let it = b.doc.items[0].clone();
    let r = it.rect();
    assert_eq!(it.scale, 1.0);
    assert_eq!(b.sample(&it, pos2(r.left() + 0.2, r.center().y)), Some([255, 0, 0]));
    assert_eq!(b.sample(&it, pos2(r.right() - 0.2, r.center().y)), Some([0, 0, 255]));
    let mut f = it.clone();
    f.flip = true;
    assert_eq!(b.sample(&f, pos2(r.left() + 0.2, r.center().y)), Some([0, 0, 255]));
    let mut t = it.clone();
    t.turn = 1;
    assert_eq!(t.size(), vec2(1.0, 2.0));
    assert_eq!(b.sample(&t, pos2(t.rect().center().x, t.rect().top() + 0.2)), Some([255, 0, 0]));
    b.add_picture(2, 1, vec![0; 8], vec![]);
    assert!(b.doc.items[1].x > r.right());
}
