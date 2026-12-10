use super::*;
fn buf() -> PixBuf {
    PixBuf::new(64, 64, vec![0; 64 * 64 * 4])
}
fn alphas(b: &PixBuf) -> Vec<u8> {
    b.px.chunks(4).map(|p| p[3]).collect()
}
#[test]
fn smooth_strokes_have_soft_edges_no_gaps_and_stay_under_their_opacity() {
    let brush = Soft { size: 9.0, hardness: 0.9, opacity: 0.5, steady: 0.0, pressure_size: false, ..Soft::default() };
    let mut b = buf();
    b.begin();
    let mut s = Stroke::new((8.0, 32.0), [255, 0, 0], false, false);
    s.dab(&mut b, &brush, (8.0, 32.0), 1.0, None);
    for x in [24.0, 56.0, 8.0, 56.0] {
        s.move_to(&mut b, &brush, (x, 32.0), 1.0, None);
    }
    for x in 10..54 {
        assert!(b.get(x, 31)[3] >= 120, "gap at {x}: {}", b.get(x, 31)[3]);
    }
    let a = alphas(&b);
    assert!(a.iter().all(|v| *v <= 128), "going back and forth in one stroke must not pass the opacity");
    assert!(a.iter().any(|v| *v > 8 && *v < 100), "edges are anti-aliased");
    assert!(b.end() && b.undo());
    assert!(alphas(&b).iter().all(|v| *v == 0));
}
#[test]
fn easing_off_the_pen_thins_the_line_smoothly_with_no_blob_at_the_end() {
    let brush = Soft { size: 20.0, hardness: 1.0, steady: 0.0, ..Soft::default() };
    let mut b = buf();
    b.begin();
    let mut s = Stroke::new((6.0, 32.0), [255, 0, 0], false, false);
    s.dab(&mut b, &brush, (6.0, 32.0), 1.0, None);
    s.move_to(&mut b, &brush, (30.0, 32.0), 1.0, None);
    s.move_to(&mut b, &brush, (54.0, 32.0), 0.1, None);
    s.move_to(&mut b, &brush, (54.0, 32.0), 0.1, None);
    let thick = |x: i32| (0..64).filter(|y| b.get(x, *y)[3] > 128).count() as i32;
    let widths: Vec<i32> = (36..=54).map(thick).collect();
    assert!(widths.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] <= 3), "steps or a blob: {widths:?}");
    assert!(widths[widths.len() - 1] < widths[0], "{widths:?}");
}
#[test]
fn flow_builds_up_pressure_thins_and_erasing_and_alpha_lock_work() {
    let soft = Soft { size: 20.0, hardness: 0.0, flow: 0.1, steady: 0.0, pressure_size: false, ..Soft::default() };
    let mut b = buf();
    let mut s = Stroke::new((32.0, 32.0), [0, 0, 0], false, false);
    s.dab(&mut b, &soft, (32.0, 32.0), 1.0, None);
    let once = b.get(32, 32)[3];
    for _ in 0..10 {
        s.dab(&mut b, &soft, (32.0, 32.0), 1.0, None);
    }
    assert!(b.get(32, 32)[3] > once + 80);
    let pen = Soft { size: 20.0, steady: 0.0, ..Soft::default() };
    let width = |p: f32| {
        let mut b = buf();
        Stroke::new((32.0, 32.0), [0; 3], false, false).dab(&mut b, &pen, (32.0, 32.0), p, None);
        (0..64).filter(|x| b.get(*x, 32)[3] > 0).count()
    };
    assert!(width(0.1) * 2 < width(1.0));
    let mut b = PixBuf::new(16, 16, [10u8, 20, 30, 255].repeat(256));
    Stroke::new((8.0, 8.0), [0; 3], true, false).dab(&mut b, &Soft { size: 6.0, ..Soft::default() }, (8.0, 8.0), 1.0, None);
    assert_eq!(b.get(8, 8), [0; 4]);
    assert_eq!(b.get(0, 0), [10, 20, 30, 255]);
    let mut half = buf();
    half.put(5, 5, [0, 0, 0, 100]);
    Stroke::new((5.5, 5.5), [255, 255, 255], false, true).dab(&mut half, &Soft { size: 8.0, ..Soft::default() }, (5.5, 5.5), 1.0, None);
    assert_eq!(half.get(5, 5), [255, 255, 255, 100]);
    assert_eq!(half.get(6, 6)[3], 0);
}
#[test]
fn smooth_shapes_are_filled_or_outlined_with_antialiasing() {
    for what in [Outline::Line, Outline::Rect, Outline::Ellipse] {
        let mut b = buf();
        smooth_shape(&mut b, what, (10.3, 12.7), (50.1, 44.9), 3.0, false, true, [1, 2, 3], None);
        let a = alphas(&b);
        assert!(a.iter().any(|v| *v == 255), "{what:?}");
        assert!(a.iter().any(|v| *v > 10 && *v < 245), "{what:?} has smooth edges");
        if what != Outline::Line {
            assert_eq!(b.get(30, 28)[3], 0, "{what:?} outline is hollow");
            let mut f = buf();
            smooth_shape(&mut f, what, (10.0, 12.0), (50.0, 44.0), 3.0, true, true, [1, 2, 3], None);
            assert_eq!(f.get(30, 28)[3], 255);
        }
    }
}

#[test]
fn a_big_hard_brush_keeps_a_crisp_edge() {
    // QA-0008: 85 % hardness on a 130 px brush used to fade over about 10 px.
    let brush = Soft { size: 130.0, hardness: 0.85, steady: 0.0, pressure_size: false, ..Soft::default() };
    let mut b = PixBuf::new(160, 160, vec![0; 160 * 160 * 4]);
    b.begin();
    let mut s = Stroke::new((80.0, 80.0), [255, 255, 255], false, false);
    s.dab(&mut b, &brush, (80.0, 80.0), 1.0, None);
    let partial = (0..160).filter(|x| (10..245).contains(&b.get(*x, 80)[3])).count();
    assert!(partial <= 6, "{partial} half-covered pixels across the dab: the edge is blurred");
}

#[test]
fn a_small_brush_covers_its_true_area() {
    // QA-0008: one sample per pixel made small dabs stepped; 4 × 4 samples give the area.
    for radius in [0.6f32, 1.2, 2.0] {
        let brush = Soft { hardness: 1.0, ..Soft::default() };
        let mut sum = 0.0;
        for y in -4..=4 {
            for x in -4..=4 {
                sum += tip_cover(x as f32 + 0.3, y as f32 + 0.1, radius, &brush);
            }
        }
        let area = std::f32::consts::PI * radius * radius;
        assert!((sum - area).abs() < area * 0.15, "radius {radius}: covered {sum}, area {area}");
    }
}

#[test]
fn a_flat_tip_is_thin_across_its_angle() {
    let flat = Soft { hardness: 1.0, roundness: 0.25, angle: 0.0, ..Soft::default() };
    assert!(tip_cover(6.0, 0.0, 8.0, &flat) > 0.9, "long along its angle");
    assert_eq!(tip_cover(0.0, 4.0, 8.0, &flat), 0.0, "thin across it");
    let turned = Soft { angle: 90.0, ..flat };
    assert!(tip_cover(0.0, 6.0, 8.0, &turned) > 0.9);
}

/// QA-0037: Square tip and Round tip change how a rectangle's corners and a line's ends look.
#[test]
fn the_tip_setting_squares_or_rounds_rectangle_corners_and_line_ends() {
    let corner = |round: bool| {
        let mut b = buf();
        smooth_shape(&mut b, Outline::Rect, (10.0, 10.0), (40.0, 30.0), 8.0, false, round, [1, 2, 3], None);
        b
    };
    // The outer corner of the stroke is at (6, 6): a square tip covers it, a round tip leaves it bare.
    assert_eq!(corner(false).get(6, 6)[3], 255, "square corner");
    assert!(corner(true).get(6, 6)[3] < 40, "round corner");
    assert_eq!(corner(false).get(25, 10)[3], 255, "the edge itself is the same either way");
    let end = |round: bool| {
        let mut b = buf();
        smooth_shape(&mut b, Outline::Line, (10.5, 20.5), (40.5, 20.5), 9.0, false, round, [1, 2, 3], None);
        b
    };
    // Past the end point by a little under half the width, at the edge of the stroke.
    assert_eq!(end(false).get(44, 17)[3], 255, "a square end reaches the corner");
    assert!(end(true).get(44, 17)[3] < 40, "a round end does not");
}
