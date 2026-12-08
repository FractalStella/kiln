use super::*;
#[test]
fn pasted_text_is_recognised() {
    assert_eq!(picture_link(" https://a.test/x.png?w=1&amp;h=2 \n"), Some(Link::Web("https://a.test/x.png?w=1&h=2".into())));
    assert_eq!(picture_link("<meta><img alt=\"a\" src=\"https://a.test/y.jpg\">"), Some(Link::Web("https://a.test/y.jpg".into())));
    assert_eq!(picture_link("data:image/png;base64,AAAA"), Some(Link::Data("AAAA".into())));
    let f = std::env::temp_dir().join(format!("kiln ref {}.png", std::process::id()));
    std::fs::write(&f, b"x").unwrap();
    assert_eq!(picture_link(&format!("file://{}", f.display().to_string().replace(' ', "%20"))), Some(Link::File(f.clone())));
    let _ = std::fs::remove_file(f);
    assert_eq!(picture_link("just a thought"), None);
    assert_eq!(picture_link("https://a.test has the rules"), None);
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
