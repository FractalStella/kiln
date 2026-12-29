use super::*;

fn page() -> Sheet {
    Sheet { panels: vec![Panel::rect([0.0, 0.0], [100.0, 100.0])], gutter: [10.0, 20.0], line: 2.0, ..Sheet::default() }
}

fn bounds(p: &Panel) -> [f32; 4] {
    let of = |i: usize| p.pts.iter().map(move |p| p[i]);
    [of(0).fold(f32::MAX, f32::min), of(1).fold(f32::MAX, f32::min), of(0).fold(f32::MIN, f32::max), of(1).fold(f32::MIN, f32::max)]
}

fn near(a: [f32; 4], b: [f32; 4]) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.1), "{a:?} {b:?}");
}

#[test]
fn a_cut_leaves_the_gutter() {
    let mut s = page();
    assert!(s.cut([50.0, -5.0], [50.0, 105.0]));
    near(bounds(&s.panels[0]), [0.0, 0.0, 45.0, 100.0]);
    near(bounds(&s.panels[1]), [55.0, 0.0, 100.0, 100.0]);
    assert!(s.cut([10.0, 50.0], [30.0, 50.0]), "a short line cuts the panel it is in");
    near(bounds(&s.panels[1]), [0.0, 60.0, 45.0, 100.0]);
    assert_eq!(s.panels.len(), 3);
    assert!(!s.cut([200.0, 200.0], [300.0, 200.0]));
}

#[test]
fn a_long_line_cuts_all_it_crosses() {
    let mut s = page();
    s.cut([50.0, -5.0], [50.0, 105.0]);
    s.cut([-5.0, 50.0], [105.0, 50.0]);
    assert_eq!(s.panels.len(), 4);
}

#[test]
fn an_edge_takes_the_other_side_of_the_gutter_along() {
    let mut s = page();
    s.cut([-5.0, 50.0], [105.0, 50.0]);
    s.cut([50.0, 55.0], [50.0, 105.0]);
    assert_eq!(s.panels.len(), 3);
    // The lower edge of the top panel: both lower ones follow.
    let e = (0..4).find(|e| s.panels[0].edge(*e).0[1] > 39.0 && s.panels[0].edge(*e).1[1] > 39.0).unwrap();
    s.move_edge(0, e, [20.0, 30.0], false);
    near(bounds(&s.panels[0]), [0.0, 0.0, 100.0, 30.0]);
    near(bounds(&s.panels[1]), [0.0, 50.0, 45.0, 100.0]);
    near(bounds(&s.panels[2]), [55.0, 50.0, 100.0, 100.0]);
    s.move_edge(0, e, [20.0, 25.0], true);
    near(bounds(&s.panels[1]), [0.0, 50.0, 45.0, 100.0]);
    s.move_edge(0, e, [20.0, -500.0], false);
    assert!(turning(&s.panels[0].pts).abs() / 2.0 >= LEAST, "it stops before the panel is gone");
}

#[test]
fn merging_fills_the_gutter() {
    let mut s = page();
    s.cut([50.0, -5.0], [50.0, 105.0]);
    s.merge(0, 1);
    assert_eq!((s.panels.len(), s.panels[0].pts.len()), (1, 4));
    near(bounds(&s.panels[0]), [0.0, 0.0, 100.0, 100.0]);
}

#[test]
fn every_layout_fits_the_page() {
    let mut s = Sheet::sized(800.0, 1200.0);
    for l in &LAYOUTS {
        s.arrange(l, 800.0, 1200.0);
        assert_eq!(s.panels.len(), l.rows.iter().map(|r| r.1.len()).sum::<usize>(), "{}", l.name);
        for p in &s.panels {
            let [x0, y0, x1, y1] = bounds(p);
            assert!(x0 >= s.margin - 0.1 && y0 >= s.margin - 0.1 && x1 <= 800.1 - s.margin && y1 <= 1200.1 - s.margin, "{}", l.name);
        }
    }
}

#[test]
fn a_point_finds_the_part() {
    let s = page();
    assert_eq!(s.hit([50.0, 1.0], 4.0, None), Some((0, Part::Edge(0))));
    assert_eq!(s.hit([1.0, 1.0], 4.0, Some(0)), Some((0, Part::Corner(0))));
    assert_eq!(s.hit([50.0, 50.0], 4.0, None), Some((0, Part::Inside)));
    assert_eq!(s.hit([150.0, 50.0], 4.0, None), None);
}

#[test]
fn a_line_snaps_when_it_is_nearly_level() {
    assert_eq!(snapped([0.0, 0.0], [100.0, 3.0], &[], false), [100.0, 0.0]);
    assert_eq!(snapped([0.0, 0.0], [100.0, 30.0], &[], false), [100.0, 30.0]);
}

#[test]
fn a_bad_file_is_mended() {
    let mut s = Sheet { panels: vec![Panel::new(vec![[f32::NAN, 0.0], [1.0, 1.0], [9.0, 0.0]])], line: -3.0, ..page() };
    s.mend();
    assert_eq!((s.panels.len(), s.line), (0, 0.0));
}
