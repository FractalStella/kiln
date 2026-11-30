use super::*;
fn deck() -> (Deck, Media) {
    let mut d = Deck::default();
    d.slides[0].objs[0].text = "Hello **world**".into();
    d.slides[0].objs[1].text = "Sub & <title>".into();
    let mut s = d.slide_from_layout(1);
    s.objs[0].text = "Core loop".into();
    s.objs[1].text = "One\n\tTwo".into();
    s.trans = 1;
    let mut star = Obj::shape(d.fresh(), Kind::Star, [1400.0, 600.0, 300.0, 300.0]);
    star.rot = 20.0;
    star.build = 2;
    star.step = 1;
    s.objs.push(star);
    let mut a = Obj::shape(d.fresh(), Kind::Arrow, [0.0; 4]);
    a.set_ends([200.0, 900.0], [800.0, 700.0]);
    s.objs.push(a);
    let png =
        crate::project::png(2, 2, &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255], image::ExtendedColorType::Rgba8)
            .unwrap();
    let mut m = Media::new();
    m.insert("p1".into(), png);
    let mut im = Obj { kind: Kind::Image, x: 900.0, y: 300.0, w: 200.0, h: 200.0, media: "p1".into(), ..Default::default() };
    im.id = d.fresh();
    s.objs.push(im);
    d.slides.push(s);
    (d, m)
}
#[test]
fn draws_and_writes_every_format() {
    let (d, m) = deck();
    let cv = render(&d, 1, &m, 480);
    assert_eq!((cv.w, cv.h), (480, 270));
    let px = cv.rgb();
    let at = |x: usize, y: usize| {
        let i = (y * 480 + x) * 3;
        [px[i], px[i + 1], px[i + 2]]
    };
    let bg = theme(0).c[0];
    assert_eq!(at(2, 2), bg);
    assert_ne!(at(400, 190), bg, "the star is drawn");
    assert_ne!(at(237, 100), bg, "the picture is drawn");
    assert!((60..300).any(|x| (20..50).any(|y| at(x, y) != bg)), "the title text is drawn");
    let p = pdf(&d, &m, 320);
    assert!(p.starts_with(b"%PDF-1.4") && p.ends_with(b"%%EOF\n"));
    assert_eq!(p.windows(10).filter(|w| w == b"/Type /Pag").count(), 3);
    let z = pptx(&d, &m);
    assert_eq!(&z[..4], &[0x50, 0x4b, 3, 4]);
    let s = String::from_utf8_lossy(&z);
    assert!(
        s.contains("ppt/slides/slide2.xml")
            && s.contains("prst=\"star5\"")
            && s.contains("Sub &amp; &lt;title&gt;")
            && s.contains("<p:fade/>")
            && s.contains("ppt/media/image1.png")
            && s.contains("tailEnd")
    );
    let h = html(&d, &m);
    assert!(
        h.contains("<section")
            && h.contains("data-b=\"2\"")
            && h.contains("<b>world</b>")
            && h.contains("data:image/png;base64,")
            && h.contains("ArrowRight")
    );
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(b64(b"Man"), "TWFu");
    assert_eq!(b64(b"Ma"), "TWE=");
}
