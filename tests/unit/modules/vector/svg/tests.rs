use super::*;
#[test]
fn what_is_saved_reads_back_the_same() {
    let mut art = Art { w: 200.0, h: 100.0, ..Art::default() };
    art.add(Shape {
        name: "My box".into(),
        subs: vec![rect(Rect::from_min_size(pos2(10.0, 20.0), vec2(50.0, 30.0)))],
        fill: Some([10, 200, 30, 128]),
        ..Shape::default()
    });
    art.add(Shape {
        name: "Ball".into(),
        subs: vec![ellipse(Rect::from_min_size(pos2(100.0, 20.0), vec2(40.0, 40.0)))],
        stroke: None,
        ..Shape::default()
    });
    art.add(Shape {
        name: "words".into(),
        text: Some(Words { at: [20.0, 80.0], words: "A & B\nC".into(), size: 14.0, ..Default::default() }),
        ..Shape::default()
    });
    let back = read(&write(&art)).unwrap();
    assert_eq!((back.w, back.h, back.shapes.len()), (200.0, 100.0, 3));
    assert_eq!(back.shapes[0].fill, Some([10, 200, 30, 128]));
    assert_eq!(back.shapes[0].name, "My box");
    assert_eq!(back.shapes[1].stroke, None);
    assert_eq!(back.shapes[2].text.as_ref().unwrap().words, "A & B\nC");
    for (x, y) in art.shapes.iter().zip(&back.shapes).take(2) {
        let (a, b) = (x.bounds(), y.bounds());
        assert!((a.min - b.min).length() < 0.1 && (a.max - b.max).length() < 0.1, "{a:?} {b:?}");
    }
}
#[test]
fn other_programs_paths_shapes_and_groups_import() {
    let s = r##"<?xml version="1.0"?><svg xmlns="x" viewBox="0 0 100 100"><!-- a --><defs><path d="M0 0L1 1"/></defs>
          <g transform="translate(10,10)" fill="#f00"><rect width="20" height="10" rx="3"/><path d="m0 30 h10 v10 h-10 z"/></g>
          <circle cx="50" cy="50" r="10" style="fill:none;stroke:blue;stroke-width:4"/><path d="M10 90q10-20 20 0t20 0"/><path d="M60 90a10 10 0 0 1 20 0"/></svg>"##;
    let art = read(s).unwrap();
    assert_eq!(art.shapes.len(), 5);
    assert_eq!(art.shapes[0].fill, Some([255, 0, 0, 255]));
    assert!((art.shapes[0].bounds().min - pos2(10.0, 10.0)).length() < 0.1);
    assert!((art.shapes[1].bounds().max - pos2(20.0, 50.0)).length() < 0.1);
    assert!(art.shapes[1].subs[0].closed);
    assert_eq!(art.shapes[0].group, art.shapes[1].group);
    assert_ne!(art.shapes[0].group, 0);
    assert_eq!(art.shapes[2].stroke, Some([0, 0, 255, 255]));
    assert_eq!(art.shapes[2].width, 4.0);
    assert_eq!(art.shapes[2].fill, None);
    let b = art.shapes[4].bounds();
    assert!((b.top() - 80.0).abs() < 0.3 && (b.bottom() - 90.0).abs() < 0.3, "half circle: {b:?}");
    assert!(read("hello").is_err());
    assert!(parse_data("M0 0 L junk").is_empty());
    assert!(parse_data("garbage").is_empty());
}

#[test]
fn gradients_text_on_a_path_and_combined_shapes_are_written_out() {
    use crate::tabs::vector::geom::Op;
    let mut art = Art::default();
    let square = |x: f32| rect(egui::Rect::from_min_size(egui::pos2(x, 10.0), egui::vec2(40.0, 40.0)));
    let a = art.add(Shape {
        subs: vec![square(10.0)],
        fade: Some(Fade { to: [0, 0, 255, 255], angle: 0.0, radial: false }),
        ..Shape::default()
    });
    let b = art.add(Shape { subs: vec![square(30.0)], ..Shape::default() });
    let one = art.merge(&[a, b], Op::Combine).unwrap();
    assert_eq!(art.shapes.len(), 1);
    assert!((art.shapes[0].bounds().width() - 60.0).abs() < 0.01);
    art.add(Shape { text: Some(Words { words: "Hi".into(), size: 10.0, path: one, ..Default::default() }), ..Shape::default() });
    let out = write(&art);
    assert!(out.contains("linearGradient") && out.contains("url(#fade") && out.matches("rotate(").count() == 2, "{out}");
    let (_, _, pixels) = crate::util::svg::rasterize(&out, 512, 512).unwrap();
    let at = |x: usize, y: usize| &pixels[(y * 512 + x) * 4..(y * 512 + x) * 4 + 3];
    assert!(at(15, 30)[0] > at(65, 30)[0] && at(15, 30)[2] < at(65, 30)[2], "{:?} {:?}", at(15, 30), at(65, 30));
}

#[test]
fn text_reaches_the_png_as_outlines() {
    let mut art = Art { w: 100.0, h: 40.0, ..Art::default() };
    art.add(Shape {
        text: Some(Words { at: [5.0, 30.0], words: "HI".into(), size: 28.0, ..Default::default() }),
        fill: Some([0, 0, 0, 255]),
        stroke: None,
        ..Shape::default()
    });
    let drawn = art.with_text_as_outlines();
    assert!(drawn.shapes[0].text.is_none() && drawn.shapes[0].subs.len() >= 2);
    let (_, _, pixels) = crate::util::svg::rasterize(&write(&drawn), 100, 40).unwrap();
    let dark = pixels.chunks(4).filter(|p| p[3] > 200).count();
    assert!(dark > 80 && dark < 900, "{dark}");
}
