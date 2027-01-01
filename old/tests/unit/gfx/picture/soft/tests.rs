use super::*;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::key;
fn buf() -> PixBuf {
    PixBuf::new(64, 64, vec![0; 64 * 64 * 4])
}
fn alphas(b: &PixBuf) -> Vec<u8> {
    b.px.chunks(4).map(|p| p[3]).collect()
}
fn kiln(s: Soft) -> Brush {
    s.brush("test")
}
fn stroke(brush: &Brush, at: (f32, f32), colour: [u8; 3], erase: bool, keep_alpha: bool) -> Stroke {
    Stroke::new(brush, at, colour, colour, erase, keep_alpha, &Group::new())
}
#[test]
fn smooth_shapes_are_filled_or_outlined_with_antialiasing() {
    for what in [Outline::Line, Outline::Rect, Outline::Ellipse] {
        let mut b = buf();
        smooth_shape(
            &mut b,
            what,
            (10.3, 12.7),
            (50.1, 44.9),
            3.0,
            false,
            true,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        let a = alphas(&b);
        assert!(a.iter().any(|v| *v == 255), "{what:?}");
        assert!(a.iter().any(|v| *v > 10 && *v < 245), "{what:?} has smooth edges");
        if what != Outline::Line {
            assert_eq!(b.get(30, 28)[3], 0, "{what:?} outline is hollow");
            let mut f = buf();
            smooth_shape(
                &mut f,
                what,
                (10.0, 12.0),
                (50.0, 44.0),
                3.0,
                true,
                true,
                Some([1, 2, 3]),
                None,
                crate::util::color::BlendSpace::Gamma,
            );
            assert_eq!(f.get(30, 28)[3], 255);
        }
    }
}

/// QA-0037: Square tip and Round tip change how a rectangle's corners and a line's ends look.
#[test]
fn the_tip_setting_squares_or_rounds_rectangle_corners_and_line_ends() {
    let corner = |round: bool| {
        let mut b = buf();
        smooth_shape(
            &mut b,
            Outline::Rect,
            (10.0, 10.0),
            (40.0, 30.0),
            8.0,
            false,
            round,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        b
    };
    // The outer corner of the stroke is at (6, 6): a square tip covers it, a round tip leaves it bare.
    assert_eq!(corner(false).get(6, 6)[3], 255, "square corner");
    assert!(corner(true).get(6, 6)[3] < 40, "round corner");
    assert_eq!(corner(false).get(25, 10)[3], 255, "the edge itself is the same either way");
    let end = |round: bool| {
        let mut b = buf();
        smooth_shape(
            &mut b,
            Outline::Line,
            (10.5, 20.5),
            (40.5, 20.5),
            9.0,
            false,
            round,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        b
    };
    // Past the end point by a little under half the width, at the edge of the stroke.
    assert_eq!(end(false).get(44, 17)[3], 255, "a square end reaches the corner");
    assert!(end(true).get(44, 17)[3] < 40, "a round end does not");
}

#[test]
fn a_transparent_shape_erases_what_is_under_it() {
    let mut b = PixBuf::new(64, 64, [9u8, 8, 7, 255].repeat(64 * 64));
    smooth_shape(&mut b, Outline::Rect, (10.0, 10.0), (40.0, 30.0), 3.0, true, false, None, None, crate::util::color::BlendSpace::Gamma);
    assert_eq!(b.get(25, 20)[3], 0, "inside is cleared");
    assert_eq!(b.get(2, 2), [9, 8, 7, 255], "outside is kept");
}

/// Lines and hollow boxes only work out the pixels near their outline: every point on the line is still covered,
/// nothing far from it is, and a box drawn either way round (or a narrow one) comes out whole.
#[test]
fn lines_and_hollow_boxes_cover_their_outline_wherever_they_point() {
    for (from, to) in [
        ((5.0, 5.0), (58.0, 40.0)),
        ((58.0, 40.0), (5.0, 5.0)),
        ((5.0, 50.0), (60.0, 8.0)),
        ((10.5, 30.0), (10.5, 60.0)),
        ((4.0, 20.0), (60.0, 20.0)),
    ] {
        for round in [true, false] {
            let mut b = buf();
            smooth_shape(&mut b, Outline::Line, from, to, 4.0, false, round, Some([9, 9, 9]), None, crate::util::color::BlendSpace::Gamma);
            for i in 1..20 {
                let t = i as f32 / 20.0;
                let (x, y) = ((from.0 + (to.0 - from.0) * t) as i32, (from.1 + (to.1 - from.1) * t) as i32);
                assert_eq!(b.get(x, y)[3], 255, "{from:?} to {to:?} round {round} at {x},{y}");
            }
        }
    }
    let mut b = buf();
    smooth_shape(
        &mut b,
        Outline::Line,
        (5.0, 5.0),
        (58.0, 40.0),
        4.0,
        false,
        true,
        Some([9, 9, 9]),
        None,
        crate::util::color::BlendSpace::Gamma,
    );
    assert_eq!(b.get(55, 8)[3], 0);
    assert_eq!(b.get(8, 50)[3], 0);
    let mut r = buf();
    smooth_shape(
        &mut r,
        Outline::Rect,
        (50.0, 52.0),
        (10.0, 8.0),
        4.0,
        false,
        false,
        Some([9, 9, 9]),
        None,
        crate::util::color::BlendSpace::Gamma,
    );
    assert_eq!(r.get(10, 30)[3], 255);
    assert_eq!(r.get(50, 30)[3], 255);
    assert_eq!(r.get(30, 8)[3], 255);
    assert_eq!(r.get(30, 30)[3], 0);
}

/// The row spans give exactly what scanning the whole bounding box gives, for wide flat and round lines and boxes.
#[test]
fn row_spans_match_a_full_scan() {
    let cases = [
        (Outline::Line, (6.0, 9.0), (57.0, 30.0), 16.0, false, false),
        (Outline::Line, (6.0, 9.0), (57.0, 30.0), 16.0, false, true),
        (Outline::Line, (20.0, 5.0), (20.0, 58.0), 14.0, false, false),
        (Outline::Line, (58.0, 50.0), (9.0, 12.0), 9.0, false, false),
        (Outline::Rect, (8.0, 6.0), (56.0, 58.0), 4.0, false, false),
        (Outline::Rect, (8.0, 6.0), (56.0, 58.0), 6.0, false, true),
        (Outline::Rect, (30.0, 6.0), (38.0, 58.0), 4.0, false, true),
    ];
    for (what, from, to, width, filled, round) in cases {
        let mut fast = buf();
        smooth_shape(&mut fast, what, from, to, width, filled, round, Some([9, 9, 9]), None, crate::util::color::BlendSpace::Gamma);
        let mut slow = buf();
        smooth_shape_with(
            &mut slow,
            what,
            from,
            to,
            width,
            filled,
            round,
            Some([9, 9, 9]),
            None,
            false,
            crate::util::color::BlendSpace::Gamma,
        );
        assert_eq!(fast.px, slow.px, "{what:?} {from:?} {to:?} {width} round {round}");
    }
}
