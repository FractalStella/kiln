use super::*;

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|i| (i as f32 / n as f32) * TAU).map(|t| (cx + rx * t.cos(), cy + ry * t.sin())).collect()
}
fn wobbly_line() -> Vec<(f32, f32)> {
    (0..40).map(|i| (10.0 + i as f32 * 2.0, 20.0 + i as f32 + if i % 2 == 0 { 0.6 } else { -0.6 })).collect()
}

#[test]
fn a_wobbly_straight_stroke_is_a_line() {
    let s = recognise(&wobbly_line()).unwrap();
    let Snap::Line(a, b) = s else { panic!("{s:?}") };
    assert!((a.0 - 10.0).abs() < 1.0 && (b.0 - 88.0).abs() < 1.0);
}

#[test]
fn a_round_loop_is_a_circle() {
    let Some(Snap::Ellipse(x0, y0, x1, y1)) = recognise(&ellipse(50.0, 50.0, 20.0, 20.5, 60)) else { panic!() };
    assert!(((x1 - x0) - (y1 - y0)).abs() < 0.01);
}

#[test]
fn a_long_loop_is_an_ellipse() {
    let Some(Snap::Ellipse(x0, y0, x1, y1)) = recognise(&ellipse(50.0, 50.0, 40.0, 15.0, 60)) else { panic!() };
    assert!((x1 - x0) > (y1 - y0) * 2.0);
}

#[test]
fn four_sides_are_a_rectangle() {
    let path = outline(&Snap::Rect(10.0, 10.0, 70.0, 40.0));
    assert!(matches!(recognise(&path), Some(Snap::Rect(..))));
}

#[test]
fn a_scribble_and_a_dot_are_nothing() {
    assert_eq!(recognise(&[(5.0, 5.0), (5.5, 5.0), (5.0, 5.5)]), None);
    let zig: Vec<(f32, f32)> = (0..30).map(|i| (i as f32 * 2.0, if i % 2 == 0 { 0.0 } else { 20.0 })).collect();
    assert_eq!(recognise(&zig), None);
}

#[test]
fn outlines_close_and_corners_are_whole_texels() {
    let o = outline(&Snap::Ellipse(0.0, 0.0, 20.0, 10.0));
    assert!((o[0].0 - o[o.len() - 1].0).abs() < 0.01 && (o[0].1 - o[o.len() - 1].1).abs() < 0.01);
    let pieces = pixel_pieces(&Snap::Rect(2.5, 3.5, 9.5, 8.5));
    assert_eq!(pieces, vec![(super::super::soft::Outline::Rect, (2, 3), (9, 8))]);
}

#[test]
fn a_turned_rectangle_and_ellipse_are_recognised() {
    let q = [(50.0, 10.0), (90.0, 40.0), (72.0, 64.0), (32.0, 34.0)];
    let path = outline(&Snap::Quad(q));
    let Some(Snap::Quad(found)) = recognise(&path) else { panic!("{:?}", recognise(&path)) };
    for b in q {
        assert!(found.iter().any(|a| (a.0 - b.0).hypot(a.1 - b.1) < 3.0), "{found:?}");
    }
    let oval = outline(&Snap::TurnedEllipse { c: (60.0, 60.0), r: (40.0, 15.0), deg: 30.0 });
    let Some(Snap::TurnedEllipse { c, r, deg }) = recognise(&oval) else { panic!("{:?}", recognise(&oval)) };
    assert!((c.0 - 60.0).abs() < 2.0 && (c.1 - 60.0).abs() < 2.0 && (r.0 - 40.0).abs() < 3.0 && (deg - 30.0).abs() < 3.0);
    let pieces = pixel_pieces(&Snap::Quad(q));
    assert!(pieces.len() == 4 && pieces.iter().all(|p| p.0 == super::super::soft::Outline::Line));
}
