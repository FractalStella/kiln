use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// An 8 x 4 layer, blue everywhere, with a red 2 x 2 patch at (1, 1).
fn layer() -> PixBuf {
    let mut buf = PixBuf::new(8, 4, vec![0; 8 * 4 * 4]);
    for y in 0..4 {
        for x in 0..8 {
            buf.put(x, y, BLUE);
        }
    }
    for y in 1..3 {
        for x in 1..3 {
            buf.put(x, y, RED);
        }
    }
    buf
}

/// What a drag does to the layer: back to the start, the source as `base` has it, the piece at its new place.
fn place(buf: &mut PixBuf, m: &Mv, x: i32, y: i32) {
    restore(buf, &m.base, Rect::new(m.sx, m.sy, m.fl.w, m.fl.h));
    lasso::stamp(buf, &m.fl, x, y);
}

#[test]
fn lifting_cuts_the_source_once_and_carrying_again_puts_back_what_was_under() {
    let mut buf = layer();
    let first = Mv::lift(&buf, Rect::new(1, 1, 2, 2), None, false);
    assert_eq!(first.base[((1 * 8 + 1) * 4) as usize + 3], 0, "the source is cut out of the base");
    place(&mut buf, &first, 4, 1);
    assert_eq!(buf.get(4, 1), RED);
    assert_eq!(buf.get(1, 1), [0; 4], "the first move leaves the hole");
    // Carry the same piece on: it must not leave a second hole, and the first hole stays as it was.
    let again = Mv { sx: 4, sy: 1, ..first.clone() };
    place(&mut buf, &again, 6, 1);
    assert_eq!(buf.get(6, 1), RED);
    assert_eq!(buf.get(4, 1), BLUE, "where the piece was is the layer's own colour again, not a hole");
    assert_eq!(buf.get(1, 1), [0; 4]);
}

#[test]
fn a_copy_leaves_the_source_alone() {
    let mut buf = layer();
    let copy = Mv::lift(&buf, Rect::new(1, 1, 2, 2), None, true);
    place(&mut buf, &copy, 5, 1);
    assert_eq!(buf.get(5, 1), RED);
    assert_eq!(buf.get(1, 1), RED);
}

#[test]
fn restoring_outside_the_layer_does_nothing_and_a_mismatched_base_is_ignored() {
    let mut buf = layer();
    restore(&mut buf, &vec![0; 4], Rect::new(0, 0, 8, 4));
    let same = buf.px.clone();
    restore(&mut buf, &same, Rect::new(20, 20, 3, 3));
    assert_eq!(buf.get(1, 1), RED);
}

#[test]
fn a_piece_that_hangs_off_the_canvas_is_carried_from_its_visible_corner() {
    let mut buf = layer();
    let shape = lasso::Shape::from_rect(Rect::new(-2, -1, 5, 4));
    for shaped in [None, shape] {
        let m = Mv::lift(&buf, Rect::new(-2, -1, 5, 4), shaped, false);
        assert_eq!((m.sx, m.sy, m.fl.w, m.fl.h), (0, 0, 3, 3));
        assert!(m.shaped.is_none_or(|s| s.area == Rect::new(0, 0, 3, 3)));
    }
    let m = Mv::lift(&buf, Rect::new(-2, -1, 5, 4), None, false);
    let before = buf.px.clone();
    place(&mut buf, &m, m.sx, m.sy);
    assert_eq!(buf.px, before, "put down where it was, the layer is as it was");
}

#[test]
fn lifting_a_soft_edge_leaves_the_part_that_is_not_selected() {
    let buf = layer();
    let shape = lasso::Shape::from_coverage(Rect::new(1, 1, 2, 1), vec![128, 255], 8, 4);
    let m = Mv::lift(&buf, Rect::new(1, 1, 2, 1), shape, false);
    let at = |x: usize| m.base[(8 + x) * 4 + 3];
    assert_eq!((m.fl.d[3], at(1)), (128, 127), "the piece and what stays share the pixel");
    assert_eq!(at(2), 0);
}

#[test]
fn a_soft_piece_put_back_where_it_was_leaves_the_layer_as_it_was() {
    let mut buf = layer();
    buf.end();
    let before = buf.px.clone();
    let shape = lasso::Shape::from_coverage(Rect::new(1, 1, 2, 1), vec![128, 255], 8, 4);
    let mut m = Mv::lift(&buf, Rect::new(1, 1, 2, 1), shape, false);
    buf.begin();
    super::super::place_moved(&mut buf, &mut m, 5, 1, false);
    assert_ne!(buf.px, before);
    super::super::place_moved(&mut buf, &mut m, 1, 1, false);
    assert_eq!(buf.px, before);
}

#[test]
fn a_piece_carried_far_and_round_the_edge_leaves_nothing_on_the_way() {
    for wrap in [false, true] {
        let mut buf = layer();
        buf.end();
        let mut m = Mv::lift(&buf, Rect::new(1, 1, 2, 2), None, false);
        let base = m.base.clone();
        buf.begin();
        for (x, y) in [(3, 1), (7, 3), (-1, -1), (5, 0)] {
            super::super::place_moved(&mut buf, &mut m, x, y, wrap);
        }
        let mut want = PixBuf::new(8, 4, base.to_vec());
        want.write_img(5, 0, &m.fl);
        assert_eq!(buf.px, want.px, "wrap {wrap}");
    }
}

/// Wrap lays a piece in up to four parts; each pixel still lands where counting round the canvas puts it.
#[test]
fn a_wrapped_piece_lands_round_every_edge() {
    let img = Img { w: 5, h: 3, d: (0..15u8).flat_map(|i| [i + 1, 0, 0, if i % 4 == 0 { 0 } else { 255 }]).collect() };
    for blend in [false, true] {
        for (x0, y0) in [(0, 0), (6, 2), (-3, -1), (-19, 9)] {
            let mut buf = PixBuf::new(8, 4, vec![7; 8 * 4 * 4]);
            super::super::blit(&mut buf, &img, x0, y0, blend, true);
            for (i, px) in img.d.chunks_exact(4).enumerate() {
                let (x, y) = ((x0 + i as i32 % 5).rem_euclid(8), (y0 + i as i32 / 5).rem_euclid(4));
                let want = if blend && px[3] == 0 { [7; 4] } else { [px[0], px[1], px[2], px[3]] };
                assert_eq!(buf.get(x, y), want, "{i} at {x0}, {y0}, blend {blend}");
            }
        }
    }
}
