use super::*;

fn buf(w: i32, h: i32, fill: [u8; 4]) -> PixBuf {
    PixBuf::new(w, h, fill.repeat((w * h) as usize))
}

/// A stroke copying from the layer as it is now: what was painted so far ends, as before a real stroke.
fn run(b: &mut PixBuf, off: (i32, i32), heal: bool) -> Run {
    b.end();
    Run { src: None, w: b.w, h: b.h, off, heal, hard: 1.0, alpha: 1.0, reached: Vec::new() }
}

fn paint_square(b: &mut PixBuf, x0: i32, y0: i32, n: i32, c: [u8; 4]) {
    for y in y0..y0 + n {
        for x in x0..x0 + n {
            b.put(x, y, c);
        }
    }
}

#[test]
fn falloff_is_solid_inside_and_clear_outside() {
    assert_eq!(falloff(0.0, 10.0, 0.5), 1.0);
    assert_eq!(falloff(5.0, 10.0, 0.5), 1.0);
    assert_eq!(falloff(10.0, 10.0, 0.5), 0.0);
    let mid = falloff(7.5, 10.0, 0.5);
    assert!(mid > 0.0 && mid < 1.0);
    assert!(falloff(6.0, 10.0, 0.5) > falloff(9.0, 10.0, 0.5));
    assert_eq!(falloff(9.9, 10.0, 1.0), 1.0);
}

#[test]
fn over_scales_the_copy_by_weight() {
    assert_eq!(over([10, 20, 30, 255], [200, 100, 50, 255], 1.0), [200, 100, 50, 255]);
    assert_eq!(over([10, 20, 30, 255], [200, 100, 50, 255], 0.0), [10, 20, 30, 255]);
    assert_eq!(over([0; 4], [200, 100, 50, 255], 1.0), [200, 100, 50, 255]);
    assert_eq!(over([10, 20, 30, 255], [200, 100, 50, 0], 1.0), [10, 20, 30, 255]);
    let half = over([0, 0, 0, 255], [200, 200, 200, 255], 0.5);
    assert!(half[0] >= 99 && half[0] <= 101);
}

#[test]
fn clone_copies_from_the_offset_place() {
    let mut b = buf(40, 20, [0; 4]);
    paint_square(&mut b, 4, 4, 6, [255, 0, 0, 255]);
    let mut r = run(&mut b, (-20, 0), false);
    // Pixels 20 to the right take what is 20 to their left.
    dab(&mut b, &mut r, 27, 7, 8, None);
    assert_eq!(b.get(27, 7), [255, 0, 0, 255]);
    assert_eq!(b.get(24, 5), [255, 0, 0, 255]);
    assert_eq!(b.get(35, 7), [0; 4]);
}

#[test]
fn clone_stays_inside_the_selection() {
    let mut b = buf(40, 20, [0; 4]);
    paint_square(&mut b, 4, 4, 6, [255, 0, 0, 255]);
    let mut r = run(&mut b, (-20, 0), false);
    dab(&mut b, &mut r, 27, 7, 8, Some(Rect::new(0, 0, 27, 20)));
    assert_eq!(b.get(26, 7)[3], 255);
    assert_eq!(b.get(27, 7), [0; 4]);
}

#[test]
fn clone_reads_the_snapshot_not_its_own_paint() {
    let mut b = buf(40, 10, [0; 4]);
    paint_square(&mut b, 2, 2, 4, [0, 255, 0, 255]);
    let mut r = run(&mut b, (-10, 0), false);
    line(&mut b, &mut r, (12, 4), (30, 4), 4, None);
    // The copy is 10 to the left of the stroke, so nothing reaches past the first green square's twin.
    assert_eq!(b.get(30, 4), [0; 4]);
    assert_eq!(b.get(13, 3)[3], 255);
}

#[test]
fn line_leaves_no_gap() {
    let b = buf(60, 20, [9, 9, 9, 255]);
    let mut dst = buf(60, 20, [0; 4]);
    let mut r = Run { src: Some(b.px.clone()), w: 60, h: 20, off: (0, 0), heal: false, hard: 1.0, alpha: 1.0, reached: Vec::new() };
    dab(&mut dst, &mut r, 5, 10, 6, None);
    line(&mut dst, &mut r, (5, 10), (50, 10), 6, None);
    for x in 5..=50 {
        assert_eq!(dst.get(x, 10)[3], 255, "gap at {x}");
    }
}

#[test]
fn heal_keeps_the_texture_but_takes_the_surrounding_tone() {
    let mut b = buf(60, 20, [0; 4]);
    // Left half: bright wall with one dark speck. Right half: darker wall.
    paint_square(&mut b, 0, 0, 20, [200, 200, 200, 255]);
    b.put(10, 10, [150, 150, 150, 255]);
    for y in 0..20 {
        for x in 30..60 {
            b.put(x, y, [100, 100, 100, 255]);
        }
    }
    let mut r = run(&mut b, (-20, 0), true);
    dab(&mut b, &mut r, 30, 10, 12, None);
    let speck = b.get(30, 10)[0];
    let around = b.get(34, 10)[0];
    // Where the speck was copied it stays darker than the wall next to it, and the wall comes out as the dark tone.
    assert!(speck < around, "{speck} {around}");
    assert!(around >= 95 && around <= 105, "{around}");
}

#[test]
fn plain_clone_does_not_match_tone() {
    let mut b = buf(60, 20, [0; 4]);
    paint_square(&mut b, 0, 0, 20, [200, 200, 200, 255]);
    for y in 0..20 {
        for x in 30..60 {
            b.put(x, y, [100, 100, 100, 255]);
        }
    }
    let mut r = run(&mut b, (-20, 0), false);
    dab(&mut b, &mut r, 30, 10, 12, None);
    assert_eq!(b.get(30, 10)[0], 200);
}

#[test]
fn tone_shift_is_zero_without_colour_to_compare() {
    let mut b = buf(20, 20, [0; 4]);
    let r = run(&mut b, (3, 0), true);
    assert_eq!(tone_shift(&r, &b, 10, 10, 6.0), [0.0; 3]);
}

#[test]
fn opacity_lets_the_old_picture_show() {
    let mut b = buf(40, 20, [0, 0, 0, 255]);
    paint_square(&mut b, 4, 4, 6, [255, 255, 255, 255]);
    let mut r = run(&mut b, (-20, 0), false);
    r.alpha = 0.5;
    dab(&mut b, &mut r, 27, 7, 4, None);
    let v = b.get(27, 7)[0];
    assert!(v > 100 && v < 160, "{v}");
}

#[test]
fn crossing_dabs_in_one_stroke_do_not_build_up_past_the_opacity() {
    let mut b = buf(40, 20, [0, 0, 0, 255]);
    paint_square(&mut b, 4, 4, 6, [255, 255, 255, 255]);
    let mut r = run(&mut b, (-20, 0), false);
    r.alpha = 0.5;
    for _ in 0..4 {
        dab(&mut b, &mut r, 27, 7, 4, None);
    }
    let v = b.get(27, 7)[0];
    assert!(v > 100 && v < 160, "{v}");
}

#[test]
fn clone_reads_the_layer_as_the_stroke_began_without_a_copy() {
    let mut b = buf(200, 10, [0; 4]);
    paint_square(&mut b, 2, 2, 4, [0, 0, 255, 255]);
    let mut r = run(&mut b, (-70, 0), false);
    b.begin();
    // Paint over the source first: the stamp still copies what was there when the stroke began.
    paint_square(&mut b, 2, 2, 4, [255, 255, 0, 255]);
    dab(&mut b, &mut r, 74, 4, 3, None);
    assert_eq!(b.get(74, 4), [0, 0, 255, 255]);
}
