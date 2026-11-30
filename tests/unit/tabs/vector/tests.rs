use super::*;
#[test]
fn drawing_editing_and_undo() {
    let mut t = Vector::default();
    t.tool = Tool::Rect;
    t.made(vec2(10.0, 10.0), vec2(110.0, 60.0), false, false);
    t.remember();
    let id = t.sel[0];
    assert_eq!(t.art.shapes[0].bounds(), Rect::from_min_max(pos2(10.0, 10.0), pos2(110.0, 60.0)));
    assert_eq!(t.art.at(vec2(50.0, 30.0), 2.0), Some(id));
    assert_eq!(t.art.at(vec2(300.0, 300.0), 2.0), None);
    let (fixed, k) = scaled(t.art.shapes[0].bounds(), 4, pos2(210.0, 110.0), false);
    assert_eq!((fixed, k), (pos2(10.0, 10.0), vec2(2.0, 2.0)));
    let n = split(&mut t.art.shapes[0].subs[0], 0, 0.5);
    assert_eq!(t.art.shapes[0].subs[0].anchors[n].p, [60.0, 10.0]);
    t.pen = vec![Anchor::corner(vec2(0.0, 0.0)), Anchor::smooth(vec2(50.0, 0.0), vec2(60.0, 20.0)), Anchor::corner(vec2(20.0, 40.0))];
    t.finish_pen(true);
    t.remember();
    assert_eq!(t.art.shapes.len(), 2);
    let both: Vec<u32> = t.art.shapes.iter().map(|s| s.id).collect();
    t.sel = both.clone();
    t.art.align(&both, 0);
    assert!((t.art.shapes[0].bounds().left() - t.art.shapes[1].bounds().left()).abs() < 0.01);
    t.group(true);
    assert_eq!(t.art.with_group(both[0]).len(), 2);
    let copies = t.art.duplicate(&both, vec2(5.0, 5.0));
    assert_eq!(t.art.with_group(copies[0]).len(), 2);
    assert!(!t.art.with_group(copies[0]).contains(&both[0]));
    t.history(true);
    assert_eq!(t.art.shapes.len(), 1);
}
#[test]
fn a_curve_split_keeps_its_shape_and_png_export_paints_it() {
    let mut s = ellipse(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)));
    let before = flatten(&s, 64);
    split(&mut s, 0, 0.3);
    for p in flatten(&s, 64) {
        let near = before
            .windows(2)
            .map(|w| {
                let d = w[1] - w[0];
                let t = ((p - w[0]).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
                (w[0] + d * t - p).length()
            })
            .fold(f32::MAX, f32::min);
        assert!(near < 0.6, "{p:?} {near}");
    }
    let mut t = Vector::default();
    t.art.w = 40.0;
    t.art.h = 40.0;
    t.tool = Tool::Rect;
    t.fill = Some([255, 0, 0, 255]);
    t.stroke = None;
    t.made(vec2(10.0, 10.0), vec2(30.0, 30.0), false, false);
    let (w, h, px) = crate::project::decode_rgba(&t.export_png(2.0).unwrap()).unwrap();
    assert_eq!((w, h), (80, 80));
    let at = |x: usize, y: usize| &px[(y * 80 + x) * 4..(y * 80 + x) * 4 + 4];
    assert_eq!(at(40, 40), [255, 0, 0, 255]);
    assert_eq!(at(4, 4)[3], 0);
}
