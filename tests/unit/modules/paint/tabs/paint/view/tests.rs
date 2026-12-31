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

/// A Paint zoomed in away from the middle of a 1000 x 500 canvas, or of the first of two artboards.
#[cfg(feature = "m-engine")]
fn zoomed_in(board: bool) -> Paint {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(50.0, 30.0), vec2(800.0, 600.0));
    paint.view.page_px = vec2(1000.0, 500.0);
    (paint.view.zoom, paint.view.pan) = (4.0, vec2(-300.0, -100.0));
    paint.board.board_on = board;
    if board {
        paint.canvases.cur = Some(1);
        for (id, at) in [(1, [300, 200]), (2, [1400, 200])] {
            paint.board.board_pos.insert(id, at);
            paint.board.all_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), vec2(1000.0, 500.0))));
        }
        paint.see_canvases();
    }
    paint
}

/// QA-0276: zoomed in on a corner, turning keeps what is in the middle of the view there, on one canvas, mirrored and
/// with artboards.
#[cfg(feature = "m-engine")]
#[test]
fn the_view_turns_about_its_own_middle() {
    for (flip, board) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut paint = zoomed_in(board);
        if flip {
            paint.mirror_view();
        }
        let middle = paint.view.canvas_rect.center();
        let (before, pan) = (paint.to_texel_f(middle), paint.view.pan);
        for step in 0..30 {
            paint.rotate_view(ROTATE_STEP);
            let now = paint.to_texel_f(middle);
            assert!((now.0 - before.0).hypot(now.1 - before.1) < 0.05, "turn {step}, flip {flip}, board {board}: {before:?} to {now:?}");
        }
        paint.turn_view_to(0.0);
        assert!((paint.view.pan - pan).length() < 0.2, "upright again where it began");
    }
}

/// Flip view is a mirror held to the screen: every point of a turned canvas, and of the board, lands on the other side
/// of the middle of the view, and a second flip puts all back.
#[cfg(feature = "m-engine")]
#[test]
fn flipping_mirrors_the_screen_about_its_middle() {
    for board in [false, true] {
        let mut paint = zoomed_in(board);
        paint.rotate_view(ROTATE_STEP);
        let points = |p: &Paint| {
            let mut all = vec![p.to_screen(0.0, 0.0), p.to_screen(700.0, 90.0), p.to_screen(1000.0, 500.0)];
            all.extend(p.board_turned_centre(2));
            all
        };
        let before = points(&paint);
        assert_eq!(before.len(), if board { 4 } else { 3 });
        let x = paint.view.canvas_rect.center().x;
        paint.mirror_view();
        for (a, b) in before.iter().zip(points(&paint)) {
            assert!((pos2(2.0 * x - a.x, a.y) - b).length() < 0.1, "board {board}: {a:?} went to {b:?}");
        }
        paint.mirror_view();
        for (a, b) in before.iter().zip(points(&paint)) {
            assert!((*a - b).length() < 0.1, "board {board}: a second flip puts {a:?} back, not at {b:?}");
        }
    }
}

/// A fitted canvas turns and flips in place, so it still counts as fitted.
#[cfg(feature = "m-engine")]
#[test]
fn a_fitted_canvas_stays_fitted_when_turned_or_flipped() {
    let mut paint = zoomed_in(false);
    (paint.view.zoom, paint.view.pan) = (0.5, vec2(150.0, 175.0));
    paint.view.fit_state = Some((paint.view.pan, paint.view.zoom));
    paint.rotate_view(ROTATE_STEP);
    paint.mirror_view();
    assert!((paint.view.pan - vec2(150.0, 175.0)).length() < 0.01);
    assert_eq!(paint.view.fit_state, Some((paint.view.pan, paint.view.zoom)));
}

/// Flipping an upright view leaves plain zero, not minus zero, for the angle label.
#[cfg(feature = "m-engine")]
#[test]
fn flipping_an_upright_view_keeps_the_angle_at_zero() {
    let mut paint = zoomed_in(false);
    paint.mirror_view();
    assert!(paint.view.rot == 0.0 && paint.view.rot.is_sign_positive());
}

/// Fit puts a turned and flipped board in the middle of the view, whole.
#[cfg(feature = "m-engine")]
#[test]
fn fit_allows_for_a_turned_and_flipped_board() {
    let mut paint = zoomed_in(true);
    paint.rotate_view(1.0);
    paint.mirror_view();
    paint.fit_board();
    let area = paint.view.canvas_rect;
    for id in [1, 2] {
        let at = paint.board_turned_centre(id).unwrap();
        assert!(area.contains(at), "canvas {id} is at {at:?}");
    }
    let (a, b) = (paint.board_turned_centre(1).unwrap(), paint.board_turned_centre(2).unwrap());
    assert!(((a.x + b.x) * 0.5 - area.center().x).abs() < 1.0, "the pair is in the middle: {a:?} and {b:?}");
}

#[test]
fn a_view_turned_left_shows_a_negative_angle() {
    assert_eq!(shown_degrees(0.0), 0.0);
    assert_eq!(shown_degrees(330.0_f32.to_radians()), -30.0);
    assert_eq!(shown_degrees(std::f32::consts::PI), 180.0);
    assert_eq!(shown_degrees(-std::f32::consts::PI), 180.0);
}
