use super::*;
use std::f32::consts::FRAC_PI_4;

#[test]
fn upright_canvas_is_left_out_of_the_background_whole() {
    let half = vec2(300.0, 200.0);
    assert_eq!(inscribed(half, 0.0), half);
}

#[test]
fn turned_canvas_leaves_out_only_what_it_covers() {
    let half = vec2(300.0, 200.0);
    for rot in [0.1f32, FRAC_PI_4, 1.2, 2.5, 4.0] {
        let a = inscribed(half, rot);
        // Every corner of the left-out rectangle lies inside the turned canvas.
        let (s, c) = rot.sin_cos();
        for (x, y) in [(a.x, a.y), (-a.x, a.y), (a.x, -a.y), (-a.x, -a.y)] {
            let (u, v) = (x * c + y * s, -x * s + y * c);
            assert!(u.abs() <= half.x + 0.01 && v.abs() <= half.y + 0.01, "rot {rot}: corner outside");
        }
        assert!(a.x <= half.x && a.y <= half.y);
    }
}

#[test]
fn square_turned_a_quarter_turn_keeps_its_inscribed_square() {
    let a = inscribed(vec2(100.0, 100.0), FRAC_PI_4);
    assert!((a.x - 70.71).abs() < 0.1 && (a.y - 70.71).abs() < 0.1);
}

#[test]
fn a_quarter_turn_of_a_wide_canvas_is_inside_it() {
    let a = inscribed(vec2(300.0, 100.0), std::f32::consts::FRAC_PI_2);
    assert!(a.x <= 100.01 && a.y <= 300.01);
}

/// QA-0276: zoomed in on a corner, turning keeps what is in the middle of the view there, on one canvas, mirrored and
/// with artboards.
#[cfg(feature = "m-engine")]
#[test]
fn the_view_turns_about_its_own_middle() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(50.0, 30.0), vec2(800.0, 600.0));
    paint.view.page_px = vec2(1000.0, 500.0);
    paint.canvases.cur = Some(1);
    paint.board.board_pos.insert(1, [300, 200]);
    let middle = paint.view.canvas_rect.center();
    for (flip, board) in [(None, false), (Some(1000.0), false), (None, true)] {
        (paint.view.flip_w, paint.board.board_on) = (flip, board);
        (paint.view.zoom, paint.view.pan, paint.view.rot) = (4.0, vec2(-300.0, -100.0), 0.0);
        let before = paint.to_texel_f(middle);
        for step in 0..30 {
            paint.rotate_view(ROTATE_STEP);
            let now = paint.to_texel_f(middle);
            assert!((now.0 - before.0).hypot(now.1 - before.1) < 0.05, "turn {step}, flip {flip:?}, board {board}: {before:?} to {now:?}");
        }
        paint.turn_view_to(0.0);
        assert!((paint.view.pan - vec2(-300.0, -100.0)).length() < 0.2, "upright again where it began");
    }
}

/// A fitted canvas is already in the middle: turning it does not pan, so it still counts as fitted.
#[cfg(feature = "m-engine")]
#[test]
fn turning_a_centred_canvas_does_not_pan() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(50.0, 30.0), vec2(800.0, 600.0));
    paint.view.page_px = vec2(300.0, 200.0);
    (paint.view.zoom, paint.view.pan) = (2.0, vec2(100.0, 100.0));
    paint.rotate_view(ROTATE_STEP);
    assert_eq!(paint.view.pan, vec2(100.0, 100.0));
}
