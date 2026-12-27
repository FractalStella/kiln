use super::*;

#[test]
fn a_lasso_keeps_every_stroke_inside_its_outline() {
    let shape = Shape::from_outline(&[(0.0, 0.0), (8.0, 0.0), (0.0, 8.0)], 8, 8, false).unwrap();
    assert!(shape.holds(1, 1) && !shape.holds(6, 6));
    let mut buf = PixBuf::new(8, 8, vec![0; 8 * 8 * 4]);
    buf.guard = Some(shape);
    buf.begin();
    for y in 0..8 {
        for x in 0..8 {
            buf.put(x, y, [255, 0, 0, 255]);
        }
    }
    assert!(buf.end());
    assert_eq!(buf.get(1, 1), [255, 0, 0, 255]);
    assert_eq!(buf.get(6, 6), [0; 4]);
    assert!(Shape::from_outline(&[(1.0, 1.0), (2.0, 2.0)], 8, 8, false).is_none());
}

/// Lasso fill once left stair steps where every other paint tool has smooth edges.
#[test]
fn a_smooth_loop_keeps_how_much_of_each_edge_pixel_it_covers() {
    let square = [(1.25, 1.5), (5.25, 1.5), (5.25, 5.5), (1.25, 5.5)];
    let shape = Shape::from_outline(&square, 8, 8, true).unwrap();
    let at = |x: i32, y: i32| shape.bits[((y - shape.area.y) * shape.area.w + x - shape.area.x) as usize];
    assert_eq!((at(3, 3), at(1, 3), at(5, 3), at(3, 1), at(3, 5)), (255, 191, 64, 128, 128));
    // A loop past the canvas's edge is cut there.
    let cut = Shape::from_outline(&[(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)], 8, 8, true).unwrap();
    assert!(cut.area.w == 4 && cut.area.h == 4 && cut.bits.iter().all(|b| *b == 255));
}

#[test]
fn turning_and_scaling_a_cut_out_moves_the_right_pixels() {
    let mut d = vec![0u8; 4 * 2 * 4];
    d[..4].copy_from_slice(&[9, 8, 7, 255]);
    let image = Img { w: 4, h: 2, d };
    let (turned, ..) = transform(&image, 90.0, 1.0, 1.0, false, (2.0, 2.0), (64, 64));
    assert_eq!((turned.w, turned.h), (2, 4));
    assert_eq!(&turned.d[4..8], &[9, 8, 7, 255]);
    let (doubled, ..) = transform(&image, 0.0, 2.0, 2.0, false, (4.0, 2.0), (64, 64));
    assert_eq!((doubled.w, doubled.h), (8, 4));
    assert_eq!(&doubled.d[..4], &[9, 8, 7, 255]);
    assert_eq!(&doubled.d[(8 + 1) * 4..(8 + 1) * 4 + 4], &[9, 8, 7, 255]);
    let (same, x, y) = transform(&image, 0.0, 1.0, 1.0, true, (2.0, 1.0), (64, 64));
    assert_eq!((same.d, x, y), (image.d, 0, 0));
}

#[test]
fn a_transformed_piece_is_cut_to_the_canvas_not_to_a_fixed_size() {
    let image = Img { w: 100, h: 10, d: vec![255; 100 * 10 * 4] };
    let (made, x, y) = transform(&image, 0.0, 100.0, 1.0, false, (-10.0, 5.0), (64, 64));
    assert_eq!((x, y, made.w, made.h), (0, 0, 64, 10));
    assert!(made.d.chunks_exact(4).all(|p| p[3] == 255));
    let (_, x, y) = transform(&image, 0.0, 1.0, 1.0, false, (500.0, 500.0), (64, 64));
    assert_eq!((x, y), (0, 0));
}

#[test]
fn shrinking_a_piece_blends_the_pixels_it_drops() {
    // Thin black and white stripes shrunk to a quarter average to grey rather than picking one of them.
    let d = (0..16 * 16).flat_map(|i| if i % 2 == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] }).collect();
    let image = Img { w: 16, h: 16, d };
    let (small, ..) = transform(&image, 0.0, 0.25, 0.25, true, (2.0, 2.0), (64, 64));
    assert!(small.d.chunks_exact(4).all(|p| p[3] == 0 || (100..156).contains(&p[0])), "{:?}", &small.d[..16]);
}

#[test]
fn typed_text_becomes_pixels() {
    let image = text("Hi", 24.0, [10, 20, 30, 255], true).unwrap();
    assert!(image.w > 12 && image.h >= 24);
    assert!(image.d.chunks(4).filter(|p| p[3] > 200).count() > 20);
    assert!(text("   ", 24.0, [0, 0, 0, 255], true).is_none());
}

#[test]
fn a_wand_shape_holds_its_spans_and_draws_every_border() {
    // A 3 × 3 square with a hole in the middle.
    let spans = [(10, 20, 22), (11, 20, 20), (11, 22, 22), (12, 20, 22)];
    let shape = Shape::from_spans(&spans).unwrap();
    assert_eq!(shape.area, Rect::new(20, 10, 3, 3));
    assert!(shape.holds(20, 10) && shape.holds(22, 12));
    assert!(!shape.holds(21, 11), "the hole is not selected");
    // The outer border is 12 cell sides long and the hole's 4.
    let length: f32 = shape.edges.iter().map(|(a, b)| (b.0 - a.0).abs() + (b.1 - a.1).abs()).sum();
    assert_eq!(length, 16.0);
    assert!(Shape::from_spans(&[]).is_none());
}

/// QA-0045: transparent text cuts its words out of the layer.
#[test]
fn transparent_text_cuts_its_words_out() {
    let image = text("Hi", 24.0, [0, 0, 0, 255], true).unwrap();
    let mut buf = PixBuf::new(64, 64, [200u8, 10, 10, 255].repeat(64 * 64));
    cut(&mut buf, &image, 4, 4);
    let cleared = buf.px.chunks(4).filter(|p| p[3] == 0).count();
    assert!(cleared > 20, "the letters are see-through: {cleared}");
    assert_eq!(buf.get(63, 63), [200, 10, 10, 255], "away from the words nothing changes");
}

fn square(x: i32, y: i32, n: i32) -> Shape {
    Shape::from_rect(Rect::new(x, y, n, n)).unwrap()
}

#[test]
fn selections_add_subtract_and_overlap() {
    let (a, b) = (square(0, 0, 10), square(5, 5, 10));
    let added = Shape::combine(&a, &b, SelMode::Add).unwrap();
    assert!(added.holds(1, 1) && added.holds(12, 12) && !added.holds(12, 1));
    let cut = Shape::combine(&a, &b, SelMode::Subtract).unwrap();
    assert!(cut.holds(1, 1) && !cut.holds(6, 6));
    let both = Shape::combine(&a, &b, SelMode::Intersect).unwrap();
    assert_eq!((both.area.x, both.area.w), (5, 5));
    assert!(Shape::combine(&a, &a, SelMode::Subtract).is_none());
}

#[test]
fn feathering_softens_the_edge() {
    let soft = square(10, 10, 20).feathered(6, 64, 64).unwrap();
    let (inside, edge, outside) = (soft.cover(20, 20), soft.cover(10, 20), soft.cover(8, 20));
    assert!(inside > 240 && edge > 20 && edge < inside && outside < edge, "{inside} {edge} {outside}");
}

#[test]
fn grow_shrink_and_invert() {
    let s = square(10, 10, 10);
    assert_eq!(s.resized(2, 64, 64).unwrap().area, Rect::new(8, 8, 14, 14));
    assert_eq!(s.resized(-2, 64, 64).unwrap().area, Rect::new(12, 12, 6, 6));
    assert!(s.resized(-6, 64, 64).is_none());
    let inv = s.inverted(64, 64).unwrap();
    assert!(inv.holds(0, 0) && !inv.holds(15, 15));
}

#[test]
fn select_pixels_takes_a_layers_painted_part_as_soft_as_its_alpha() {
    let mut px = vec![0u8; 4 * 4 * 4];
    px[(5 * 4) + 3] = 255;
    px[(6 * 4) + 3] = 128;
    let s = Shape::from_alpha(&px, 4, 4).expect("painted pixels");
    assert_eq!((s.cover(1, 1), s.cover(2, 1), s.cover(0, 0)), (255, 128, 0));
    assert!(Shape::from_alpha(&[0; 16], 2, 2).is_none());
}

#[test]
fn a_border_is_the_band_inside_the_edge_as_wide_as_set() {
    let base = Shape::from_rect(Rect::new(2, 2, 6, 6)).unwrap();
    let band = base.band(1, 20, 20).unwrap();
    assert!(band.holds(2, 4) && band.holds(7, 4) && band.holds(4, 2) && band.holds(4, 7));
    assert!(!band.holds(1, 4) && !band.holds(3, 4) && !band.holds(4, 4));
}

#[test]
fn a_border_of_the_whole_canvas_runs_along_its_edge() {
    let band = Shape::from_rect(Rect::new(0, 0, 10, 10)).unwrap().band(2, 10, 10).unwrap();
    assert!(band.holds(0, 5) && band.holds(1, 5) && band.holds(9, 5) && !band.holds(2, 5) && !band.holds(5, 5));
}

#[test]
fn growing_rounds_the_corners() {
    let grown = square(20, 20, 4).resized(5, 64, 64).unwrap();
    assert!(grown.holds(15, 22) && grown.holds(22, 15));
    // A diamond would reach (17, 17) at distance 3 + 3 = 6 > 5; a disc reaches it at 4.2.
    assert!(grown.holds(17, 17));
    assert_eq!(grown.cover(15, 15), 0, "the corner is round, not square");
}

#[test]
fn shrinking_and_feathering_keep_the_canvas_edge_selected() {
    let all = Shape::from_rect(Rect::new(0, 0, 32, 32)).unwrap();
    let shrunk = all.resized(-3, 32, 32).unwrap();
    assert_eq!(shrunk.area, Rect::new(0, 0, 32, 32));
    let soft = all.feathered(6, 32, 32).unwrap();
    assert_eq!((soft.cover(0, 0), soft.cover(31, 16)), (255, 255));
    let half = Shape::from_rect(Rect::new(0, 0, 16, 32)).unwrap().resized(-3, 32, 32).unwrap();
    assert_eq!(half.area, Rect::new(0, 0, 13, 32));
}

#[test]
fn feathering_a_selection_off_the_canvas_makes_nothing() {
    assert!(square(100, 100, 10).feathered(4, 32, 32).is_none());
    assert!(square(100, 100, 10).resized(3, 32, 32).is_none());
}

#[test]
fn growing_a_large_selection_by_a_lot_is_quick() {
    let s = Shape::from_rect(Rect::new(500, 500, 1000, 1000)).unwrap();
    let t = std::time::Instant::now();
    let grown = s.resized(200, 2000, 2000).unwrap();
    assert_eq!(grown.area, Rect::new(300, 300, 1400, 1400));
    assert!(t.elapsed().as_secs_f32() < 10.0, "{:?}", t.elapsed());
}

#[test]
fn an_ellipse_selects_its_inscribed_oval_only() {
    let shape = Shape::from_ellipse(Rect::new(0, 0, 10, 10)).unwrap();
    assert!(shape.holds(5, 5) && shape.holds(1, 5));
    assert!(!shape.holds(0, 0) && !shape.holds(9, 9));
    assert!(Shape::from_ellipse(Rect::new(0, 0, 0, 4)).is_none());
}

#[test]
fn a_lasso_fill_paints_the_loop_and_stays_inside_the_old_selection() {
    let tri = Shape::from_outline(&[(0.0, 0.0), (8.0, 0.0), (0.0, 8.0)], 8, 8, false).unwrap();
    let px = Shape::fill_pixels(Some(&tri), tri.area, [10, 20, 30, 255]);
    let at = |x: i32, y: i32| ((y * tri.area.w + x) * 4) as usize;
    assert_eq!(&px[at(1, 1)..at(1, 1) + 4], &[10, 20, 30, 255]);
    assert_eq!(px[at(6, 6) + 3], 0);
    assert_eq!(tri.kept_inside(None).unwrap().area, tri.area);
    let held = Shape::from_rect(Rect::new(0, 0, 3, 3)).unwrap();
    let kept = tri.kept_inside(Some(&held)).unwrap();
    assert!(kept.holds(1, 1) && !kept.holds(5, 1));
    let apart = Shape::from_rect(Rect::new(6, 6, 2, 2)).unwrap();
    assert!(tri.kept_inside(Some(&apart)).is_none());
}

#[test]
fn a_picture_warped_onto_its_own_rectangle_is_unchanged() {
    let mut image = Img::new(4, 4);
    for (i, px) in image.d.chunks_mut(4).enumerate() {
        px.copy_from_slice(&[i as u8 * 10, 5, 6, 255]);
    }
    let quad = [(10.0, 10.0), (14.0, 10.0), (14.0, 14.0), (10.0, 14.0)];
    let (out, x0, y0) = warp(&image, quad, false, (32, 32));
    assert_eq!((x0, y0, out.w, out.h), (10, 10, 4, 4));
    assert_eq!(out.d, image.d);
}

#[test]
fn a_skewed_quad_keeps_the_corners_where_they_were_put() {
    let image = Img { w: 2, h: 2, d: vec![255; 16] };
    let quad = [(6.0, 0.0), (10.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
    let (out, x0, y0) = warp(&image, quad, false, (32, 32));
    assert_eq!((x0, y0, out.w, out.h), (0, 0, 10, 4));
    assert_eq!(out.d[3], 0);
    assert_eq!(out.d[((0 * 10 + 8) * 4 + 3) as usize], 255);
    assert_eq!(out.d[((3 * 10 + 1) * 4 + 3) as usize], 255);
    assert_eq!(out.d[((3 * 10 + 8) * 4 + 3) as usize], 0);
}

#[test]
fn a_perspective_quad_maps_its_corners_back_to_the_picture_corners() {
    let quad = [(2.0, 0.0), (8.0, 0.0), (10.0, 6.0), (0.0, 6.0)];
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
    assert!(near(quad_source(quad, (4, 2), 2.0, 0.0).unwrap(), (0.0, 0.0)));
    assert!(near(quad_source(quad, (4, 2), 10.0, 6.0).unwrap(), (4.0, 2.0)));
    assert!(near(quad_source(quad, (4, 2), 0.0, 6.0).unwrap(), (0.0, 2.0)));
    let far = quad_source(quad, (4, 2), 5.0, 3.0).unwrap();
    assert!(far.0 > 0.0 && far.0 < 4.0 && far.1 > 0.0 && far.1 < 2.0);
}

#[test]
fn a_flat_quad_or_one_off_the_canvas_makes_nothing() {
    let image = Img { w: 2, h: 2, d: vec![255; 16] };
    let flat = [(0.0, 0.0), (4.0, 0.0), (8.0, 0.0), (12.0, 0.0)];
    assert!(quad_source(flat, (2, 2), 1.0, 1.0).is_none());
    assert_eq!(warp(&image, flat, true, (32, 32)).0.w, 1);
    let away = [(40.0, 0.0), (44.0, 0.0), (44.0, 4.0), (40.0, 4.0)];
    assert_eq!(warp(&image, away, true, (32, 32)).0.w, 1);
}

fn area_of(p: &[(f32, f32)], tris: &[[usize; 3]]) -> f32 {
    tris.iter()
        .map(|t| ((p[t[1]].0 - p[t[0]].0) * (p[t[2]].1 - p[t[0]].1) - (p[t[1]].1 - p[t[0]].1) * (p[t[2]].0 - p[t[0]].0)).abs() / 2.0)
        .sum()
}

#[test]
fn triangulate_covers_a_concave_loop_exactly_in_either_winding() {
    // An L shape of area 3.
    let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
    let t = triangulate(&l);
    assert_eq!(t.len(), 4);
    assert!((area_of(&l, &t) - 3.0).abs() < 1e-4);
    let rev: Vec<_> = l.iter().rev().copied().collect();
    assert!((area_of(&rev, &triangulate(&rev)) - 3.0).abs() < 1e-4);
}

#[test]
fn triangulate_gives_nothing_for_fewer_than_three_points_and_one_triangle_for_three() {
    assert!(triangulate(&[(0.0, 0.0), (1.0, 1.0)]).is_empty());
    assert_eq!(triangulate(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]), vec![[0, 1, 2]]);
}

#[test]
fn a_selection_cut_to_the_canvas_keeps_its_shape() {
    let s = Shape::from_ellipse(Rect::new(-4, 0, 8, 8)).unwrap();
    let on = s.clipped(8, 8).unwrap();
    assert_eq!(on.area, Rect::new(0, 0, 4, 8));
    assert!((0..8).all(|y| (0..8).all(|x| on.cover(x, y) == s.cover(x, y))));
    assert!(s.moved_to(20, 20).clipped(8, 8).is_none());
}
